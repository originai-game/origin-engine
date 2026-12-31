//! Animation state block encoding and restoration.

use super::*;
use og_core::block_form::{BlockForm, Field, Record, Records};

// ---- the state block -------------------------------------------------------

pub(super) struct AnimState(pub(super) Arc<Mutex<Shared>>);

fn write_phase(w: &mut ByteWriter<'_>, p: Phase) {
    w.u32(p.cycles);
    w.f32(p.frac);
}

fn read_phase(r: &mut ByteReader<'_>) -> Result<Phase> {
    Ok(Phase {
        cycles: r.u32()?,
        frac: r.f32()?,
    })
}

/// Sections after the entities, each a tag and its contents, written only
/// when they hold something (so a world without them saves, and hashes, as
/// before they existed).
const SECTION_LOCKS: u32 = 1;
/// Set in a lock's mode where a controller's foot was down ([`LockState`]).
const DOWN: u8 = 0x80;
/// Graph layers whose fade a transition's `interrupt` guards.
const SECTION_GUARDS: u32 = 2;
/// Spring bones' tails.
const SECTION_SPRINGS: u32 = 3;
/// Skeleton entities with a hidden node: the hidden nodes of each.
const SECTION_HIDDEN: u32 = 4;
/// Blendshape weights past the eighth (R9): per entity with one non-zero,
/// its weights 8 up to the last non-zero one.
const SECTION_WEIGHTS: u32 = 5;
/// Skeleton entities holding a pose between og.Skeleton.updateEvery
/// evaluations: the ticks held and their scaled seconds.
const SECTION_HELD: u32 = 6;
/// Active C1 cubic-Hermite inertialization offsets per entity.
const SECTION_INERTIALIZE: u32 = 7;
/// Last pre-IK foot samples used to distinguish support from a low swing.
const SECTION_CONTACTS: u32 = 8;
const SECTION_SUPPORTS: u32 = 9;
/// og.GaitLeg feet's last steps.
const SECTION_STEPS: u32 = 10;
const SECTION_DRIVERS: u32 = 11;
/// Walkers' shoes between grounds: their tilt and the hips' drop.
const SECTION_GROUNDS: u32 = 12;

fn guard_code(g: Interrupt) -> u8 {
    match g {
        Interrupt::Any => 0,
        Interrupt::None => 1,
        Interrupt::Source => 2,
        Interrupt::Next => 3,
    }
}

fn encode(
    states: &IdMap<u64, EntityState>,
    locks: &IdMap<u64, LockState>,
    springs: &IdMap<u64, SpringState>,
    steps: &IdMap<u64, StepState>,
    out: &mut Vec<u8>,
) {
    let mut w = ByteWriter::new(out);
    w.u32(states.len() as u32);
    for (&e, s) in states {
        w.u64(e);
        w.u64(s.skeleton);
        w.u32(s.skin);
        w.u32(s.mesh);
        w.u32(s.pose.len() as u32);
        for t in &s.pose {
            for v in t.translation.to_array() {
                w.f32(v);
            }
            for v in t.rotation.to_array() {
                w.f32(v);
            }
            for v in t.scale.to_array() {
                w.f32(v);
            }
        }
        for v in &s.weights[..NAMED_BLENDSHAPES] {
            w.f32(*v);
        }
        let p = &s.player;
        w.u64(p.clip);
        w.f32(p.time);
        w.f32(p.written);
        w.f32(p.speed);
        w.u8(p.looping as u8);
        w.u64(p.prev_clip);
        w.f32(p.prev_time);
        w.f32(p.prev_speed);
        w.u8(p.prev_looping as u8);
        w.f32(p.fade);
        w.f32(p.fade_duration);
        w.u64(s.graph.asset);
        w.u32(s.graph.layers.len() as u32);
        for l in &s.graph.layers {
            w.u32(l.state);
            write_phase(&mut w, l.phase);
            w.f32(l.time);
            w.u32(l.prev);
            write_phase(&mut w, l.prev_phase);
            w.f32(l.fade);
            w.f32(l.fade_duration);
        }
    }
    if !locks.is_empty() {
        w.u32(SECTION_LOCKS);
        w.u32(locks.len() as u32);
        for (&e, l) in locks {
            w.u64(e);
            w.u64(l.skeleton);
            let (mode, at, t) = match l.lock {
                Lock::Free => (0, Vec3::ZERO, l.gait_speed),
                Lock::Held(at, point) if l.facing.is_some() => {
                    (4 + point as u8, at, l.facing.unwrap())
                }
                Lock::Turning(at, point, phase, _) => (6 + point as u8, at, phase),
                Lock::Stepping(at, point, phase, _) => (11 + point as u8, at, phase),
                Lock::TurnRelease(delta, t) => (8, delta, t),
                Lock::Held(at, point) if l.roll_offset.is_some() => {
                    (9 + point as u8, at, l.gait_speed)
                }
                Lock::Held(at, point) => (if point == 0 { 1 } else { 3 }, at, l.gait_speed),
                Lock::Releasing(from, t) => (2, from, t),
            };
            w.u8(mode | if l.down { DOWN } else { 0 });
            w.vec3(at);
            w.f32(t);
            if let Lock::Turning(_, _, _, delta) | Lock::Stepping(_, _, _, delta) = l.lock {
                w.vec3(delta);
            }
            if let Some(offset) = l.roll_offset {
                w.vec3(offset);
            }
        }
    }
    let guards: Vec<(u64, u32, u8)> = states
        .iter()
        .flat_map(|(&e, s)| {
            s.graph
                .layers
                .iter()
                .enumerate()
                .filter(|(_, l)| l.guard != Interrupt::Any)
                .map(move |(i, l)| (e, i as u32, guard_code(l.guard)))
        })
        .collect();
    if !guards.is_empty() {
        w.u32(SECTION_GUARDS);
        w.u32(guards.len() as u32);
        for (e, layer, g) in guards {
            w.u64(e);
            w.u32(layer);
            w.u8(g);
        }
    }
    if !springs.is_empty() {
        w.u32(SECTION_SPRINGS);
        w.u32(springs.len() as u32);
        for (&e, s) in springs {
            w.u64(e);
            w.u64(s.skeleton);
            w.u32(s.space);
            w.vec3(s.root);
            w.u32(s.tails.len() as u32);
            for &(x, v) in &s.tails {
                w.vec3(x);
                w.vec3(v);
            }
        }
    }
    let hidden: Vec<(u64, Vec<u32>)> = states
        .iter()
        .filter_map(|(&e, s)| {
            let h: Vec<u32> = (0..s.visible.len() as u32)
                .filter(|&i| !s.visible[i as usize])
                .collect();
            (!h.is_empty()).then_some((e, h))
        })
        .collect();
    if !hidden.is_empty() {
        w.u32(SECTION_HIDDEN);
        w.u32(hidden.len() as u32);
        for (e, nodes) in hidden {
            w.u64(e);
            w.u32(nodes.len() as u32);
            for n in nodes {
                w.u32(n);
            }
        }
    }
    let extra: Vec<(u64, &[f32])> = states
        .iter()
        .filter_map(|(&e, s)| {
            let rest = &s.weights[NAMED_BLENDSHAPES..];
            let len = rest.iter().rposition(|&x| x != 0.0)? + 1;
            Some((e, &rest[..len]))
        })
        .collect();
    if !extra.is_empty() {
        w.u32(SECTION_WEIGHTS);
        w.u32(extra.len() as u32);
        for (e, rest) in extra {
            w.u64(e);
            w.u32(rest.len() as u32);
            for v in rest {
                w.f32(*v);
            }
        }
    }
    let held = states
        .iter()
        .filter(|(_, s)| s.held != 0 || s.skipped != 0.0);
    if held.clone().next().is_some() {
        w.u32(SECTION_HELD);
        w.u32(held.clone().count() as u32);
        for (&e, s) in held {
            w.u64(e);
            w.u32(s.held);
            w.f32(s.skipped);
        }
    }
    let inert: Vec<(u64, &InertializeState)> = states
        .iter()
        .filter_map(|(&e, s)| s.inertialize.as_ref().map(|i| (e, i)))
        .collect();
    if !inert.is_empty() {
        w.u32(SECTION_INERTIALIZE);
        w.u32(inert.len() as u32);
        for (e, st) in inert {
            w.u64(e);
            w.f32(st.duration);
            w.f32(st.elapsed);
            w.u32(st.offsets.len() as u32);
            for (dp, drot, ds) in &st.offsets {
                w.vec3(*dp);
                w.vec3(*drot);
                w.vec3(*ds);
            }
        }
    }
    let samples = locks.iter().filter_map(|(&e, l)| l.sample.map(|s| (e, s)));
    let count = samples.clone().count();
    if count > 0 {
        w.u32(SECTION_CONTACTS);
        w.u32(count as u32);
        for (e, (foot, [heel, ball])) in samples {
            w.u64(e);
            w.u32(foot);
            w.vec3(heel);
            w.vec3(ball);
        }
    }
    let supports = locks.iter().filter_map(|(&e, l)| l.body.map(|b| (e, b)));
    let count = supports.clone().count();
    if count > 0 {
        w.u32(SECTION_SUPPORTS);
        w.u32(count as u32);
        for (e, body) in supports {
            w.u64(e);
            w.u64(body.to_bits());
        }
    }
    if !steps.is_empty() {
        w.u32(SECTION_STEPS);
        w.u32(steps.len() as u32);
        for (&e, s) in steps {
            w.u64(e);
            for v in [s.wish, s.land, s.normal, s.along, s.foot, s.comes] {
                w.vec3(v);
            }
            w.f32(s.lack);
            w.f32(s.gap);
            for v in s.ground {
                w.f32(v);
            }
        }
    }
    let drivers = states
        .iter()
        .flat_map(|(&e, s)| s.drivers.iter().map(move |d| (e, d)));
    let count = drivers.clone().count();
    if count > 0 {
        w.u32(SECTION_DRIVERS);
        w.u32(count as u32);
        for (e, d) in drivers {
            w.u64(e);
            w.u32(d.mesh);
            w.u32(d.target);
            w.u32(d.node);
            w.vec3(d.axis);
            w.vec3(d.direction);
            w.f32(d.start);
            w.f32(d.full);
        }
    }
    let grounds = (locks.iter()).filter(|(_, l)| l.normal != Vec3::ZERO || l.sink > 0.);
    let count = grounds.clone().count();
    if count > 0 {
        w.u32(SECTION_GROUNDS);
        w.u32(count as u32);
        for (&e, l) in grounds {
            w.u64(e);
            w.vec3(l.normal);
            w.f32(l.sink);
        }
    }
}

fn decode(bytes: &[u8]) -> Result<Saved> {
    let mut r = ByteReader::new(bytes, "og.anim state block");
    let mut saved = Saved::default();
    if bytes.is_empty() {
        return Ok(saved);
    }
    let n = r.count(8)?;
    let mut last = None;
    for _ in 0..n {
        let e = r.u64()?;
        if last.is_some_and(|l| l >= e) {
            return Err(Error::new(
                ErrorKind::Parse,
                "og.anim state entities are not in order",
            ));
        }
        last = Some(e);
        let skeleton = r.u64()?;
        let skin = r.u32()?;
        let mesh = r.u32()?;
        let nodes = r.count(40)?;
        let mut pose = Vec::with_capacity(nodes);
        for _ in 0..nodes {
            let mut f = [0f32; 10];
            for v in f.iter_mut() {
                *v = r.f32()?;
            }
            pose.push(Trs::new(
                Vec3::new(f[0], f[1], f[2]),
                Quat::from_xyzw(f[3], f[4], f[5], f[6]),
                Vec3::new(f[7], f[8], f[9]),
            ));
        }
        let mut weights = [0f32; BLENDSHAPES];
        for v in weights[..NAMED_BLENDSHAPES].iter_mut() {
            *v = r.f32()?;
        }
        let player = PlayerState {
            clip: r.u64()?,
            time: r.f32()?,
            written: r.f32()?,
            speed: r.f32()?,
            looping: r.u8()? != 0,
            prev_clip: r.u64()?,
            prev_time: r.f32()?,
            prev_speed: r.f32()?,
            prev_looping: r.u8()? != 0,
            fade: r.f32()?,
            fade_duration: r.f32()?,
            sought: false,
            cut: false,
        };
        let asset = r.u64()?;
        let layers_n = r.count(32)?;
        let mut layers = Vec::with_capacity(layers_n);
        for _ in 0..layers_n {
            layers.push(LayerState {
                state: r.u32()?,
                phase: read_phase(&mut r)?,
                time: r.f32()?,
                prev: r.u32()?,
                prev_phase: read_phase(&mut r)?,
                fade: r.f32()?,
                fade_duration: r.f32()?,
                guard: Interrupt::Any,
                inertialize: false,
                match_feet: false,
            });
        }
        let visible = vec![true; pose.len()];
        saved.states.insert(
            e,
            EntityState {
                skeleton,
                skin,
                mesh,
                pose,
                weights,
                drivers: Vec::new(),
                visible,
                player,
                graph: GraphState {
                    asset,
                    layers,
                    cut: false,
                },
                held: 0,
                skipped: 0.0,
                inertialize: None,
            },
        );
    }
    let mut last_tag = 0;
    while !r.is_done() {
        let tag = r.u32()?;
        if tag <= last_tag {
            return Err(Error::new(
                ErrorKind::Parse,
                format!("og.anim state section {tag} after {last_tag}"),
            ));
        }
        last_tag = tag;
        match tag {
            SECTION_LOCKS => {
                let n = r.count(33)?;
                for _ in 0..n {
                    let e = r.u64()?;
                    let skeleton = r.u64()?;
                    let mode = r.u8()?;
                    let (mode, down) = (mode & !DOWN, mode & DOWN != 0);
                    let at = r.vec3()?;
                    let t = r.f32()?;
                    let lock = match mode {
                        0 => Lock::Free,
                        1 => Lock::Held(at, 0),
                        3 => Lock::Held(at, 1),
                        4 | 5 => Lock::Held(at, usize::from(mode - 4)),
                        6 | 7 => Lock::Turning(at, usize::from(mode - 6), t, r.vec3()?),
                        8 => Lock::TurnRelease(at, t),
                        9 | 10 => Lock::Held(at, usize::from(mode - 9)),
                        11 | 12 => Lock::Stepping(at, usize::from(mode - 11), t, r.vec3()?),
                        2 => Lock::Releasing(at, t),
                        m => {
                            return Err(Error::new(
                                ErrorKind::Parse,
                                format!("og.anim foot lock mode {m}"),
                            ));
                        }
                    };
                    saved.locks.insert(
                        e,
                        LockState {
                            skeleton,
                            lock,
                            facing: matches!(mode, 4 | 5).then_some(t),
                            gait_speed: if matches!(mode, 0 | 1 | 3 | 9 | 10) {
                                t
                            } else {
                                0.
                            },
                            roll_offset: matches!(mode, 9 | 10).then(|| r.vec3()).transpose()?,
                            body: None,
                            sample: None,
                            down,
                            normal: Vec3::ZERO,
                            sink: 0.,
                        },
                    );
                }
            }
            SECTION_GUARDS => {
                let n = r.count(13)?;
                for _ in 0..n {
                    let (e, layer, g) = (r.u64()?, r.u32()?, r.u8()?);
                    let guard = match g {
                        1 => Interrupt::None,
                        2 => Interrupt::Source,
                        3 => Interrupt::Next,
                        g => {
                            return Err(Error::new(
                                ErrorKind::Parse,
                                format!("og.anim interrupt guard {g}"),
                            ));
                        }
                    };
                    let l = saved
                        .states
                        .get_mut(&e)
                        .and_then(|s| s.graph.layers.get_mut(layer as usize))
                        .ok_or_else(|| {
                            Error::new(
                                ErrorKind::Parse,
                                format!(
                                    "og.anim guard for entity {e} layer {layer}, which it lacks"
                                ),
                            )
                        })?;
                    l.guard = guard;
                }
            }
            SECTION_SPRINGS => {
                let n = r.count(24)?;
                for _ in 0..n {
                    let (e, skeleton, space) = (r.u64()?, r.u64()?, r.u32()?);
                    let root = r.vec3()?;
                    let joints = r.count(24)?;
                    let mut tails = Vec::with_capacity(joints);
                    for _ in 0..joints {
                        tails.push((r.vec3()?, r.vec3()?));
                    }
                    saved.springs.insert(
                        e,
                        SpringState {
                            skeleton,
                            space,
                            root,
                            tails,
                        },
                    );
                }
            }
            SECTION_HIDDEN => {
                let n = r.count(12)?;
                for _ in 0..n {
                    let e = r.u64()?;
                    let count = r.count(4)?;
                    let s = saved.states.get_mut(&e).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Parse,
                            format!("og.anim hidden nodes for entity {e}, which it lacks"),
                        )
                    })?;
                    for _ in 0..count {
                        let node = r.u32()?;
                        let v = s.visible.get_mut(node as usize).ok_or_else(|| {
                            Error::new(
                                ErrorKind::Parse,
                                format!("og.anim entity {e} hides node {node}, past its pose"),
                            )
                        })?;
                        *v = false;
                    }
                }
            }
            SECTION_WEIGHTS => {
                let n = r.count(12)?;
                for _ in 0..n {
                    let e = r.u64()?;
                    let count = r.count(4)?;
                    if count > BLENDSHAPES - NAMED_BLENDSHAPES {
                        return Err(Error::new(
                            ErrorKind::Parse,
                            format!("og.anim entity {e} has {count} weights past the eighth"),
                        ));
                    }
                    let s = saved.states.get_mut(&e).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Parse,
                            format!("og.anim blendshape weights for entity {e}, which it lacks"),
                        )
                    })?;
                    for k in 0..count {
                        s.weights[NAMED_BLENDSHAPES + k] = r.f32()?;
                    }
                }
            }
            SECTION_HELD => {
                let n = r.count(16)?;
                for _ in 0..n {
                    let e = r.u64()?;
                    let s = saved.states.get_mut(&e).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Parse,
                            format!("og.anim held pose for entity {e}, which it lacks"),
                        )
                    })?;
                    s.held = r.u32()?;
                    s.skipped = r.f32()?;
                }
            }
            SECTION_INERTIALIZE => {
                let n = r.count(20)?;
                for _ in 0..n {
                    let e = r.u64()?;
                    let duration = r.f32()?;
                    let elapsed = r.f32()?;
                    let count = r.count(36)?;
                    let mut offsets = Vec::with_capacity(count);
                    for _ in 0..count {
                        offsets.push((r.vec3()?, r.vec3()?, r.vec3()?));
                    }
                    let s = saved.states.get_mut(&e).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Parse,
                            format!("og.anim inertialize for entity {e}, which it lacks"),
                        )
                    })?;
                    s.inertialize = Some(InertializeState {
                        duration,
                        elapsed,
                        offsets,
                    });
                }
            }
            SECTION_CONTACTS => {
                for _ in 0..r.count(36)? {
                    let e = r.u64()?;
                    let l = saved.locks.get_mut(&e).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Parse,
                            format!("og.anim contact for missing lock {e}"),
                        )
                    })?;
                    l.sample = Some((r.u32()?, [r.vec3()?, r.vec3()?]));
                }
            }
            SECTION_SUPPORTS => {
                for _ in 0..r.count(16)? {
                    let e = r.u64()?;
                    let l = saved.locks.get_mut(&e).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Parse,
                            format!("og.anim support for missing lock {e}"),
                        )
                    })?;
                    l.body = Some(Entity::from_bits(r.u64()?));
                }
            }
            SECTION_STEPS => {
                for _ in 0..r.count(88 + 4 * (gait::PROBES + 1))? {
                    let e = r.u64()?;
                    let mut step = StepState {
                        wish: r.vec3()?,
                        land: r.vec3()?,
                        normal: r.vec3()?,
                        along: r.vec3()?,
                        foot: r.vec3()?,
                        comes: r.vec3()?,
                        lack: r.f32()?,
                        gap: r.f32()?,
                        ground: [0.0; gait::PROBES + 1],
                    };
                    for v in &mut step.ground {
                        *v = r.f32()?;
                    }
                    saved.steps.insert(e, step);
                }
            }
            SECTION_DRIVERS => {
                for _ in 0..r.count(52)? {
                    let e = r.u64()?;
                    let s = saved.states.get_mut(&e).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Parse,
                            format!("og.anim missing driver skeleton {e}"),
                        )
                    })?;
                    let d = MorphDriver {
                        mesh: r.u32()?,
                        target: r.u32()?,
                        node: r.u32()?,
                        axis: r.vec3()?,
                        direction: r.vec3()?,
                        start: r.f32()?,
                        full: r.f32()?,
                    };
                    d.check(s.pose.len())?;
                    s.drivers.push(d);
                }
            }
            SECTION_GROUNDS => {
                for _ in 0..r.count(24)? {
                    let e = r.u64()?;
                    let l = saved.locks.get_mut(&e).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Parse,
                            format!("og.anim ground for missing lock {e}"),
                        )
                    })?;
                    (l.normal, l.sink) = (r.vec3()?, r.f32()?);
                }
            }
            t => {
                return Err(Error::new(
                    ErrorKind::Parse,
                    format!("og.anim state section {t}; this engine reads up to {SECTION_GROUNDS}"),
                ));
            }
        }
    }
    r.finish()?;
    Ok(saved)
}

impl StateBlock for AnimState {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |out: &mut Vec<u8>| {
            let sh = lock(&self.0);
            encode(&sh.states, &sh.locks, &sh.springs, &sh.steps, out);
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        Ok(Box::new(decode(bytes)?))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let mut sh = lock(&self.0);
        let saved = decoded
            .map(|d| *d.downcast::<Saved>().expect("decoded by AnimState::decode"))
            .unwrap_or_default();
        sh.states = saved.states;
        sh.locks = saved.locks;
        sh.springs = saved.springs;
        sh.steps = saved.steps;
        sh.recompute_outputs();
        sh.serial += 1;
    }

    /// Foot locks and world-space spring tails move with the world's zero,
    /// including skeletons beneath a Parent whose local Transform stays put.
    fn shift(&mut self, s: &og_ecs::Shift) {
        let mut sh = lock(&self.0);
        sh.shift(s);
    }

    fn extract_entities(
        &self,
        entities: &[og_ecs::Entity],
    ) -> Result<Vec<(og_ecs::Entity, Vec<u8>)>> {
        let sh = lock(&self.0);
        let mut out = Vec::new();
        for &e in entities {
            let k = e.to_bits();
            let mut states = IdMap::new();
            let mut locks = IdMap::new();
            let mut springs = IdMap::new();
            let mut steps = IdMap::new();
            if let Some(s) = sh.states.get(&k) {
                states.insert(k, s.clone());
            }
            for key in [k, k | FEET[0], k | FEET[1]] {
                if let Some(l) = sh.locks.get(&key) {
                    locks.insert(key, *l);
                }
            }
            if let Some(sp) = sh.springs.get(&k) {
                springs.insert(k, sp.clone());
            }
            if let Some(s) = sh.steps.get(&k) {
                steps.insert(k, *s);
            }
            if states.is_empty() && locks.is_empty() && springs.is_empty() && steps.is_empty() {
                continue;
            }
            let mut buf = Vec::new();
            encode(&states, &locks, &springs, &steps, &mut buf);
            out.push((e, buf));
        }
        Ok(out)
    }

    fn restore_entities(&mut self, rows: &[(og_ecs::Entity, Vec<u8>)]) -> Result<()> {
        let mut sh = lock(&self.0);
        let mut changed = false;
        for (e, bytes) in rows {
            let k = e.to_bits();
            let saved = decode(bytes)?;
            for (_, s) in saved.states {
                sh.states.insert(k, s);
                changed = true;
            }
            for (key, mut l) in saved.locks {
                if l.skeleton != 0 && sh.states.contains_key(&k) {
                    l.skeleton = k;
                }
                sh.locks.insert(k | (key & !lock_entity(key)), l);
                changed = true;
            }
            for (_, mut sp) in saved.springs {
                if sp.skeleton != 0 && sh.states.contains_key(&k) {
                    sp.skeleton = k;
                }
                sh.springs.insert(k, sp);
                changed = true;
            }
            for (_, step) in saved.steps {
                sh.steps.insert(k, step);
            }
        }
        if changed {
            sh.recompute_outputs();
            sh.serial += 1;
        }
        Ok(())
    }

    /// Per skeleton entity a `pose` record (the skeleton, skin and mesh
    /// handles, the final pose, weights and visible flags, and the ticks
    /// and seconds it has been held), a `player`
    /// record and a `layer` record per graph layer (by index, the graph's
    /// handle in the `pose` record); per og.FootLock entity a `lock`, per
    /// og.SpringBone entity a `spring`, each naming its skeleton entity; per
    /// og.GaitLeg entity that has lifted its foot a `step`.
    fn form(&self, bytes: &[u8]) -> Result<BlockForm> {
        let saved = decode(bytes)?;
        let mut entities = Vec::new();
        for (&e, s) in &saved.states {
            let pose: Vec<[f32; 10]> = s
                .pose
                .iter()
                .map(|t| {
                    let (p, q, k) = (t.translation, t.rotation, t.scale);
                    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, k.x, k.y, k.z]
                })
                .collect();
            entities.push(
                Record::new(e, "pose")
                    .field("skeleton", Field::Handle(s.skeleton))
                    .field("skin", Field::of(&s.skin))
                    .field("mesh", Field::of(&s.mesh))
                    .field("graph", Field::Handle(s.graph.asset))
                    .field("pose", Field::of(&pose))
                    .field("weights", Field::of(&&s.weights[..]))
                    .field("visible", Field::of(&s.visible))
                    .field("held", Field::of(&s.held))
                    .field("skipped", Field::of(&s.skipped)),
            );
            let p = &s.player;
            entities.push(
                Record::new(e, "player")
                    .field("clip", Field::of(&p.clip))
                    .field("time", Field::of(&p.time))
                    .field("written", Field::of(&p.written))
                    .field("speed", Field::of(&p.speed))
                    .field("looping", Field::of(&p.looping))
                    .field("prev_clip", Field::of(&p.prev_clip))
                    .field("prev_time", Field::of(&p.prev_time))
                    .field("prev_speed", Field::of(&p.prev_speed))
                    .field("prev_looping", Field::of(&p.prev_looping))
                    .field("fade", Field::of(&p.fade))
                    .field("fade_duration", Field::of(&p.fade_duration)),
            );
            for (i, l) in s.graph.layers.iter().enumerate() {
                entities.push(l.record(e, i));
            }
        }
        for (&e, l) in &saved.locks {
            let (mode, at, t) = match l.lock {
                Lock::Free => ("free", Vec3::ZERO, 0.0),
                Lock::Held(at, i) if l.roll_offset.is_some() => {
                    (if i == 0 { "heel" } else { "toe" }, at, 0.)
                }
                Lock::Held(at, 0) => ("held", at, 0.0),
                Lock::Held(at, _) => ("ball", at, 0.0),
                Lock::Turning(at, i, phase, _) => {
                    (if i == 0 { "turn heel" } else { "turn ball" }, at, phase)
                }
                Lock::TurnRelease(delta, t) => ("turn release", delta, t),
                Lock::Stepping(at, i, phase, _) => {
                    (if i == 0 { "step heel" } else { "step ball" }, at, phase)
                }
                Lock::Releasing(from, t) => ("releasing", from, t),
            };
            let kind = match e & !lock_entity(e) {
                0 => "lock",
                s if s == FEET[0] => "left foot",
                _ => "right foot",
            };
            let mut record = Record::new(lock_entity(e), kind)
                .field("skeleton", Field::Entity(l.skeleton))
                .field("mode", Field::of(&mode))
                .field("at", Field::of(&at.to_array()))
                .field("t", Field::of(&t));
            if let Lock::Turning(_, _, _, delta) | Lock::Stepping(_, _, _, delta) = l.lock {
                record = record.field("correction", Field::of(&delta.to_array()));
            }
            if let Some(offset) = l.roll_offset {
                record = record.field("roll_offset", Field::of(&offset.to_array()));
            }
            if l.down {
                record = record.field("down", Field::of(&true));
            }
            if l.gait_speed != 0. {
                record = record.field("gait_speed", Field::of(&l.gait_speed));
            }
            if let Some(yaw) = l.facing {
                record = record.field("facing", Field::of(&yaw));
            }
            if let Some(body) = l.body {
                record = record.field("support", Field::Entity(body.to_bits()));
            }
            if let Some((foot, points)) = l.sample {
                record = record
                    .field("foot", Field::of(&foot))
                    .field("contacts", Field::of(&points.map(|p| p.to_array())));
            }
            entities.push(record);
        }
        for (&e, s) in &saved.springs {
            let tails: Vec<[[f32; 3]; 2]> = s
                .tails
                .iter()
                .map(|(x, v)| [x.to_array(), v.to_array()])
                .collect();
            entities.push(
                Record::new(e, "spring")
                    .field("skeleton", Field::Entity(s.skeleton))
                    .field("space", Field::of(&s.space))
                    .field("root", Field::of(&s.root.to_array()))
                    .field("tails", Field::of(&tails)),
            );
        }
        for (&e, s) in &saved.steps {
            entities.push(
                Record::new(e, "step")
                    .field("wish", Field::of(&s.wish.to_array()))
                    .field("land", Field::of(&s.land.to_array()))
                    .field("normal", Field::of(&s.normal.to_array()))
                    .field("along", Field::of(&s.along.to_array()))
                    .field("lack", Field::of(&s.lack))
                    .field("gap", Field::of(&s.gap))
                    .field("ground", Field::of(&&s.ground[..]))
                    .field("foot", Field::of(&s.foot.to_array()))
                    .field("comes", Field::of(&s.comes.to_array())),
            );
        }
        Ok(BlockForm::Entities(Records {
            global: Vec::new(),
            entities,
        }))
    }
}
