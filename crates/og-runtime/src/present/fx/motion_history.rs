//! Per-object motion for TAA and motion blur: where each instance and joint was drawn before.

use super::*;

mod clock;
mod fixed;
pub(crate) use clock::MotionClock;

/// Per-object motion's state (`FxState`'s last two ticks and what the last
/// display frame drew), kept by a presentation checkpoint: the first frame
/// after a restore moves its objects from where the saved run's frame
/// before drew them, so TAA and motion blur reproject as that run did.
#[derive(Clone, Default)]
pub(crate) struct MotionCheckpoint {
    tick: u64,
    previous_tick: u64,
    clock: MotionClock,
    current: Vec<((u64, u32), Mat4)>,
    previous: Vec<((u64, u32), Mat4)>,
    drawn_keys: Vec<(u64, u32)>,
    drawn: Vec<Mat4>,
    drawn_joints: IdMap<u64, Vec<Mat4>>,
    drawn_weights: BTreeMap<(u64, usize), [f32; og_render::MAX_MORPH_TARGETS]>,
    drawn_deformed: BTreeMap<(u64, usize), (Mat4, og_render::DeformedVertices)>,
}

impl FxState {
    pub(crate) fn motion_checkpoint(&self) -> MotionCheckpoint {
        MotionCheckpoint {
            tick: self.tick,
            previous_tick: self.previous_tick,
            clock: self.motion_clock.clone(),
            current: self.current.clone(),
            previous: self.previous.clone(),
            drawn_keys: self.drawn_keys.clone(),
            drawn: self.drawn.clone(),
            drawn_joints: self.drawn_joints.clone(),
            drawn_weights: self.drawn_weights.clone(),
            drawn_deformed: self.drawn_deformed.clone(),
        }
    }

    pub(crate) fn restore_motion(&mut self, c: &MotionCheckpoint) {
        self.tick = c.tick;
        self.previous_tick = c.previous_tick;
        self.motion_clock = c.clock.clone();
        self.current.clone_from(&c.current);
        self.previous.clone_from(&c.previous);
        self.previous_by_key = None;
        self.drawn_keys.clone_from(&c.drawn_keys);
        self.drawn.clone_from(&c.drawn);
        self.drawn_list = 0;
        self.drawn_joints.clone_from(&c.drawn_joints);
        self.drawn_weights.clone_from(&c.drawn_weights);
        self.drawn_deformed.clone_from(&c.drawn_deformed);
    }
}

/// Whether the renderer resolved TAA, whose motion vectors want the
/// previous frame's transforms and joints whatever the post effects.
pub(crate) fn taa(rs: &RenderState) -> bool {
    rs.backend.as_ref().is_some_and(|b| b.antialias() == "taa")
}

/// Per-object motion: this tick's instance transforms, keyed, and last
/// tick's for `previous_transforms` (same order as the instances); a
/// display frame drawn between ticks (`crate::present::interpolate`) moves from the
/// display frame before it instead, as drawn, since the shutter is a
/// fraction of the frame. An entity in `cut` (teleported into the frame:
/// `Hierarchy::cut`) moves from where it is drawn, so it does not smear.
/// Under TAA without motion blur every frame moves from the frame drawn
/// before it (TAA's history is that frame), instances and posed models'
/// joints alike (`previous_joint_palettes`). Only what is drawn is read:
/// the simulation never sees any of it.
///
/// `list` is this frame's instance list's number; the answer is the number
/// of the list whose transforms are now `previous_transforms`, by position
/// (0: none such), so a list that repeats it did not move.
pub(crate) fn motion(
    rs: &mut RenderState,
    keys: &[(u64, u32)],
    world: &World,
    list: u64,
    physical: bool,
    snap_distance: f32,
    h: &mut Hierarchy,
) -> u64 {
    let time = world.time();
    let tick = time.tick;
    let taa = taa(rs);
    let mut cut = IdMap::new();
    if rs.interp.drawn.is_some() && (rs.scene.look.post.motion_blur.is_some() || taa) {
        let mut cut_seen = IdMap::new();
        for &(e, _) in keys {
            if !cut_seen.contains_key(&e) {
                let is_cut = h.cut(e);
                cut_seen.insert(e, is_cut);
                if is_cut {
                    cut.insert(e, ());
                }
            }
        }
    }
    if rs.fx.tick != tick {
        let fx = &mut rs.fx;
        std::mem::swap(&mut fx.previous, &mut fx.current);
        fx.previous_by_key = None;
        fx.previous_tick = std::mem::replace(&mut fx.tick, tick);
    }
    // Ticks no frame was extracted at left none to move from: a capture
    // after them takes the tick before from what the ticks keep.
    let skipped = rs.fx.previous_tick + 1 != tick;
    let fixed =
        ((physical || skipped) && !rs.interp.display && rs.scene.look.post.motion_blur.is_some())
            .then(|| fixed::capture(rs, h, keys, world));
    let RenderState {
        scene,
        fx,
        interp,
        atmo,
        ..
    } = rs;
    fx.current.clear();
    fx.current.extend(
        keys.iter()
            .zip(&scene.objects.instances)
            .map(|(k, i)| (*k, i.transform)),
    );
    scene.objects.previous_transforms.clear();
    scene.objects.previous_joint_palettes.clear();
    scene.objects.previous_morph_weights.clear();
    scene.objects.previous_deformed_vertices.clear();
    let blur = scene.look.post.motion_blur.is_some();
    scene.frame.motion_camera = None;
    let camera = scene.frame.camera;
    let snapped = |now: Vec3, before: Vec3| {
        snap_distance > 0.0 && now.distance_squared(before) > snap_distance * snap_distance
    };
    let keyed = keys.len() == scene.objects.instances.len();
    if blur && keyed {
        if same_keys(&fx.previous, keys) {
            positional(&fx.previous, &mut scene.objects.previous_transforms);
        } else {
            let previous = fx
                .previous_by_key
                .get_or_insert_with(|| fx.previous.iter().copied().collect());
            scene.objects.previous_transforms = keys
                .iter()
                .zip(&scene.objects.instances)
                .map(|(k, i)| previous.get(k).copied().unwrap_or(i.transform))
                .collect();
        }
    }
    // Kept only while motion blur or TAA is on (a copy of every instance's
    // transform a frame otherwise).
    if !blur && !taa {
        fx.motion_clock = MotionClock::default();
        fx.drawn_keys.clear();
        fx.drawn.clear();
        fx.drawn_list = 0;
        fx.drawn_joints.clear();
        fx.drawn_weights.clear();
        fx.drawn_deformed.clear();
        return 0;
    }
    // A capture (every extraction but a display frame's) draws the tick as
    // a still frame: its warm-up redraws one scene, so its instances and
    // joints move with nothing but the blur's tick before, and the frames
    // the display drew (or did not draw: `og run --capture-only`) neither
    // reach it nor are moved by it.
    if !interp.display {
        let mut before =
            fx.motion_clock
                .sample(time, interp.drawn, false, false, scene.frame.camera);
        if let Some(fixed) = fixed {
            before = fixed.camera;
            fx.motion_clock.seconds = fixed.seconds;
            scene.objects.previous_transforms = fixed.transforms;
        }
        if physical {
            scene.frame.motion_camera = before;
            scene.frame.camera_cut |= interp.camera_snapped(tick)
                || before.is_some_and(|b| snapped(camera.position, b.position));
            for ((key, now), previous) in keys
                .iter()
                .zip(&scene.objects.instances)
                .zip(&mut scene.objects.previous_transforms)
            {
                if interp.snapped(key.0, tick)
                    || snapped(now.transform.w_axis.truncate(), previous.w_axis.truncate())
                {
                    *previous = now.transform;
                }
            }
        }
        return 0;
    }
    joints(scene, atmo, fx);
    let from_drawn = if blur {
        interp.drawn.is_some() && !scene.objects.previous_transforms.is_empty()
    } else {
        keyed
    };
    let before = fx
        .motion_clock
        .sample(time, interp.drawn, true, from_drawn, scene.frame.camera);
    if physical {
        scene.frame.motion_camera = before;
        scene.frame.camera_cut |= interp.camera_snapped(tick)
            || before.is_some_and(|b| snapped(camera.position, b.position));
    }
    // The frame's keys as the last frame's (the usual case): the last
    // frame's transforms are the previous ones by position, swapped in
    // whole (both vectors keep their capacity) and this frame's refill
    // the other; the keys are copied only when the drawn set changed.
    let same = fx.drawn_keys.as_slice() == keys && fx.drawn.len() == keys.len();
    // A cut instance moves from where it is drawn: still the list's.
    let from = if from_drawn && same { fx.drawn_list } else { 0 };
    if from_drawn {
        if same {
            std::mem::swap(&mut fx.drawn, &mut scene.objects.previous_transforms);
        } else {
            let mut last = std::collections::HashMap::with_capacity(fx.drawn_keys.len());
            for (&k, &m) in fx.drawn_keys.iter().zip(fx.drawn.iter()) {
                last.insert(k, m);
            }
            scene.objects.previous_transforms = keys
                .iter()
                .zip(&scene.objects.instances)
                .map(|(k, i)| last.get(k).copied().unwrap_or(i.transform))
                .collect();
        }
    }
    if physical || !cut.is_empty() {
        for ((k, i), p) in keys
            .iter()
            .zip(&scene.objects.instances)
            .zip(&mut scene.objects.previous_transforms)
        {
            if cut.contains_key(&k.0)
                || (physical
                    && (interp.snapped(k.0, tick)
                        || snapped(i.transform.w_axis.truncate(), p.w_axis.truncate())))
            {
                *p = i.transform;
            }
        }
    }
    if !same {
        fx.drawn_keys.clear();
        fx.drawn_keys.extend_from_slice(keys);
    }
    fx.drawn.clear();
    fx.drawn.extend(
        scene
            .objects
            .instances
            .iter()
            .take(keys.len())
            .map(|i| i.transform),
    );
    fx.drawn_list = list;
    from
}

/// Whether `before` keyed the same instances in the same order as `keys`,
/// as every frame of a scene whose drawn set holds does: its transforms
/// then are the previous ones by position, with no map of every instance
/// built and searched a frame (94,784 instances: a third of the frame).
fn same_keys(before: &[((u64, u32), Mat4)], keys: &[(u64, u32)]) -> bool {
    before.len() == keys.len() && before.iter().zip(keys).all(|(b, k)| b.0 == *k)
}

/// `before`'s transforms into `out`, in place (it keeps its capacity: a
/// new list a frame was a page fault every few instances).
fn positional(before: &[((u64, u32), Mat4)], out: &mut Vec<Mat4>) {
    out.clear();
    out.extend(before.iter().map(|b| b.1));
}

/// TAA's skinned motion: each joint palette's joints as the frame before
/// drew them, in the world (`previous_joint_palettes`, in palette order;
/// a model new to the frame, or whose joint count changed, as it is drawn
/// now), and this frame's kept for the next.
fn joints(
    scene: &mut og_render::RenderScene,
    atmo: &crate::present::atmosphere::AtmoState,
    fx: &mut FxState,
) {
    let mut entity_of = vec![None; scene.objects.joint_palettes.len()];
    for (&e, &p) in &atmo.palettes {
        if let Some(slot) = entity_of.get_mut(p as usize) {
            *slot = Some(e);
        }
    }
    let mut at = vec![None; scene.objects.joint_palettes.len()];
    for s in &scene.objects.skinned_instances {
        if let Some(t) = at.get_mut(s.palette as usize) {
            t.get_or_insert(s.transform);
        }
    }
    let mut now = IdMap::new();
    scene.objects.previous_joint_palettes = scene
        .objects
        .joint_palettes
        .iter()
        .zip(entity_of.iter().zip(&at))
        .map(|(p, (e, t))| {
            let t = t.unwrap_or(Mat4::IDENTITY);
            let world: Vec<Mat4> = p.matrices.iter().map(|m| t * *m).collect();
            let before = e
                .and_then(|e| fx.drawn_joints.get(&e))
                .filter(|b| b.len() == world.len())
                .cloned()
                .unwrap_or_else(|| world.clone());
            if let Some(e) = e {
                now.insert(*e, world);
            }
            og_render::JointPalette::from(before)
        })
        .collect();
    fx.drawn_joints = now;
    // Each skinned instance's weights the frame before (its own where it
    // was not drawn then: no morph motion), and this frame's kept.
    let mut weights = BTreeMap::new();
    scene.objects.previous_morph_weights = scene
        .objects
        .skinned_instances
        .iter()
        .map(|s| {
            let Some(e) = entity_of.get(s.palette as usize).copied().flatten() else {
                return s.morph_weights;
            };
            let key = (e, s.mesh.index());
            weights.insert(key, s.morph_weights);
            fx.drawn_weights
                .get(&key)
                .copied()
                .unwrap_or(s.morph_weights)
        })
        .collect();
    fx.drawn_weights = weights;
    // Retain the draw inputs, not CPU-skinned vertices. The fallback evaluates
    // the saved pose in this frame's instance space; compute keeps GPU history.
    let mut drawn = BTreeMap::new();
    scene.objects.previous_deformed_vertices = scene
        .objects
        .deformed_vertices
        .iter()
        .zip(&fx.deformed_keys)
        .map(|(d, &(key, world))| {
            let before = fx
                .drawn_deformed
                .get(&key)
                .filter(|(_, b)| b.vertex_count() == d.vertex_count())
                .map(|(old_world, b)| {
                    let transform = world.inverse() * *old_world;
                    let mut before = b.clone();
                    if let Some(g) = &mut before.garment {
                        g.output_transform = transform;
                    } else {
                        before
                            .positions
                            .iter_mut()
                            .for_each(|p| *p = transform.transform_point3(*p));
                    }
                    before
                })
                .unwrap_or_else(|| d.clone());
            drawn.insert(key, (world, d.clone()));
            before
        })
        .collect();
    fx.drawn_deformed = drawn;
}
