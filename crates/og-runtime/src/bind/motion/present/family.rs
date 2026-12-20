//! Skeleton family agents drawn (og.motion.setFamily): an `og-lmm/1`
//! model stepped on the CPU at 30 Hz, the clips its play goals name, and
//! the pose drawn on the entity's og.Skeleton by bone names or as lines.
//!
//! Once a tick (with the humanoid presenter's first call of the tick):
//!
//! 1. **The model.** Every 1/30 s of the tick's clock the model takes one
//!    step ([`ogm::Lmm::step`], FootLock on). Unless og.motion.steer gives
//!    the trajectory, it is where the goals will have the Transform at
//!    +0.2, +0.4 and +0.6 s (the mover run ahead; without drive, the
//!    Transform's velocity and turn), and the model's root is put on the
//!    Transform before the step, so the drawn root is the Transform. Its
//!    style is the steer's, else the goals' (`jump` in a jump, `loco`
//!    walking or moving, a pose goal's pose where the model has that style,
//!    else `idle`). With a steered trajectory the model integrates its own
//!    root, as og-motion-train's reference does, and the pose is drawn there.
//! 2. **A clip.** Through a play goal the clip's frame at the goal's
//!    elapsed time is drawn, along its own path from where the goal
//!    started (drive) or in place on the Transform, blended in and out over
//!    the goal's blend; the model keeps stepping beneath it.
//! 3. **The draw.** On an og.Skeleton, retargeted to its bones
//!    ([`ogm::Retarget`]) as the joint palette; without one, or with
//!    preview, as lines between the joints (development builds).
//!
//! Deterministic: the model is the same bits on every host and is stepped
//! from the tick's inputs alone, so a capture and a checkpoint reproduce.
//! Presentation only: nothing here writes the world.

use super::*;
use crate::bind::motion::family::{file, heading_of, skeleton_of};
use crate::bind::motion::{Family, Kind, Settings};
use crate::host::wire;
use glam::Quat;
use og_anim::motion::ogm::{self, File, Mat3, Retarget, lmm::TRAJECTORY};

/// The model's rate.
const RATE: f32 = ogm::FPS;
/// The most steps a tick takes (a long tick is drawn short of its time).
const MAX_STEPS: u32 = 8;

/// A family agent as the tick shows it.
#[derive(Clone, Debug)]
pub(crate) struct FamilySeen {
    pub(crate) entity: u64,
    pub(crate) settings: Settings,
    pub(crate) position: Vec3,
    pub(crate) rotation: Quat,
    pub(crate) scale: f32,
    /// Its og.Skeleton's asset and skin, when it has one.
    pub(crate) skeleton: Option<(u64, u32)>,
}

/// The agents with a family (og.MotionAgent and og.Transform; og.Skeleton optional).
pub(crate) fn seen(eng: &Engine, goals: &Goals) -> Vec<FamilySeen> {
    let Ok(world) = eng.world_ref() else {
        return Vec::new();
    };
    let st = eng.state.borrow();
    let (Some(agent), Some(transform)) = (st.layouts.get(AGENT), st.layouts.get("og.Transform"))
    else {
        return Vec::new();
    };
    let Ok(tid) = world.id_by_name("og.Transform") else {
        return Vec::new();
    };
    let skeleton = st
        .layouts
        .get("og.Skeleton")
        .zip(world.id_by_name("og.Skeleton").ok());
    crate::bind::physics_ext::Reader::World(&world)
        .typed_rows::<record::MotionAgent>(Some(agent))
        .unwrap_or_default()
        .into_iter()
        .filter(|(bits, _)| goals.agents.get(bits).is_some_and(|a| a.family.is_some()))
        .filter_map(|(bits, a)| {
            let e = og_ecs::Entity::from_bits(bits);
            let t: record::Transform = transform.read(&world.get_bytes(e, tid).ok()?).ok()?;
            let (position, rotation) = transform_of(&t);
            let skeleton = skeleton.and_then(|(layout, sid)| {
                let s: record::Skeleton = layout.read(&world.get_bytes(e, sid).ok()?).ok()?;
                Some((s.asset, s.skin))
            });
            Some(FamilySeen {
                entity: bits,
                settings: Settings::of(&a),
                position,
                rotation,
                scale: t.scale.x,
                skeleton,
            })
        })
        .collect()
}

/// A family agent as drawn.
#[derive(Clone)]
pub(crate) struct Kin {
    /// The family's serial it was started for.
    serial: u32,
    /// The skeleton's file (the model or the rig).
    file: Arc<File>,
    state: Option<ogm::State>,
    last: Option<ogm::Step>,
    steps: u32,
    /// Time not yet stepped, s.
    owed: f32,
    /// The Transform at the last tick, for a non-driven agent's velocity.
    was: Option<(Vec3, f32)>,
    /// The pose in the character's frame (family units) and as drawn.
    local: Vec<[f32; 3]>,
    local_rot: Vec<Mat3>,
    drawn: Vec<Vec3>,
    drawn_rot: Vec<Quat>,
    model: Vec<Vec3>,
    root: (Vec3, f32),
    contacts: Vec<f32>,
    clip: String,
    retarget: Option<(u64, Result<Arc<Retarget>, String>)>,
    bones: u32,
    pub(crate) failure: Option<String>,
}

impl Kin {
    /// What the presentation hash and a checkpoint compare.
    pub(crate) fn digest(&self) -> String {
        format!(
            "{}|{}|{:?}|{:?}|{:?}|{:?}|{}",
            self.serial, self.steps, self.owed, self.state, self.drawn, self.contacts, self.clip
        )
    }
}

/// The skeleton's rest pose in its own frame: positions and rotations.
fn rest(file: &File) -> (Vec<[f32; 3]>, Vec<Mat3>) {
    let (p, r) = file.skeleton().rest_world();
    (
        p.iter().map(|v| v.map(|x| x as f32)).collect(),
        r.iter()
            .map(|m| m.map(|row| row.map(|x| x as f32)))
            .collect(),
    )
}

fn mat(q: Quat) -> Mat3 {
    let m = glam::Mat3::from_quat(q);
    [0, 1, 2].map(|r| [0, 1, 2].map(|c| m.col(c)[r]))
}

/// A clip's frame `f` (fractional, clamped) in the clip's world:
/// positions and rotations by forward kinematics, frames blended.
fn clip_pose(c: &ogm::Clip, f: f32) -> (Vec<Vec3>, Vec<Quat>) {
    let last = c.frames - 1;
    let f = f.clamp(0.0, last as f32);
    let (a, k) = (f.floor() as usize, f.fract());
    let b = (a + 1).min(last);
    let n = c.skeleton.len();
    let mut pos = vec![Vec3::ZERO; n];
    let mut rot = vec![Quat::IDENTITY; n];
    for j in 0..n {
        let qa = Quat::from_array(c.frame(a)[j]).normalize();
        let qb = Quat::from_array(c.frame(b)[j]).normalize();
        let q = og_core::math::quat_slerp(qa, qb, k);
        match c.skeleton.parents[j] {
            -1 => {
                let (ra, rb) = (Vec3::from_array(c.root[a]), Vec3::from_array(c.root[b]));
                pos[j] = ra.lerp(rb, k);
                rot[j] = q;
            }
            p => {
                let p = p as usize;
                rot[j] = (rot[p] * q).normalize();
                pos[j] = pos[p] + rot[p] * Vec3::from_array(c.skeleton.offsets[j]);
            }
        }
    }
    (pos, rot)
}

/// The goals' style for the model: one-hot over `names`.
fn goal_style(names: &[String], agent: Option<&super::Agent>, moving: bool) -> Vec<f32> {
    let find = |n: &str| names.iter().position(|s| s == n);
    let wanted = match agent.and_then(|a| a.current) {
        Some(c) if c.goal.kind == Kind::Jump => find("jump"),
        Some(c) if c.goal.kind == Kind::WalkTo => find("loco"),
        Some(c) if matches!(c.goal.kind, Kind::Pose | Kind::Place) => {
            find(POSES[c.goal.pose as usize]).or_else(|| match POSES[c.goal.pose as usize] {
                "walk" | "run" => find("loco"),
                _ => None,
            })
        }
        _ => None,
    };
    let k = wanted
        .or_else(|| moving.then(|| find("loco")).flatten())
        .unwrap_or(0);
    (0..names.len())
        .map(|i| if i == k { 1.0 } else { 0.0 })
        .collect()
}

/// Where the goals will have the Transform at +0.2, +0.4 and +0.6 s, with
/// its heading there: the mover run ahead (drive), else its velocity.
fn ahead(a: &FamilySeen, agent: Option<&super::Agent>, velocity: (Vec3, f32)) -> [(Vec3, f32); 3] {
    let heading = facing::heading(a.rotation);
    let step = 1.0 / RATE;
    match agent {
        Some(agent) if a.settings.drive => {
            let mut agent = agent.clone();
            let (mut p, mut h) = (a.position, heading);
            let mut out = [(p, h); 3];
            for k in 1..=18 {
                super::advance(&mut agent, &a.settings, &mut p, &mut h, step);
                if k % 6 == 0 {
                    out[k / 6 - 1] = (p, h);
                }
            }
            out
        }
        _ => [1.0f32, 2.0, 3.0].map(|k| {
            let t = 0.2 * k;
            (a.position + velocity.0 * t, heading + velocity.1 * t)
        }),
    }
}

/// One tick of every family agent: steps, clips, palettes and lines.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step(
    eng: &Engine,
    kin: &mut BTreeMap<u64, Kin>,
    palettes: &mut IdMap<u64, Vec<Mat4>>,
    nodes: &mut IdMap<u64, Vec<Mat4>>,
    generated: &mut BTreeSet<u64>,
    lines: &mut Vec<og_render::Lines>,
    failures: &mut BTreeMap<u64, String>,
    (agents, goals, sys): (&[FamilySeen], &Goals, Option<&og_anim::AnimationSystem>),
    dt: f32,
) {
    failures.retain(|e, _| agents.iter().any(|a| a.entity == *e));
    kin.retain(|e, _| agents.iter().any(|a| a.entity == *e));
    for a in agents {
        let Some(agent) = goals.agents.get(&a.entity) else {
            continue;
        };
        let Some(family) = &agent.family else {
            continue;
        };
        if kin.get(&a.entity).is_none_or(|k| k.serial != family.serial) {
            match start(eng, a, family) {
                Ok(k) => {
                    kin.insert(a.entity, k);
                    failures.remove(&a.entity);
                }
                Err(why) => {
                    kin.remove(&a.entity);
                    failures.insert(a.entity, why);
                    continue;
                }
            }
        }
        let k = kin.get_mut(&a.entity).expect("started above");
        pose_agent(eng, k, a, agent, family, dt);
        // The draw: the og.Skeleton's palette, or lines.
        let mut drawn_on_skin = false;
        if let (Some((handle, skin)), Some(sys)) = (a.skeleton, sys)
            && let Some(asset) = sys.skeleton(handle)
        {
            if k.retarget.as_ref().is_none_or(|(h, _)| *h != handle) {
                let r = Retarget::new(k.file.skeleton(), &asset, &family.bones).map(Arc::new);
                k.retarget = Some((handle, r));
            }
            match &k.retarget {
                Some((_, Ok(rt))) => {
                    let mut local = Vec::new();
                    rt.apply(&asset, &k.local, &k.local_rot, &mut local);
                    asset.apply_node_constraints(&mut local);
                    let model = asset.model_space(&local);
                    let mut palette = Vec::new();
                    asset.palette(skin, &local, &mut palette);
                    if !palette.is_empty() {
                        palettes.insert(a.entity, palette);
                        nodes.insert(
                            a.entity,
                            model
                                .iter()
                                .map(|t| {
                                    Mat4::from_scale_rotation_translation(
                                        t.scale,
                                        t.rotation,
                                        t.translation,
                                    )
                                })
                                .collect(),
                        );
                        generated.insert(a.entity);
                        drawn_on_skin = true;
                        k.bones = rt.matched() as u32;
                        k.failure = None;
                    }
                    // The lines are drawn over the mesh at its size.
                    let s = rt.scale() * a.scale;
                    k.drawn = k
                        .local
                        .iter()
                        .map(|p| a.position + a.rotation * (Vec3::from_array(*p) * s))
                        .collect();
                }
                Some((_, Err(why))) => k.failure = Some(why.clone()),
                None => {}
            }
        }
        if !drawn_on_skin {
            k.bones = 0;
            generated.insert(a.entity);
        }
        if cfg!(not(feature = "publish")) && (!drawn_on_skin || family.preview) {
            let parents = &k.file.skeleton().parents;
            let mut points = Vec::with_capacity(2 * parents.len());
            for (j, &p) in parents.iter().enumerate().skip(1) {
                points.push(k.drawn[p as usize]);
                points.push(k.drawn[j]);
            }
            lines.push(og_render::debug::segments(
                points,
                [0.2, 0.9, 1.0, 1.0],
                2.0,
            ));
        }
    }
}

/// A family agent started: its skeleton's file and, with a model, the
/// model's idle seed where the Transform stands.
fn start(eng: &Engine, a: &FamilySeen, family: &Family) -> Result<Kin, String> {
    let file = skeleton_of(eng, family)?;
    let heading = facing::heading(a.rotation);
    let state = match &*file {
        File::Model(m) => Some(m.start(a.position.x, a.position.z, f64::from(heading))),
        _ => None,
    };
    let (local, local_rot) = rest(&file);
    let n = local.len();
    Ok(Kin {
        serial: family.serial,
        file,
        state,
        last: None,
        steps: 0,
        owed: 0.0,
        was: None,
        local,
        local_rot,
        drawn: vec![a.position; n],
        drawn_rot: vec![a.rotation; n],
        model: vec![a.position; n],
        root: (Vec3::new(a.position.x, 0.0, a.position.z), heading),
        contacts: Vec::new(),
        clip: String::new(),
        retarget: None,
        bones: 0,
        failure: None,
    })
}

/// Steps the model over `dt`, then the pose drawn: the model's (or the
/// rig's rest), under the current play goal's clip.
fn pose_agent(
    eng: &Engine,
    k: &mut Kin,
    a: &FamilySeen,
    agent: &super::Agent,
    family: &Family,
    dt: f32,
) {
    let heading = facing::heading(a.rotation);
    let velocity = match k.was {
        Some((p, h)) if dt > 0.0 => (
            Vec3::new(a.position.x - p.x, 0.0, a.position.z - p.z) / dt,
            og_core::math::wrap_angle(heading - h) / dt,
        ),
        _ => (Vec3::ZERO, 0.0),
    };
    k.was = Some((a.position, heading));
    let explicit = family.trajectory.len() == TRAJECTORY;
    if let (File::Model(m), Some(state)) = (&*k.file, k.state.as_mut()) {
        k.owed += dt.max(0.0);
        let mut n = (k.owed * RATE + 1e-4).floor() as u32;
        k.owed -= n as f32 / RATE;
        if n > MAX_STEPS {
            n = MAX_STEPS;
            k.owed = 0.0;
        }
        let future = ahead(a, Some(agent), velocity);
        let moving = future[2].0.distance(a.position) > HOLD_SPEED * 0.6;
        let styles = if family.styles.len() == m.styles() {
            family.styles.clone()
        } else {
            goal_style(&m.rig.styles, Some(agent), moving)
        };
        for _ in 0..n {
            let trajectory: [f32; TRAJECTORY] = if explicit {
                family.trajectory[..].try_into().expect("checked length")
            } else {
                // The model's root on the Transform; the future in its frame.
                state.root_xz = [a.position.x, a.position.z];
                state.root_yaw = f64::from(heading);
                let undo = facing::from_heading(-heading);
                let mut t = [0.0; TRAJECTORY];
                for (i, (p, h)) in future.iter().enumerate() {
                    let d = undo * Vec3::new(p.x - a.position.x, 0.0, p.z - a.position.z);
                    let (s, c) = og_core::math::sin_cos(og_core::math::wrap_angle(h - heading));
                    t[4 * i..4 * i + 4].copy_from_slice(&[d.x, d.z, s, c]);
                }
                t
            };
            k.last = Some(m.step(state, &trajectory, &styles, true));
            k.steps += 1;
        }
    }
    // The model's pose (or the rest), in the model's world.
    let (mut world, mut world_rot): (Vec<Vec3>, Vec<Quat>) = match &k.last {
        Some(s) => (
            s.world_pos.iter().map(|p| Vec3::from_array(*p)).collect(),
            s.world_rot.iter().map(ogm::retarget::quat).collect(),
        ),
        None => {
            let (p, r) = rest(&k.file);
            let place = facing::from_heading(heading);
            let at = Vec3::new(a.position.x, 0.0, a.position.z);
            (
                p.iter()
                    .map(|v| at + place * Vec3::from_array(*v))
                    .collect(),
                r.iter().map(|m| place * ogm::retarget::quat(m)).collect(),
            )
        }
    };
    k.model = world.clone();
    k.contacts = k
        .last
        .as_ref()
        .map_or_else(Vec::new, |s| s.contacts.clone());
    k.root = match &k.last {
        Some(s) => (
            Vec3::new(s.root_xz[0], 0.0, s.root_xz[1]),
            s.root_yaw as f32,
        ),
        None => (Vec3::new(a.position.x, 0.0, a.position.z), heading),
    };
    // The frame the pose is drawn in: the model's root, or with a steered
    // trajectory the Transform's (the model's own travel shows).
    let (origin, frame) = if explicit {
        (Vec3::new(a.position.x, 0.0, a.position.z), heading)
    } else {
        k.root
    };
    // A play goal's clip, blended over the model.
    k.clip.clear();
    if let Some(c) = agent.current.filter(|c| c.goal.kind == Kind::Play)
        && let Some(id) = family.clips.get(c.goal.pose as usize)
        && let Ok(clip) = file(eng, id)
        && let File::Clip(clip) = &*clip
        && clip.skeleton == *k.file.skeleton()
    {
        k.clip = id.clone();
        let g = c.goal;
        let f = c.elapsed * g.speed * clip.fps;
        let (cp, cr) = clip_pose(clip, f);
        let rest0 = ogm::retarget::quat(&clip.skeleton.rest[0]);
        let first = Quat::from_array(clip.frame(0)[0]).normalize();
        let (r0, h0) = if a.settings.drive {
            (Vec3::from_array(clip.root[0]), heading_of(first, rest0))
        } else {
            // In place on the Transform: the clip's own travel and turn undone.
            (cp[0], heading_of(cr[0], rest0))
        };
        let (anchor, anchor_heading) = if a.settings.drive {
            (Vec3::new(c.start.x, 0.0, c.start.z), c.start_heading)
        } else {
            (Vec3::new(a.position.x, 0.0, a.position.z), heading)
        };
        let turn = facing::from_heading(anchor_heading - h0);
        let place =
            |p: Vec3| anchor + turn * Vec3::new(p.x - r0.x, 0.0, p.z - r0.z) + Vec3::Y * p.y;
        let w = if g.prepare > 0.0 {
            (c.elapsed / g.prepare)
                .min((g.duration - c.elapsed) / g.prepare)
                .clamp(0.0, 1.0)
        } else {
            1.0
        };
        // The clip lives in the Transform's frame: express the model's pose
        // there too before blending.
        let to_transform = |p: Vec3| {
            let local =
                facing::from_heading(-frame) * Vec3::new(p.x - origin.x, 0.0, p.z - origin.z);
            Vec3::new(a.position.x, 0.0, a.position.z)
                + facing::from_heading(heading) * local
                + Vec3::Y * p.y
        };
        let model_turn = facing::from_heading(heading - frame);
        for j in 0..world.len() {
            let m = to_transform(world[j]);
            world[j] = m.lerp(place(cp[j]), w);
            world_rot[j] = og_core::math::quat_slerp(model_turn * world_rot[j], turn * cr[j], w);
        }
        k.contacts = clip
            .contacts
            .chunks(clip.rig.contact_joints.len())
            .nth(f.clamp(0.0, (clip.frames - 1) as f32) as usize)
            .map_or_else(Vec::new, <[f32]>::to_vec);
        // The pose is now in the Transform's frame.
        let (o, h) = (Vec3::new(a.position.x, 0.0, a.position.z), heading);
        set_local(k, &world, &world_rot, o, h);
    } else {
        set_local(k, &world, &world_rot, origin, frame);
    }
    // As drawn: the character's frame on the Transform (lines at family size).
    k.drawn = k
        .local
        .iter()
        .map(|p| a.position + a.rotation * (Vec3::from_array(*p) * a.scale))
        .collect();
    k.drawn_rot = k
        .local_rot
        .iter()
        .map(|m| (a.rotation * ogm::retarget::quat(m)).normalize())
        .collect();
}

/// The pose in the character's frame: relative to `origin` over the ground,
/// facing `heading`.
fn set_local(k: &mut Kin, world: &[Vec3], rot: &[Quat], origin: Vec3, heading: f32) {
    let undo = facing::from_heading(-heading);
    k.local = world
        .iter()
        .map(|p| {
            let d = undo * Vec3::new(p.x - origin.x, 0.0, p.z - origin.z);
            [d.x, p.y, d.z]
        })
        .collect();
    k.local_rot = rot.iter().map(|q| mat((undo * *q).normalize())).collect();
}

/// og.motion.skeleton: the agent's pose as presented.
pub(crate) fn pose(eng: &Engine, entity: u64) -> Result<wire::MotionSkeletonPose, String> {
    pose_of(&eng.render.borrow().motion, entity)
}

/// The pose of one of the presenter's family agents.
pub(crate) fn pose_of(p: &Presenter, entity: u64) -> Result<wire::MotionSkeletonPose, String> {
    let k = p.families.get(&entity).ok_or_else(|| {
        format!("entity {entity}'s family is not presented yet: a frame presents it")
    })?;
    let s = k.file.skeleton();
    Ok(wire::MotionSkeletonPose {
        joints: s.names.clone(),
        parents: s.parents.clone(),
        positions: k.drawn.clone(),
        rotations: k.drawn_rot.clone(),
        model_positions: k.model.clone(),
        root: k.root.0,
        heading: k.root.1,
        contacts: k.contacts.clone(),
        steps: k.steps,
        clip: k.clip.clone(),
        bones: k.bones,
    })
}
