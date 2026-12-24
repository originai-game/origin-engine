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
//! 2. **A clip.** Through a play goal the clip's frame (put on the
//!    family's skeleton when it is another's) at the goal's
//!    elapsed time is drawn, along its own path from where the goal
//!    started (drive) or in place on the Transform, blended in and out over
//!    the goal's blend; the model keeps stepping beneath it.
//! 3. **The composition** ([`ogm::compose`]), on a tick the agent is
//!    drawn: og.motion.layer's clips over their masks, a change of source
//!    (the clip drawn, a layer started or dropped, a new family on the same
//!    skeleton) inertialised, and the feet fitted to the physics ground
//!    under them (not in a jump's flight).
//! 4. **The draw.** On an og.Skeleton, retargeted to its bones
//!    ([`ogm::Retarget`]) as the joint palette; without one, or with
//!    preview, as lines between the joints (development builds).
//!
//! Every agent's model steps every tick, the agents of one model in one
//! batch ([`ogm::Lmm::step_many`], the same bits as alone). Drawing is
//! tiered by distance from the camera ([`EVERY`]): a far agent is composed
//! and drawn every fourth tick, its last palette shown between.
//!
//! Deterministic: the model is the same bits on every host and is stepped
//! from the tick's inputs alone, so a capture and a checkpoint reproduce.
//! Presentation only: nothing here writes the world.

use super::*;
use crate::bind::motion::family::{clip_on, heading_of, skeleton_id, skeleton_of};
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
    /// What the pose was drawn from (the clip, the layers): a change is a cut.
    key: Option<String>,
    inertia: ogm::Inertia,
    /// The half-life the last cut settles in, s.
    settle: f32,
    footing: ogm::Footing,
    /// The layers drawn.
    layers: Vec<String>,
    /// How it is drawn by its distance (MotionSkeletonPose.tier).
    tier: u32,
    /// Time since it was last drawn, s.
    owed_draw: f32,
    drawn_once: bool,
    /// The palette and node matrices last drawn, for the ticks between draws.
    palette: Option<(Vec<Mat4>, Vec<Mat4>)>,
    driven: Vec<og_anim::DrivenMorph>,
    previous_driven: Vec<og_anim::DrivenMorph>,
    /// The drawn pose's box in its own frame (about the root joint,
    /// turned by its heading): centre offset and half extents, eased over
    /// [`BOX_EASE`] s, for og.FramingCamera.
    frame_box: Option<(Vec3, Vec3)>,
}

impl Kin {
    pub(crate) fn apply_morphs(&self, out: &mut og_anim::AnimOutput, alpha: Option<f32>) {
        // Only current component slots survive a held draw or a driver removal.
        for m in &mut out.driven {
            if let Some(now) = self.driven.iter().find(|d| d.same(m)) {
                m.weight = now.weight;
                if let Some(a) = alpha
                    && let Some(old) = self.previous_driven.iter().find(|d| d.same(m))
                {
                    m.weight = old.weight + (m.weight - old.weight) * a;
                }
            }
        }
    }

    /// What the presentation hash and a checkpoint compare.
    pub(crate) fn digest(&self) -> String {
        format!(
            "{}|{}|{:?}|{:?}|{:?}|{:?}|{}|{:?}|{:?}|{}",
            self.serial,
            self.steps,
            self.owed,
            self.state,
            self.drawn,
            self.contacts,
            self.clip,
            self.inertia,
            self.footing,
            self.tier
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
pub(super) fn ahead(
    a: &FamilySeen,
    agent: Option<&super::Agent>,
    velocity: (Vec3, f32),
) -> [(Vec3, f32); 3] {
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

/// Where a family agent is drawn by its distance from the camera, m: within
/// [`NEAR`] at tier 0, within [`MIDDLE`] at tier 1, beyond at tier 2.
const NEAR: f32 = 15.0;
const MIDDLE: f32 = 40.0;
/// The most agents drawn at tier 0; the rest of the near ones are tier 1.
const NEAR_BUDGET: usize = 24;
/// Every how many ticks each tier is drawn.
const EVERY: [u64; 3] = [1, 2, 4];
/// The half-life a change of source settles in, s (a play goal's blend
/// sets its own).
const SETTLE: f32 = 0.08;

/// What one agent's model is asked this tick.
struct Ask {
    entity: u64,
    steps: u32,
    explicit: bool,
    trajectory: [f32; TRAJECTORY],
    styles: Vec<f32>,
    /// Where the model's root is put before each step (unless explicit).
    at: (Vec3, f32),
}

/// One tick of every family agent: their models stepped (one batch per
/// model), then each pose composed and drawn.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step(
    eng: &Engine,
    kin: &mut BTreeMap<u64, Kin>,
    palettes: &mut IdMap<u64, Vec<Mat4>>,
    nodes: &mut IdMap<u64, Vec<Mat4>>,
    generated: &mut BTreeSet<u64>,
    lines: &mut Vec<og_render::Lines>,
    failures: &mut BTreeMap<u64, String>,
    bodies: &BTreeMap<u64, super::embodied::Body>,
    (agents, goals, sys): (&[FamilySeen], &Goals, Option<&og_anim::AnimationSystem>),
    (physics, camera, tick): (Option<&og_physics::PhysicsQuery>, Option<Vec3>, u64),
    dt: f32,
) {
    failures.retain(|e, _| agents.iter().any(|a| a.entity == *e));
    let mut carried: BTreeMap<u64, Kin> = BTreeMap::new();
    kin.retain(|e, _| agents.iter().any(|a| a.entity == *e));
    // 1. Start an agent whose family is new; a new family on the same
    // skeleton is carried on from the pose drawn.
    for a in agents {
        let Some(family) = goals.agents.get(&a.entity).and_then(|g| g.family.as_ref()) else {
            continue;
        };
        if kin.get(&a.entity).is_none_or(|k| k.serial != family.serial) {
            if let Some(old) = kin.remove(&a.entity) {
                carried.insert(a.entity, old);
            }
            match start(eng, a, family) {
                Ok(mut k) => {
                    if let Some(old) = carried.remove(&a.entity)
                        && old.file.skeleton() == k.file.skeleton()
                    {
                        k.inertia = old.inertia;
                        k.key = old.key;
                    }
                    kin.insert(a.entity, k);
                    failures.remove(&a.entity);
                }
                Err(why) => {
                    failures.insert(a.entity, why);
                }
            }
        }
    }
    // 2. What each model is asked.
    let mut asks: Vec<Ask> = Vec::new();
    for a in agents {
        let (Some(agent), Some(k)) = (goals.agents.get(&a.entity), kin.get_mut(&a.entity)) else {
            continue;
        };
        let family = agent.family.as_ref().expect("seen agents have a family");
        // An embodied agent's pose is its body's (`embodied`), not a model's.
        if bodies.contains_key(&a.entity) {
            continue;
        }
        if let Some(ask) = ask(k, a, agent, family, dt) {
            asks.push(ask);
        }
    }
    // 3. Every model's steps, one batch per model and step.
    let mut models: Vec<Arc<File>> = Vec::new();
    for ask in &asks {
        let f = &kin[&ask.entity].file;
        if !models.iter().any(|m| Arc::ptr_eq(m, f)) {
            models.push(f.clone());
        }
    }
    for model in &models {
        let File::Model(m) = &**model else { continue };
        let mine: Vec<&Ask> = asks
            .iter()
            .filter(|ask| Arc::ptr_eq(&kin[&ask.entity].file, model))
            .collect();
        let rounds = mine.iter().map(|ask| ask.steps).max().unwrap_or(0);
        for round in 0..rounds {
            let now: Vec<&Ask> = mine
                .iter()
                .copied()
                .filter(|ask| ask.steps > round)
                .collect();
            let mut states: Vec<&mut ogm::State> = Vec::with_capacity(now.len());
            let mut it = kin.iter_mut().peekable();
            for ask in &now {
                // `now` is in entity order, as the map.
                let k = loop {
                    let (e, k) = it.next().expect("every ask has its agent");
                    if *e == ask.entity {
                        break k;
                    }
                };
                let state = k.state.as_mut().expect("a model agent has a state");
                if !ask.explicit {
                    // The model's root on the Transform; the future in its frame.
                    state.root_xz = [ask.at.0.x, ask.at.0.z];
                    state.root_yaw = f64::from(ask.at.1);
                }
                states.push(state);
            }
            let trajectories: Vec<[f32; TRAJECTORY]> = now.iter().map(|a| a.trajectory).collect();
            let styles: Vec<&[f32]> = now.iter().map(|a| a.styles.as_slice()).collect();
            let steps = m.step_many(&mut states, &trajectories, &styles, true);
            drop(states);
            for (ask, s) in now.iter().zip(steps) {
                let k = kin.get_mut(&ask.entity).expect("asked above");
                k.last = Some(s);
                k.steps += 1;
            }
        }
    }
    // Draw tiers: by distance from the camera, the nearest first.
    let mut order: Vec<(f32, u64)> = agents
        .iter()
        .map(|a| (camera.map_or(0.0, |c| c.distance(a.position)), a.entity))
        .collect();
    order.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
    let mut tiers: BTreeMap<u64, u32> = BTreeMap::new();
    for (rank, (d, e)) in order.iter().enumerate() {
        let tier = if *d <= NEAR && rank < NEAR_BUDGET {
            0
        } else if *d <= MIDDLE {
            1
        } else {
            2
        };
        tiers.insert(*e, tier);
    }
    // 4. Each pose composed and drawn.
    for a in agents {
        let Some(agent) = goals.agents.get(&a.entity) else {
            continue;
        };
        let Some(family) = &agent.family else {
            continue;
        };
        let Some(k) = kin.get_mut(&a.entity) else {
            continue;
        };
        let body = bodies.get(&a.entity);
        match body {
            Some(b) => pose_body(k, a, b),
            None => pose_agent(eng, k, a, agent, family),
        }
        k.tier = tiers.get(&a.entity).copied().unwrap_or(0);
        k.owed_draw += dt.max(0.0);
        let due = (tick.wrapping_add(a.entity)) % EVERY[k.tier as usize] == 0;
        k.previous_driven.clone_from(&k.driven);
        if !due && k.drawn_once {
            // Not this tick: the last palette again.
            if let Some((palette, node)) = &k.palette {
                palettes.insert(a.entity, palette.clone());
                nodes.insert(a.entity, node.clone());
            }
            generated.insert(a.entity);
            continue;
        }
        let dt = std::mem::take(&mut k.owed_draw);
        k.drawn_once = true;
        // The og.Skeleton's retarget, ready before the pose is fitted at its size.
        let asset = match (a.skeleton, sys) {
            (Some((handle, _)), Some(sys)) => sys.skeleton(handle).map(|s| (handle, s)),
            _ => None,
        };
        if let Some((handle, asset)) = &asset
            && k.retarget.as_ref().is_none_or(|(h, _)| h != handle)
        {
            let r = Retarget::new(k.file.skeleton(), asset, &family.bones).map(Arc::new);
            k.retarget = Some((*handle, r));
        }
        // A body is drawn at its own size: its mesh is shrunk to it below.
        let size = match (&asset, &k.retarget, body) {
            (Some(_), Some((_, Ok(rt))), None) => rt.scale() * a.scale,
            _ => a.scale,
        };
        // A body's feet are where physics has them: no footing fitted.
        let physics = physics.filter(|_| body.is_none());
        compose(eng, k, a, agent, family, physics, size, dt);
        // The draw: the og.Skeleton's palette, or lines.
        let mut drawn_on_skin = false;
        k.palette = None;
        k.driven.clear();
        if let (Some((_, asset)), Some((handle, skin))) = (&asset, a.skeleton) {
            match &k.retarget {
                Some((h, Ok(rt))) if *h == handle => {
                    let mut local = Vec::new();
                    rt.apply(asset, &k.local, &k.local_rot, &mut local);
                    // A body's collarbones are where physics has them.
                    if body.is_none() {
                        asset.follow(&mut local);
                    }
                    asset.apply_node_constraints(&mut local);
                    if let Some(sys) = sys {
                        sys.drive_pose(
                            og_ecs::Entity::from_bits(a.entity),
                            handle,
                            &local,
                            &mut k.driven,
                        );
                    }
                    let model = asset.model_space(&local);
                    let mut palette = Vec::new();
                    asset.palette(skin, &local, &mut palette);
                    if !palette.is_empty() {
                        let fit = match body {
                            Some(_) => Mat4::from_scale(Vec3::splat(1.0 / rt.scale())),
                            None => Mat4::IDENTITY,
                        };
                        for m in &mut palette {
                            *m = fit * *m;
                        }
                        let node: Vec<Mat4> = model
                            .iter()
                            .map(|t| {
                                fit * Mat4::from_scale_rotation_translation(
                                    t.scale,
                                    t.rotation,
                                    t.translation,
                                )
                            })
                            .collect();
                        palettes.insert(a.entity, palette.clone());
                        nodes.insert(a.entity, node.clone());
                        k.palette = Some((palette, node));
                        generated.insert(a.entity);
                        drawn_on_skin = true;
                        k.bones = rt.matched() as u32;
                        k.failure = None;
                    }
                }
                Some((_, Err(why))) => k.failure = Some(why.clone()),
                _ => {}
            }
        }
        // The lines (and og.motion.skeleton) at the size drawn.
        k.drawn = k
            .local
            .iter()
            .map(|p| a.position + a.rotation * (Vec3::from_array(*p) * size))
            .collect();
        k.drawn_rot = k
            .local_rot
            .iter()
            .map(|m| (a.rotation * ogm::retarget::quat(m)).normalize())
            .collect();
        ease_box(k, dt);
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
        key: None,
        inertia: ogm::Inertia::default(),
        settle: SETTLE,
        footing: ogm::Footing::default(),
        layers: Vec::new(),
        tier: 0,
        owed_draw: 0.0,
        drawn_once: false,
        palette: None,
        driven: Vec::new(),
        previous_driven: Vec::new(),
        frame_box: None,
    })
}

/// What the agent's model is asked over `dt`: how many steps (one each
/// 1/30 s), toward what and in what style. `None` without a model.
fn ask(k: &mut Kin, a: &FamilySeen, agent: &super::Agent, family: &Family, dt: f32) -> Option<Ask> {
    let heading = facing::heading(a.rotation);
    let velocity = match k.was {
        Some((p, h)) if dt > 0.0 => (
            Vec3::new(a.position.x - p.x, 0.0, a.position.z - p.z) / dt,
            og_core::math::wrap_angle(heading - h) / dt,
        ),
        _ => (Vec3::ZERO, 0.0),
    };
    k.was = Some((a.position, heading));
    let File::Model(m) = &*k.file else {
        return None;
    };
    k.state.as_ref()?;
    k.owed += dt.max(0.0);
    let mut steps = (k.owed * RATE + 1e-4).floor() as u32;
    k.owed -= steps as f32 / RATE;
    if steps > MAX_STEPS {
        steps = MAX_STEPS;
        k.owed = 0.0;
    }
    let explicit = family.trajectory.len() == TRAJECTORY;
    let future = ahead(a, Some(agent), velocity);
    let moving = future[2].0.distance(a.position) > HOLD_SPEED * 0.6;
    let styles = if family.styles.len() == m.styles() {
        family.styles.clone()
    } else {
        goal_style(&m.rig.styles, Some(agent), moving)
    };
    let trajectory: [f32; TRAJECTORY] = if explicit {
        family.trajectory[..].try_into().expect("checked length")
    } else {
        let undo = facing::from_heading(-heading);
        let mut t = [0.0; TRAJECTORY];
        for (i, (p, h)) in future.iter().enumerate() {
            let d = undo * Vec3::new(p.x - a.position.x, 0.0, p.z - a.position.z);
            let (s, c) = og_core::math::sin_cos(og_core::math::wrap_angle(h - heading));
            t[4 * i..4 * i + 4].copy_from_slice(&[d.x, d.z, s, c]);
        }
        t
    };
    Some(Ask {
        entity: a.entity,
        steps,
        explicit,
        trajectory,
        styles,
        at: (a.position, heading),
    })
}

/// The pose from the model's last step (or the rig's rest), under the
/// current play goal's clip, in the character's frame.
fn pose_agent(eng: &Engine, k: &mut Kin, a: &FamilySeen, agent: &super::Agent, family: &Family) {
    let heading = facing::heading(a.rotation);
    let explicit = family.trajectory.len() == TRAJECTORY;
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
        && let Ok(clip) = clip_on(eng, id, skeleton_id(family))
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
}

/// An embodied agent's pose: its body's, about its Transform. The body
/// can drift from the Transform; the pose is drawn where the body is.
fn pose_body(k: &mut Kin, a: &FamilySeen, b: &super::embodied::Body) {
    let (world, rot) = b.pose();
    let heading = facing::heading(a.rotation);
    k.root = (Vec3::new(world[0].x, 0.0, world[0].z), b.heading());
    k.model = world.clone();
    k.contacts.clear();
    k.clip.clear();
    let lowered: Vec<Vec3> = world.iter().map(|p| *p - Vec3::Y * a.position.y).collect();
    set_local(
        k,
        &lowered,
        &rot,
        Vec3::new(a.position.x, 0.0, a.position.z),
        heading,
    );
}

/// A clip's frame at `t` s (clamped, frames blended) as a pose in the
/// character's frame: its root's turn off its heading kept, its travel not.
fn clip_frame(c: &ogm::Clip, t: f32, root: Vec3) -> ogm::Pose {
    let f = (t * c.fps).clamp(0.0, (c.frames - 1) as f32);
    let (a, w) = (f.floor() as usize, f.fract());
    let b = (a + 1).min(c.frames - 1);
    let mut local: Vec<Quat> = c
        .frame(a)
        .iter()
        .zip(c.frame(b))
        .map(|(x, y)| {
            og_core::math::quat_slerp(
                Quat::from_array(*x).normalize(),
                Quat::from_array(*y).normalize(),
                w,
            )
        })
        .collect();
    let rest0 = ogm::retarget::quat(&c.skeleton.rest[0]);
    local[0] = (facing::from_heading(-heading_of(local[0], rest0)) * local[0]).normalize();
    ogm::Pose { root, local }
}

/// The pose drawn this tick from the source [`pose_agent`] left in
/// `k.local`: the layers over it, a change of source inertialised, the
/// feet fitted to the ground (at `size` world metres to the family's).
#[allow(clippy::too_many_arguments)]
fn compose(
    eng: &Engine,
    k: &mut Kin,
    a: &FamilySeen,
    agent: &super::Agent,
    family: &Family,
    physics: Option<&og_physics::PhysicsQuery>,
    size: f32,
    dt: f32,
) {
    let skeleton = k.file.skeleton().clone();
    let rot: Vec<Quat> = k.local_rot.iter().map(ogm::retarget::quat).collect();
    let mut pose = ogm::Pose::from_model(&skeleton, Vec3::from_array(k.local[0]), &rot);
    // The layers, in order.
    k.layers.clear();
    let mut key = format!("{}|{}", k.serial, k.clip);
    for l in &family.layers {
        let w = l.weight_now();
        let Ok(clip) = clip_on(eng, &l.clip, skeleton_id(family)) else {
            continue;
        };
        let File::Clip(c) = &*clip else { continue };
        if c.skeleton != skeleton || w <= 0.0 {
            continue;
        }
        let Ok(mask) = ogm::Mask::new(&skeleton, &l.mask) else {
            continue;
        };
        let over = clip_frame(c, l.clip_time(), pose.root);
        let reference = l.additive.then(|| clip_frame(c, 0.0, pose.root));
        ogm::compose::layer(&mut pose, &over, &mask, w, reference.as_ref());
        k.layers.push(l.name.clone());
        key.push('|');
        key.push_str(&l.name);
        key.push('=');
        key.push_str(&l.clip);
    }
    // A change of source: the clip drawn, a layer started or dropped.
    let cut = k.key.as_ref().is_some_and(|old| *old != key);
    if cut {
        k.settle = agent
            .current
            .filter(|c| c.goal.kind == Kind::Play && c.goal.prepare > 0.0)
            .map_or(SETTLE, |c| (c.goal.prepare / 3.0).max(0.03));
    }
    k.key = Some(key);
    k.inertia.apply(&mut pose, dt, k.settle, cut);
    // The ground under each foot, while on it.
    let airborne = agent
        .current
        .and_then(|c| c.jump)
        .is_some_and(|j| j.stage == super::JumpStage::Air);
    if let (Some(q), false) = (physics, airborne) {
        let entity = og_ecs::Entity::from_bits(a.entity);
        let base = a.position.y;
        let undo = a.rotation.inverse();
        let ground = |p: Vec3| -> Option<(f32, Vec3)> {
            let at = a.position + a.rotation * (p * size);
            let hit = q
                .raycast(&og_physics::RaycastDesc {
                    origin: Vec3::new(at.x, base + 1.0 * size.max(0.5), at.z),
                    direction: Vec3::NEG_Y,
                    max_distance: 2.5 * size.max(0.5),
                    solid: true,
                    filter: og_physics::QueryFilter {
                        mask: 0,
                        include_sensors: false,
                        exclude: Some(entity),
                        kind_flags: 0,
                    },
                })
                .ok()
                .flatten()?;
            Some((
                (hit.point.y - base) / size.max(1e-4),
                (undo * hit.normal).normalize_or(Vec3::Y),
            ))
        };
        let legs = &k.file.rig().legs;
        k.footing.fit(
            (&skeleton, legs),
            &mut pose,
            &k.contacts,
            &ground,
            dt,
            k.tier == 0,
        );
    } else {
        k.footing.ground.clear();
    }
    let (pos, rot) = pose.model(&skeleton);
    k.local = pos.iter().map(|p| p.to_array()).collect();
    k.local_rot = rot.iter().map(|q| mat(*q)).collect();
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

/// What frames a family agent as drawn (og.FramingCamera): its root
/// joint's place, its heading, and its drawn joints' box about the root
/// (centre offset and half extents, x across, y up, z ahead, eased over
/// [`BOX_EASE`]), padded by [`SUBJECT_PAD`] of each extent for what the
/// joints do not reach (ears, a tail's tip, hooves).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Subject {
    pub root: Vec3,
    pub heading: f32,
    pub offset: Vec3,
    pub half: Vec3,
}

/// The box's padding, a share of each extent on each side.
const SUBJECT_PAD: f32 = 0.15;
/// How long the framed box takes to follow the pose, s.
const BOX_EASE: f32 = 0.5;

/// The drawn pose's box eased toward this draw's.
fn ease_box(k: &mut Kin, dt: f32) {
    let Some(&root) = k.drawn.first() else { return };
    let undo = facing::from_heading(-k.root.1);
    let (lo, hi) = k.drawn.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| {
            let q = undo * (*p - root);
            (lo.min(q), hi.max(q))
        },
    );
    let now = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let w = 1.0 - og_core::math::exp(-dt.max(0.0) / BOX_EASE);
    k.frame_box = Some(match k.frame_box {
        Some((o, h)) => (o.lerp(now.0, w), h.lerp(now.1, w)),
        None => now,
    });
}

/// The drawn subject of `entity`, once it has been drawn.
pub(crate) fn subject(p: &Presenter, entity: u64) -> Option<Subject> {
    let k = p.families.get(&entity)?;
    let (offset, half) = k.frame_box?;
    Some(Subject {
        root: *k.drawn.first()?,
        heading: k.root.1,
        offset,
        half: half * (1.0 + 2.0 * SUBJECT_PAD),
    })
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
        quaternions: k.drawn_rot.clone(),
        model_positions: k.model.clone(),
        root: k.root.0,
        heading: k.root.1,
        contacts: k.contacts.clone(),
        steps: k.steps,
        clip: k.clip.clone(),
        bones: k.bones,
        tier: k.tier,
        layers: k.layers.clone(),
        ground: k.footing.ground.iter().map(|g| g.0).collect(),
        inertia: k.inertia.remaining(),
    })
}
