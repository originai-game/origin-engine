//! The `og.skeleton2d` system: plays 2D rigs ([`crate::Rig2dAsset`]) on
//! `og.Skeleton2D` components by the scaled tick, fires their clip events
//! as `og.Skeleton2DEvent`, and solves each `og.IkTarget2D` against its
//! skeleton's pose to write `reached` and `error`, and keeps the bounding
//! boxes each pose shows ([`Skeleton2dSystem::boxes`], part of its state
//! block) for og.anim.skeleton2dBoxes. The pose itself is a function of the
//! component (rig, clip, time, flipX), its og.Transform and its IK targets
//! ([`skeleton_pose`]), so extraction draws it from the same inputs and
//! nothing visual is kept as state.

use crate::graph2d::{Machine, Played, SpriteGraph, heaviest};
use crate::machine::Phase;
use crate::rig2d::{Affine2, Clip2d, Pose2d, Rig2dAsset, atan2};
use crate::schema::{AnimationGraph, Transform};
use og_core::IdMap;
use og_core::block_form::{BlockForm, Field, Record, Records};
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::glam::Vec2;
use og_core::{Error, ErrorKind, Reflect, Result, Str64};
use og_ecs::{Entity, QueryDesc, StateBlock, SystemContext, SystemDesc, World};
use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard};

/// The system's and the state block's name.
pub const SKELETON2D_SYSTEM: &str = "og.skeleton2d";

/// Plays a clip of a 2D rig at the entity: drawn as textured triangles in
/// the sprite order at `layer`, lit by og.Lighting2D like a sprite there.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Skeleton2D")]
pub struct Skeleton2D {
    /// The rig (og.load.rig2d's `rig`); 0 is none.
    pub rig: u64,
    /// The clip: an index into Rig2DInfo.clips.
    #[reflect(min = 0)]
    pub clip: u32,
    /// Seconds into the clip; written every tick, set it to seek.
    #[reflect(unit = "s", min = 0)]
    pub time: f32,
    /// The playback rate: 1 as authored, negative plays backwards.
    #[reflect(min = -10, max = 10, default = 1, tunable)]
    pub speed: f32,
    /// Wrap at the clip's end; otherwise hold its last pose and set `finished`.
    #[reflect(name = "loop", default = 1)]
    pub looping: bool,
    /// Mirror the rig left to right about the entity's position.
    #[reflect(name = "flipX")]
    pub flip_x: bool,
    /// The sprite layer it draws in.
    pub layer: i32,
    /// The skin it wears: an index into Rig2DInfo.skins (0 the default).
    #[reflect(min = 0)]
    pub skin: u32,
    /// Written: a clip that does not loop reached its end.
    pub finished: bool,
    /// A second clip blended over `clip` by `blend`: an index into Rig2DInfo.clips.
    #[reflect(name = "blendClip", min = 0)]
    pub blend_clip: u32,
    /// Seconds into blendClip; advanced with `time` (by `speed`, wrapping
    /// when `loop`), set it to seek.
    #[reflect(name = "blendTime", unit = "s", min = 0)]
    pub blend_time: f32,
    /// How much of the pose blendClip decides: 0 none, 1 all of it.
    #[reflect(min = 0, max = 1, tunable)]
    pub blend: f32,
}

impl Default for Skeleton2D {
    fn default() -> Self {
        Skeleton2D {
            rig: 0,
            clip: 0,
            time: 0.0,
            speed: 1.0,
            looping: true,
            flip_x: false,
            layer: 0,
            skin: 0,
            finished: false,
            blend_clip: 0,
            blend_time: 0.0,
            blend: 0.0,
        }
    }
}

/// A clip event a 2D skeleton passed in the last tick.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Skeleton2DEvent")]
pub struct Skeleton2DEvent {
    /// The entity with the og.Skeleton2D.
    pub entity: u64,
    /// The clip index.
    pub clip: u32,
    /// The event's name.
    pub name: Str64,
    /// The event's time in the clip.
    #[reflect(unit = "s")]
    pub time: f32,
    /// Empty for the skeleton's own clip; a child armature's name for its
    /// events (`clip` and `time` are then the child's).
    pub armature: Str64,
}

/// Moves one IK constraint's target of a 2D skeleton (a foot to the
/// ground under it, a hand to a ledge).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.IkTarget2D")]
pub struct IkTarget2D {
    /// The entity with the og.Skeleton2D.
    pub skeleton: u64,
    /// The constraint: an index into Rig2DInfo.constraints.
    #[reflect(min = 0)]
    pub constraint: u32,
    /// Where the chain should reach, in the frame the skeleton's og.Transform is written in.
    #[reflect(unit = "m")]
    pub target: Vec2,
    /// How much of the solve applies (0 the animated pose, 1 solved), times
    /// the constraint's own weight (its `weight` line or its clip's IK keys).
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// The distance at which the target counts as reached.
    #[reflect(min = 0, default = 0.01, unit = "m")]
    pub tolerance: f32,
    /// Written: the chain's tip is within `tolerance` of the target.
    pub reached: bool,
    /// Written: how far the tip is from the target after solving.
    #[reflect(unit = "m")]
    pub error: f32,
}

impl Default for IkTarget2D {
    fn default() -> Self {
        IkTarget2D {
            skeleton: 0,
            constraint: 0,
            target: Vec2::ZERO,
            weight: 1.0,
            tolerance: 0.01,
            reached: false,
            error: 0.0,
        }
    }
}

/// The transform from a rig's pixels to the frame its entity's og.Transform
/// is in: scaled by 1 / unit, mirrored by flipX, then the Transform's
/// position, turn about z and scale.
pub fn skeleton_frame(rig: &Rig2dAsset, t: &Transform, flip_x: bool) -> Affine2 {
    let q = t.quaternion;
    let degrees =
        (2.0 * atan2(f64::from(q.z), f64::from(q.w)) * 180.0 / std::f64::consts::PI) as f32;
    let place = Affine2::trs(t.position.x, t.position.y, degrees, t.scale.x, t.scale.y);
    let s = 1.0 / rig.unit;
    place.mul(&Affine2::trs(0.0, 0.0, 0.0, if flip_x { -s } else { s }, s))
}

/// The pose of a skeleton whose rig-to-parent frame is `frame`, with IK
/// `targets` (constraint, target in that frame, weight).
pub fn skeleton_pose(
    rig: &Rig2dAsset,
    s: &Skeleton2D,
    frame: &Affine2,
    targets: &[(u32, Vec2, f32)],
) -> Pose2d {
    let inv = frame.inverse();
    let t: Vec<(usize, [f32; 2], f32)> = targets
        .iter()
        .map(|(c, p, w)| (*c as usize, inv.apply(p.x, p.y), *w))
        .collect();
    let blend = rig
        .clips
        .get(s.blend_clip as usize)
        .filter(|_| s.blend > 0.0)
        .map(|c| (c, s.blend_time, s.blend.clamp(0.0, 1.0)));
    rig.pose_blend_in_skin(rig.clips.get(s.clip as usize), s.time, blend, &t, s.skin)
}

/// A bounding box a skeleton's pose showed: its slot (`slot/child-slot`
/// inside a child armature), its attachment's name and its polygon in the
/// frame the skeleton's og.Transform is written in.
#[derive(Clone, Debug, PartialEq)]
pub struct Skeleton2dBox {
    pub slot: String,
    pub name: String,
    pub points: Vec<Vec2>,
}

/// Per entity: what it played last tick, to tell a new clip or a seek.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Playback {
    rig: u64,
    clip: u32,
    time: f32,
}

#[derive(Default)]
struct Shared {
    rigs: IdMap<u64, Arc<Rig2dAsset>>,
    graphs: IdMap<u64, Arc<SpriteGraph>>,
    playback: IdMap<u64, Playback>,
    /// Per skeleton an og.AnimationGraph drives: its machine.
    driven: IdMap<u64, Machine>,
    /// Per skeleton whose rig has boxes: the boxes its last pose showed.
    boxes: IdMap<u64, Vec<Skeleton2dBox>>,
}

fn lock(m: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Registers 2D rigs and reads them back for drawing.
#[derive(Clone)]
pub struct Skeleton2dSystem {
    shared: Arc<Mutex<Shared>>,
}

impl Skeleton2dSystem {
    /// Registers (or replaces) rig `handle` (not 0). Validates the rig before accepting it.
    pub fn add_rig(&self, handle: u64, rig: Rig2dAsset) -> Result<()> {
        if handle == 0 {
            return Err(Error::new(ErrorKind::Invalid, "rig handle 0 means none"));
        }
        rig.validate()?;
        lock(&self.shared).rigs.insert(handle, Arc::new(rig));
        Ok(())
    }

    /// Drops rig `handle`: a skeleton still naming it poses nothing, as one
    /// naming an unknown rig.
    pub fn remove_rig(&self, handle: u64) {
        lock(&self.shared).rigs.remove(&handle);
    }

    pub fn rig(&self, handle: u64) -> Option<Arc<Rig2dAsset>> {
        lock(&self.shared).rigs.get(&handle).cloned()
    }

    /// Registers (or replaces) graph `handle` (not 0) for the skeletons an
    /// og.AnimationGraph of it drives.
    pub fn add_graph(&self, handle: u64, graph: Arc<SpriteGraph>) -> Result<()> {
        if handle == 0 {
            return Err(Error::new(ErrorKind::Invalid, "graph handle 0 means none"));
        }
        lock(&self.shared).graphs.insert(handle, graph);
        Ok(())
    }

    /// Drops graph `handle`: an og.AnimationGraph still naming it drives
    /// nothing, as one naming an unknown graph.
    pub fn remove_graph(&self, handle: u64) {
        lock(&self.shared).graphs.remove(&handle);
    }

    /// The bounding boxes skeleton `entity` (its bits) showed when
    /// og.skeleton2d last posed it; `None` before that, or when it has no
    /// og.Skeleton2D with a loaded rig.
    pub fn boxes(&self, entity: u64) -> Option<Vec<Skeleton2dBox>> {
        lock(&self.shared).boxes.get(&entity).cloned()
    }

    /// Model-space frame of bone `bone` (or index `node` when `bone` is empty)
    /// on a 2D skeleton entity, for `og.BoneAttachment`.
    pub fn bone_frame(
        &self,
        world: &World,
        parent: Entity,
        bone: &str,
        node: u32,
        inherit_scale: bool,
    ) -> Result<Option<og_core::glam::Mat4>> {
        let Ok(s) = world.get::<Skeleton2D>(parent) else {
            return Ok(None);
        };
        let rig = {
            let sh = lock(&self.shared);
            let Some(rig) = sh.rigs.get(&s.rig).cloned() else {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    "og.BoneAttachment's 2D rig asset is not loaded",
                ));
            };
            rig
        };
        let t = world.get::<Transform>(parent).unwrap_or_default();
        let mut ik_targets = Vec::new();
        if let Ok(q) = world.query(&QueryDesc::new().read::<IkTarget2D>()) {
            for a in q {
                for &e in a.entities() {
                    if let Ok(tk) = world.get::<IkTarget2D>(e)
                        && tk.skeleton == parent.to_bits()
                    {
                        ik_targets.push((tk.constraint, tk.target, tk.weight));
                    }
                }
            }
        }
        let frame = skeleton_frame(&rig, &t, s.flip_x);
        let pose = skeleton_pose(&rig, &s, &frame, &ik_targets);
        let idx = if !bone.is_empty() {
            rig.bones
                .iter()
                .position(|b| b.name == bone)
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::Invalid,
                        format!("og.BoneAttachment: 2D rig has no bone '{bone}'"),
                    )
                })?
        } else {
            let i = node as usize;
            if i >= rig.bones.len() {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    format!(
                        "og.BoneAttachment: node {node} is out of range ({} bones)",
                        rig.bones.len()
                    ),
                ));
            }
            i
        };
        let inv_unit = 1.0 / rig.unit;
        let rig_to_model = Affine2::trs(
            0.0,
            0.0,
            0.0,
            if s.flip_x { -inv_unit } else { inv_unit },
            inv_unit,
        );
        let m = rig_to_model.mul(&pose.world[idx]);
        let mut mat = og_core::glam::Mat4::from_cols(
            og_core::glam::Vec4::new(m.a, m.b, 0.0, 0.0),
            og_core::glam::Vec4::new(m.c, m.d, 0.0, 0.0),
            og_core::glam::Vec4::new(0.0, 0.0, 1.0, 0.0),
            og_core::glam::Vec4::new(m.tx, m.ty, 0.0, 1.0),
        );
        if !inherit_scale {
            mat = crate::named_params::orthonormalize_basis(mat);
        }
        Ok(Some(mat))
    }
}

/// Registers og.Skeleton2D, og.Skeleton2DEvent and og.IkTarget2D and
/// schedules `og.skeleton2d` here, with its state block.
pub fn install_skeleton2d(world: &mut World) -> Result<Skeleton2dSystem> {
    world.register::<Transform>()?;
    world.register::<Skeleton2D>()?;
    world.register::<Skeleton2DEvent>()?;
    world.register::<IkTarget2D>()?;
    world.register::<AnimationGraph>()?;
    let shared = Arc::new(Mutex::new(Shared::default()));
    let desc = SystemDesc::new(SKELETON2D_SYSTEM)
        .read::<Transform>()
        .write::<Skeleton2D>()
        .write::<IkTarget2D>()
        .write::<Skeleton2DEvent>()
        .write::<AnimationGraph>()
        .query(QueryDesc::new().write::<Skeleton2D>())
        .query(QueryDesc::new().write::<IkTarget2D>())
        .query(
            QueryDesc::new()
                .read::<Skeleton2D>()
                .write::<AnimationGraph>(),
        );
    let s = shared.clone();
    world.add_system(desc, move |ctx| run(ctx, &s))?;
    world.add_state_block(SKELETON2D_SYSTEM, Box::new(SkeletonState(shared.clone())))?;
    Ok(Skeleton2dSystem { shared })
}

/// The most events one skeleton sends per tick.
const MAX_EVENTS: usize = 64;

fn run(ctx: &mut SystemContext<'_>, shared: &Mutex<Shared>) -> Result<()> {
    let dt = ctx.scaled_dt();
    let groups = ctx.time_groups();
    let mut skeletons: Vec<Entity> = Vec::new();
    for a in ctx.query(0)? {
        skeletons.extend_from_slice(a.entities());
    }
    let mut targets: Vec<Entity> = Vec::new();
    for a in ctx.query(1)? {
        targets.extend_from_slice(a.entities());
    }
    let mut graphed = std::collections::BTreeSet::new();
    for a in ctx.query(2)? {
        graphed.extend(a.entities().iter().map(|e| e.to_bits()));
    }
    let mut sh = lock(shared);
    let mut events = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut driven_seen = std::collections::BTreeSet::new();
    let mut resolved: Vec<(Entity, Skeleton2D, Arc<Rig2dAsset>)> =
        Vec::with_capacity(skeletons.len());
    for &e in &skeletons {
        let key = e.to_bits();
        let mut s: Skeleton2D = ctx.get(e)?;
        let orig_s = s;
        let Some(rig) = sh.rigs.get(&s.rig).cloned() else {
            continue;
        };
        if graphed.contains(&key) {
            let mut comp: AnimationGraph = ctx.get(e)?;
            let orig_comp = comp;
            if let Some(graph) = sh.graphs.get(&comp.asset).cloned() {
                seen.insert(key);
                driven_seen.insert(key);
                let gdt = ctx.group_dt(groups.as_ref(), e, dt);
                let m = sh.driven.entry(key).or_default();
                drive(key, &mut s, &mut comp, m, &graph, &rig, gdt, &mut events);
                if comp != orig_comp {
                    ctx.set(e, comp)?;
                }
                if s != orig_s {
                    ctx.set(e, s)?;
                }
                sh.playback.insert(
                    key,
                    Playback {
                        rig: s.rig,
                        clip: s.clip,
                        time: s.time,
                    },
                );
                resolved.push((e, s, rig));
                continue;
            }
        }
        let Some(clip) = rig.clips.get(s.clip as usize) else {
            resolved.push((e, s, rig));
            continue;
        };
        seen.insert(key);
        let prev = sh.playback.get(&key).copied();
        let fresh = prev.is_none_or(|p| p.clip != s.clip || p.rig != s.rig);
        let mut from = s.time;
        if fresh {
            // A new clip starts at 0 (firing the events at 0), unless the
            // game set the time in the same tick: a seek fires none.
            if prev.is_some_and(|p| p.time == s.time) {
                s.time = 0.0;
            }
            s.finished = false;
            from = if s.time == 0.0 { -1.0 } else { s.time };
        } else if prev.is_some_and(|p| p.time != s.time) {
            s.finished = false;
        }
        let d = clip.duration;
        let step = ctx.group_dt(groups.as_ref(), e, dt) * s.speed.clamp(-10.0, 10.0);
        let mut fired = Vec::new();
        // The stretches of the clip's time played this tick (forward, or
        // backward when `step` is negative), for child armatures' events.
        let mut spans: Vec<(f32, f32)> = Vec::new();
        if !s.finished {
            let to = s.time + step;
            if s.looping {
                // Events crossed on the way, cycle by cycle.
                if step >= 0.0 {
                    let mut lo = from;
                    let mut hi = to;
                    for _ in 0..MAX_EVENTS {
                        fired.extend(
                            clip.events
                                .iter()
                                .filter(|(t, _)| *t > lo && *t <= hi.min(d)),
                        );
                        spans.push((lo, hi.min(d)));
                        if hi < d {
                            break;
                        }
                        hi -= d;
                        lo = -1.0;
                    }
                    s.time = to - d * (to / d).floor();
                } else {
                    let (mut lo, mut hi) = (to, from.max(0.0));
                    for _ in 0..MAX_EVENTS {
                        fired.extend(
                            clip.events
                                .iter()
                                .filter(|(t, _)| *t >= lo.max(0.0) && *t < hi),
                        );
                        spans.push((lo.max(0.0), hi));
                        if lo >= 0.0 {
                            break;
                        }
                        lo += d;
                        hi = d;
                    }
                    s.time = to - d * (to / d).floor();
                }
            } else {
                let to = to.clamp(0.0, d);
                let (lo, hi) = if step >= 0.0 { (from, to) } else { (to, from) };
                fired.extend(clip.events.iter().filter(|(t, _)| *t > lo && *t <= hi));
                spans.push((lo, hi));
                s.time = to;
                s.finished = (step > 0.0 && to >= d) || (step < 0.0 && to <= 0.0);
            }
        }
        // The blended clip plays along at the same rate.
        if s.blend > 0.0
            && let Some(b) = rig.clips.get(s.blend_clip as usize)
            && b.duration > 0.0
        {
            let t = s.blend_time + step;
            s.blend_time = if s.looping {
                t - b.duration * (t / b.duration).floor()
            } else {
                t.clamp(0.0, b.duration)
            };
        }
        for (t, name) in fired.into_iter().take(MAX_EVENTS) {
            if let Ok(name) = Str64::new(name) {
                events.push(Skeleton2DEvent {
                    entity: key,
                    clip: s.clip,
                    name,
                    time: *t,
                    armature: Str64::default(),
                });
            }
        }
        if rig.has_children() && spans.iter().any(|(lo, hi)| hi > lo) {
            let pose = rig.pose_in_skin(Some(clip), s.time, &[], s.skin);
            for (arm, c, t, name) in rig
                .child_events(Some(clip), &spans, step < 0.0, &pose)
                .into_iter()
                .take(MAX_EVENTS)
            {
                if let (Ok(name), Ok(armature)) = (Str64::new(&name), Str64::new(&arm)) {
                    events.push(Skeleton2DEvent {
                        entity: key,
                        clip: c,
                        name,
                        time: t,
                        armature,
                    });
                }
            }
        }
        if s != orig_s {
            ctx.set(e, s)?;
        }
        sh.playback.insert(
            key,
            Playback {
                rig: s.rig,
                clip: s.clip,
                time: s.time,
            },
        );
        resolved.push((e, s, rig));
    }
    sh.playback.retain(|k, _| seen.contains(k));
    sh.driven.retain(|k, _| driven_seen.contains(k));
    // Each skeleton with IK targets or boxes posed at the new time: the
    // targets' `reached` and `error`, and the boxes the pose shows.
    let mut by_skeleton: IdMap<u64, Vec<(Entity, IkTarget2D)>> = IdMap::new();
    for e in targets {
        let t: IkTarget2D = ctx.get(e)?;
        by_skeleton.entry(t.skeleton).or_default().push((e, t));
    }
    let mut boxes = IdMap::new();
    for (e, s, rig) in resolved {
        let key = e.to_bits();
        let list = by_skeleton.remove(&key).unwrap_or_default();
        let has_boxes = rig.has_boxes();
        if list.is_empty() && !has_boxes {
            continue;
        }
        let place = ctx.try_get::<Transform>(e)?.unwrap_or_default();
        let frame = skeleton_frame(&rig, &place, s.flip_x);
        let goals: Vec<(u32, Vec2, f32)> = list
            .iter()
            .map(|(_, t)| (t.constraint, t.target, t.weight))
            .collect();
        let pose = skeleton_pose(&rig, &s, &frame, &goals);
        // Pixels to the Transform's frame: the frame's scale along x.
        let scale = (frame.a * frame.a + frame.b * frame.b).sqrt();
        for (e, mut t) in list {
            let Some(err) = pose.ik_error.get(t.constraint as usize) else {
                continue;
            };
            let orig_t = t;
            t.error = err * scale;
            t.reached = t.error <= t.tolerance;
            if t != orig_t {
                ctx.set(e, t)?;
            }
        }
        if has_boxes {
            let shown = rig
                .boxes(&pose)
                .into_iter()
                .map(|b| Skeleton2dBox {
                    slot: b.slot,
                    name: b.name,
                    points: b
                        .points
                        .iter()
                        .map(|p| Vec2::from(frame.apply_to(*p)))
                        .collect(),
                })
                .collect();
            boxes.insert(key, shown);
        }
    }
    sh.boxes = boxes;
    drop(sh);
    for ev in events {
        ctx.send(ev)?;
    }
    Ok(())
}

/// Steps the graph that drives skeleton `s` by `dt`: the two heaviest
/// clip leaves become its clip and blendClip with their times and
/// `blend`, and every clip event either passes is sent.
#[allow(clippy::too_many_arguments)]
fn drive(
    key: u64,
    s: &mut Skeleton2D,
    comp: &mut AnimationGraph,
    m: &mut Machine,
    graph: &SpriteGraph,
    rig: &Rig2dAsset,
    dt: f32,
    events: &mut Vec<Skeleton2DEvent>,
) {
    let clip_of = |id: u64| rig.clip(graph.name(id));
    let mut played = m.step(comp.asset, graph, comp, dt, true, &|id| {
        clip_of(id).map(|c| rig.clips[c as usize].duration)
    });
    let Some(a) = heaviest(&played) else {
        s.blend = 0.0;
        return;
    };
    if let Some(i) = played.iter().rposition(|p| *p == a) {
        played.remove(i);
    }
    let b = heaviest(&played);
    let at = |p: &Played, ph: Phase| -> (u32, &Clip2d, f32) {
        let c = clip_of(p.clip).expect("a played clip is the rig's");
        let clip = &rig.clips[c as usize];
        let t = if p.looping || ph.cycles == 0 {
            ph.frac * clip.duration
        } else {
            clip.duration
        };
        (c, clip, t)
    };
    let (ca, _, ta) = at(&a, a.after);
    s.clip = ca;
    s.time = ta;
    s.looping = a.looping;
    s.finished = !a.looping && a.after.cycles >= 1;
    match b {
        Some(b) => {
            let (cb, _, tb) = at(&b, b.after);
            s.blend_clip = cb;
            s.blend_time = tb;
            s.blend = b.weight / (a.weight + b.weight);
        }
        None => {
            s.blend_clip = ca;
            s.blend_time = ta;
            s.blend = 0.0;
        }
    }
    // Events: each leaf's clip from its time before this tick to after.
    let mut sent = 0;
    let mut done: Vec<u32> = Vec::new();
    for p in std::iter::once(a).chain(b) {
        let (c, clip, t1) = at(&p, p.after);
        if done.contains(&c) {
            continue;
        }
        done.push(c);
        let (_, _, t0) = at(&p, p.before);
        let d = clip.duration;
        // A state just entered fires the events at its start.
        let mut lo = if p.before == Phase::default() {
            -1.0
        } else {
            t0
        };
        let mut spans = Vec::new();
        if p.looping && p.wraps > 0 {
            spans.push((lo, d));
            for _ in 1..p.wraps.min(MAX_EVENTS as i32) {
                spans.push((-1.0, d));
            }
            lo = -1.0;
        }
        spans.push((lo, t1));
        for &(lo, hi) in &spans {
            for (t, name) in clip.events.iter().filter(|(t, _)| *t > lo && *t <= hi) {
                if sent >= MAX_EVENTS {
                    return;
                }
                if let Ok(name) = Str64::new(name) {
                    events.push(Skeleton2DEvent {
                        entity: key,
                        clip: c,
                        name,
                        time: *t,
                        armature: Str64::default(),
                    });
                    sent += 1;
                }
            }
        }
        if rig.has_children() && spans.iter().any(|(lo, hi)| hi > lo) {
            let pose = rig.pose_in_skin(Some(clip), t1, &[], s.skin);
            for (arm, cc, t, name) in rig.child_events(Some(clip), &spans, false, &pose) {
                if sent >= MAX_EVENTS {
                    return;
                }
                if let (Ok(name), Ok(armature)) = (Str64::new(&name), Str64::new(&arm)) {
                    events.push(Skeleton2DEvent {
                        entity: key,
                        clip: cc,
                        name,
                        time: t,
                        armature,
                    });
                    sent += 1;
                }
            }
        }
    }
}

struct SkeletonState(Arc<Mutex<Shared>>);

/// The state block's contents: the playback, the boxes and the graph-driven skeletons.
type Saved = (
    IdMap<u64, Playback>,
    IdMap<u64, Vec<Skeleton2dBox>>,
    IdMap<u64, Machine>,
);

impl StateBlock for SkeletonState {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |out: &mut Vec<u8>| {
            let sh = lock(&self.0);
            let mut w = ByteWriter::new(out);
            w.length(sh.playback.len());
            for (k, p) in &sh.playback {
                w.u64(*k);
                w.u64(p.rig);
                w.u32(p.clip);
                w.f32(p.time);
            }
            w.length(sh.boxes.len());
            for (k, list) in &sh.boxes {
                w.u64(*k);
                w.length(list.len());
                for b in list {
                    w.str(&b.slot);
                    w.str(&b.name);
                    w.length(b.points.len());
                    for p in &b.points {
                        w.vec2(*p);
                    }
                }
            }
            // Graph-driven skeletons, written only when there are some (so a
            // world without graphs saves, and hashes, as before).
            if !sh.driven.is_empty() {
                w.length(sh.driven.len());
                for (k, m) in &sh.driven {
                    w.u64(*k);
                    m.save(&mut w);
                }
            }
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        let mut r = ByteReader::new(bytes, "og.skeleton2d state block");
        let n = r.count(24)?;
        let mut playback = IdMap::new();
        for _ in 0..n {
            let key = r.u64()?;
            playback.insert(
                key,
                Playback {
                    rig: r.u64()?,
                    clip: r.u32()?,
                    time: r.f32()?,
                },
            );
        }
        let mut boxes = IdMap::new();
        for _ in 0..r.count(12)? {
            let key = r.u64()?;
            let mut list = Vec::new();
            for _ in 0..r.count(12)? {
                let slot = r.string()?;
                let name = r.string()?;
                let points = (0..r.count(8)?)
                    .map(|_| r.vec2())
                    .collect::<Result<Vec<_>>>()?;
                list.push(Skeleton2dBox { slot, name, points });
            }
            boxes.insert(key, list);
        }
        let mut driven = IdMap::new();
        if !r.is_done() {
            for _ in 0..r.count(20)? {
                let k = r.u64()?;
                driven.insert(k, Machine::load(&mut r)?);
            }
            r.finish()?;
        }
        let saved: Saved = (playback, boxes, driven);
        Ok(Box::new(saved))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let (playback, boxes, driven) = decoded
            .map(|d| *d.downcast::<Saved>().expect("decoded by SkeletonState"))
            .unwrap_or_default();
        let mut sh = lock(&self.0);
        sh.playback = playback;
        sh.boxes = boxes;
        sh.driven = driven;
    }

    /// The boxes are in the frame their skeleton's Transform is written in:
    /// they move with a root.
    fn shift(&mut self, s: &og_ecs::Shift) {
        let mut sh = lock(&self.0);
        for (k, list) in sh.boxes.iter_mut() {
            let d = s.of(*k);
            for b in list {
                for p in &mut b.points {
                    *p = (p.as_dvec2() + d.truncate()).as_vec2();
                }
            }
        }
    }

    /// Per entity a `skeleton` record (its playback), a `boxes` record per
    /// box its last pose showed (by index), and per graph-driven skeleton a
    /// `graph` record (the graph handle) and a `layer` record per graph
    /// layer, by index.
    fn form(&self, bytes: &[u8]) -> Result<BlockForm> {
        let (playback, boxes, driven) = *self
            .decode(bytes)?
            .downcast::<Saved>()
            .expect("decoded by SkeletonState");
        let mut entities = Vec::new();
        for (&e, p) in &playback {
            entities.push(
                Record::new(e, "skeleton")
                    .field("rig", Field::of(&p.rig))
                    .field("clip", Field::of(&p.clip))
                    .field("time", Field::of(&p.time)),
            );
        }
        for (&e, list) in &boxes {
            for (i, b) in list.iter().enumerate() {
                let points: Vec<[f32; 2]> = b.points.iter().map(|p| p.to_array()).collect();
                entities.push(
                    Record::new(e, "boxes")
                        .key(Field::of(&i))
                        .field("slot", Field::of(&b.slot))
                        .field("name", Field::of(&b.name))
                        .field("points", Field::of(&points)),
                );
            }
        }
        for (&e, m) in &driven {
            entities.push(Record::new(e, "graph").field("graph", Field::Handle(m.asset)));
            for (i, l) in m.layers.iter().enumerate() {
                entities.push(l.record(e, i));
            }
        }
        Ok(BlockForm::Entities(Records {
            global: Vec::new(),
            entities,
        }))
    }
}
