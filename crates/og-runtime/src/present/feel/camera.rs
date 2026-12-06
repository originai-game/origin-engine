//! The og.camera system: shake, punch and kick, follow, zones and rails, and its state block.

use super::*;

pub(super) fn camera_op(world: u32, op: CameraOp) -> Result<(), String> {
    engine(world).and_then(|eng| {
        let feel = feel_of(&eng)?;
        lock(&feel.shared).camera_ops.push(op);
        Ok(())
    })
}

pub fn og_camera_shake(world: u32, trauma: f64) -> Result<(), String> {
    if !(trauma.is_finite() && (0.0..=1.0).contains(&trauma)) {
        return Err(format!("trauma {trauma} is outside 0..1"));
    }
    camera_op(world, CameraOp::Shake(trauma as f32))
}

pub fn og_camera_punch(world: u32, amount: f64) -> Result<(), String> {
    if !(amount.is_finite() && (-0.9..=4.0).contains(&amount)) {
        return Err(format!("punch {amount} is outside -0.9..4"));
    }
    camera_op(world, CameraOp::Punch(amount as f32))
}

pub fn og_camera_kick(world: u32, direction: &[u8], distance: f64) -> Result<(), String> {
    let d: Vec3 = crate::host::wire::decode(Some(direction), "direction")?;
    if !distance.is_finite() || !d.is_finite() {
        return Err("kick needs a finite direction and distance".into());
    }
    camera_op(
        world,
        CameraOp::Kick(d.normalize_or_zero() * distance as f32),
    )
}

/// Applies the queued ops, decays trauma, punch and kick, moves the
/// camera along a rail, then lets the brain blend it to the live virtual
/// camera (vcam).
pub(super) fn camera_system(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    shared: &Mutex<FeelShared>,
    r: &Records,
    physics: &og_physics::PhysicsSystem,
) -> og_core::Result<()> {
    let (cid, layout) = &r.camera;
    let ops = std::mem::take(&mut lock(shared).camera_ops);
    let dt = ctx.time().dt();
    let scaled_dt = ctx.scaled_dt();
    let bytes = ctx.resource_bytes(*cid)?;
    let mut cam = layout.decode(&bytes);
    // The camera as the tick found it: what follows writes only trauma,
    // punch, kick and the zone fields before reading the rest.
    let row: record::Camera = layout.read(&bytes).map_err(invalid)?;
    let mut trauma = row.trauma;
    let mut punch = row.punch;
    let mut kick = row.kick;
    for op in &ops {
        match *op {
            CameraOp::Shake(t) => trauma = (trauma + t).min(1.0),
            CameraOp::Punch(p) => punch = (punch + p).clamp(-0.9, 4.0),
            CameraOp::Kick(k) => kick += k,
        }
    }
    let decay = |v: f32, rate: f32| v * og_core::math::exp(-rate.max(0.0) * dt);
    // The decay starts the tick after the op, so a shake shows at full strength once.
    if ops.is_empty() {
        trauma = (trauma - row.trauma_decay.max(0.0) * dt).max(0.0);
        punch = decay(punch, row.punch_decay);
        kick *= og_core::math::exp(-row.kick_decay.max(0.0) * dt);
    }
    // Below a thousandth they are invisible: snap to rest.
    if punch.abs() < 1e-3 {
        punch = 0.0;
    }
    if kick.length_squared() < 1e-6 {
        kick = Vec3::ZERO;
    }
    cam["trauma"] = json!(trauma);
    cam["punch"] = json!(punch);
    cam["kick"] = json!({ "x": kick.x, "y": kick.y, "z": kick.z });
    camera_zone(ctx, r, &mut cam, &row, scaled_dt)?;
    // A rail: the camera eases to the rail point nearest the entity.
    let mut rail: Option<(record::CameraRail, Vec3)> = None;
    for a in ctx.query(0)? {
        if let Some(&e) = a.entities().first() {
            let v: record::CameraRail = r
                .rail
                .1
                .read(&ctx.get_bytes(e, r.rail.0)?)
                .map_err(invalid)?;
            let t: record::Transform = r
                .transform
                .1
                .read(&ctx.get_bytes(e, r.transform.0)?)
                .map_err(invalid)?;
            rail = Some((v, t.position));
            break;
        }
    }
    if let Some((rail, target)) = rail {
        let smooth = rail.smooth_time;
        if scaled_dt > 0.0 || smooth <= 0.0 {
            // A path handle (og.path) replaces the inline points.
            let path = rail.path;
            let goal = match crate::bind::timeline::path_of(engine_id, path).filter(|_| path != 0) {
                Some(p) => p.nearest(target).position,
                None => {
                    let n = (rail.points as usize).clamp(2, 8);
                    let all = [
                        rail.p0, rail.p1, rail.p2, rail.p3, rail.p4, rail.p5, rail.p6, rail.p7,
                    ];
                    rail_nearest(&all[..n], target)
                }
            };
            let pos = row.position;
            let k = if smooth > 0.0 {
                (scaled_dt / smooth).min(1.0)
            } else {
                1.0
            };
            let ortho = row.orthographic;
            let mut next = pos + (goal - pos) * k;
            if ortho {
                next.z = pos.z;
            }
            cam["position"] = json!({ "x": next.x, "y": next.y, "z": next.z });
            if !ortho {
                let q = og_core::facing::camera_look(next, target, og_core::facing::UP);
                cam["quaternion"] = json!({ "x": q.x, "y": q.y, "z": q.z, "w": q.w });
            }
        }
    }
    vcam::brain(ctx, engine_id, r, physics, &mut cam, scaled_dt)?;
    let lens: record::Camera = layout
        .read(&layout.encode(Some(&bytes), Some(&cam)).map_err(invalid)?)
        .map_err(invalid)?;
    let viewport = crate::bind::modules::viewport_of(engine_id);
    cam["lensStatus"] = json!(crate::present::lens::status(
        &lens,
        viewport.width.max(1.0) / viewport.height.max(1.0),
    ));
    let out = layout
        .encode(Some(&bytes), Some(&cam))
        .map_err(|e| Error::new(ErrorKind::Invalid, e))?;
    ctx.set_resource_bytes(*cid, &out)
}

/// The og.CameraZone the entity followed by og.Follow2D is in (the highest
/// priority, then the first in query order), into og.Camera's zone fields;
/// entering another one starts a scroll over its scrollTime.
pub(super) fn camera_zone(
    ctx: &mut SystemContext<'_>,
    r: &Records,
    cam: &mut Value,
    row: &record::Camera,
    dt: f32,
) -> og_core::Result<()> {
    let mut target: Option<Vec2> = None;
    for a in ctx.query(2)? {
        if let Some(&e) = a.entities().first() {
            let t: record::Transform = r
                .transform
                .1
                .read(&ctx.get_bytes(e, r.transform.0)?)
                .map_err(invalid)?;
            target = Some(t.position.truncate());
            break;
        }
    }
    let mut best: Option<(i64, Vec2, Vec2, f32)> = None;
    if let Some(p) = target {
        for a in ctx.query(1)? {
            for &e in a.entities() {
                let z: record::CameraZone = r
                    .zone
                    .1
                    .read(&ctx.get_bytes(e, r.zone.0)?)
                    .map_err(invalid)?;
                let (lo, hi) = (z.min, z.max);
                if p.x < lo.x || p.x > hi.x || p.y < lo.y || p.y > hi.y {
                    continue;
                }
                let pr = i64::from(z.priority);
                if best.is_none_or(|b| pr > b.0) {
                    best = Some((pr, lo, hi, z.scroll_time.max(0.0)));
                }
            }
        }
    }
    // `row` is the camera before this function's writes.
    let active = row.zone_active;
    let (lo0, hi0) = (row.zone_min, row.zone_max);
    let mut scroll = row.zone_scroll.clamp(0.0, 1.0);
    let mut time = row.zone_scroll_time.max(0.0);
    let mut from_active = row.zone_from_active;
    let xy = |v: Vec2| json!({ "x": v.x, "y": v.y });
    match best {
        Some((_, lo, hi, t)) if !active || lo != lo0 || hi != hi0 => {
            let scrolls = active && t > 0.0;
            from_active = scrolls;
            cam["zoneFromActive"] = json!(scrolls);
            cam["zoneFromMin"] = xy(if scrolls { lo0 } else { Vec2::ZERO });
            cam["zoneFromMax"] = xy(if scrolls { hi0 } else { Vec2::ZERO });
            cam["zoneActive"] = json!(true);
            cam["zoneMin"] = xy(lo);
            cam["zoneMax"] = xy(hi);
            scroll = if scrolls { 0.0 } else { 1.0 };
            time = t;
        }
        Some(_) => {
            if scroll < 1.0 {
                scroll = if time > 0.0 {
                    (scroll + dt / time).min(1.0)
                } else {
                    1.0
                };
            }
        }
        None => {
            cam["zoneActive"] = json!(false);
            from_active = false;
            cam["zoneFromActive"] = json!(false);
            scroll = 1.0;
        }
    }
    if scroll >= 1.0 && from_active {
        cam["zoneFromActive"] = json!(false);
    }
    cam["zoneScroll"] = json!(scroll);
    cam["zoneScrollTime"] = json!(time);
    Ok(())
}

/// A point of the Catmull-Rom spline through `p` (ends repeated) at segment
/// `i`, parameter `t`.
pub(super) fn catmull(p: &[Vec3], i: usize, t: f32) -> Vec3 {
    let at = |k: isize| p[k.clamp(0, p.len() as isize - 1) as usize];
    let i = i as isize;
    og_core::math::catmull_rom([at(i - 1), at(i), at(i + 1), at(i + 2)], t)
}

/// The rail point nearest `target`: 32 samples per segment, then a refinement.
pub(crate) fn rail_nearest(p: &[Vec3], target: Vec3) -> Vec3 {
    const S: usize = 32;
    let mut best = (f32::MAX, 0usize, 0.0f32);
    for i in 0..p.len() - 1 {
        for s in 0..=S {
            let t = s as f32 / S as f32;
            let d = catmull(p, i, t).distance_squared(target);
            if d < best.0 {
                best = (d, i, t);
            }
        }
    }
    let (_, i, mut t) = best;
    let mut step = 0.5 / S as f32;
    for _ in 0..8 {
        let (a, b) = ((t - step).max(0.0), (t + step).min(1.0));
        let (da, db, dt) = (
            catmull(p, i, a).distance_squared(target),
            catmull(p, i, b).distance_squared(target),
            catmull(p, i, t).distance_squared(target),
        );
        if da < dt && da <= db {
            t = a;
        } else if db < dt {
            t = b;
        }
        step *= 0.5;
    }
    catmull(p, i, t)
}

pub(super) struct CameraBlock(pub(super) Arc<Mutex<FeelShared>>);

impl StateBlock for CameraBlock {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |out: &mut Vec<u8>| {
            let sh = lock(&self.0);
            out.extend_from_slice(&(sh.camera_ops.len() as u32).to_le_bytes());
            for op in &sh.camera_ops {
                let (k, v) = match *op {
                    CameraOp::Shake(t) => (0u32, Vec3::new(t, 0.0, 0.0)),
                    CameraOp::Punch(p) => (1, Vec3::new(p, 0.0, 0.0)),
                    CameraOp::Kick(v) => (2, v),
                };
                out.extend_from_slice(&k.to_le_bytes());
                for x in v.to_array() {
                    out.extend_from_slice(&x.to_le_bytes());
                }
            }
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn Any + Send>> {
        let mut r = Reader::new(bytes, "og.camera state block");
        let n = r.u32()?;
        let mut ops = Vec::new();
        for _ in 0..n {
            let k = r.u32()?;
            let v = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
            ops.push(match k {
                0 => CameraOp::Shake(v.x),
                1 => CameraOp::Punch(v.x),
                _ => CameraOp::Kick(v),
            });
        }
        r.finish()?;
        Ok(Box::new(ops))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        lock(&self.0).camera_ops = decoded
            .map(|d| {
                *d.downcast::<Vec<CameraOp>>()
                    .expect("decoded by CameraBlock")
            })
            .unwrap_or_default();
    }

    /// Queued shakes, punches and kicks: no entity's.
    fn form(&self, bytes: &[u8]) -> og_core::Result<og_core::block_form::BlockForm> {
        self.decode(bytes)?;
        Ok(og_core::block_form::BlockForm::Global)
    }

    /// Shakes, punches and kicks are offsets: nothing in the world.
    fn shift(&mut self, _: &og_ecs::Shift) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::wire::{ToJson, WireValue, encode_value};
    use crate::{
        Dispatch, Fetch, Hooks, og_engine_advance, og_engine_create, og_engine_destroy,
        og_game_game, og_host_begin_bundle, og_time_set_scale, og_world_insert, og_world_resource,
        og_world_set, og_world_spawn, set_hooks,
    };
    use std::rc::Rc;

    struct NoHooks;
    impl Hooks for NoHooks {
        fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
            Ok(Value::Null)
        }
        fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
            Fetch::Failed(path.into())
        }
    }

    fn wire(v: Value) -> Vec<u8> {
        encode_value(&WireValue::from(v))
    }

    fn res_json(engine: u32, name: &str) -> Value {
        og_world_resource(engine, name.into()).unwrap().to_json()
    }

    #[test]
    fn paused_time_freezes_rail_zone_and_vcam_while_shake_decays() {
        set_hooks(Rc::new(NoHooks));
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
        let engine = og_engine_create(game, &wire(json!({}))).unwrap();

        // Spawn a Follow2D target inside zone A, with zone B adjacent (scrollTime = 1s).
        let target = og_world_spawn(
            engine,
            Some(&wire(
                json!({ "position": { "x": 5.0, "y": 5.0, "z": 0.0 } }),
            )),
        )
        .unwrap() as f64;
        og_world_insert(engine, target, "og.Follow2D".into(), Some(&wire(json!({})))).unwrap();
        let zone_a = og_world_spawn(engine, None).unwrap() as f64;
        og_world_insert(
            engine,
            zone_a,
            "og.CameraZone".into(),
            Some(&wire(json!({
                "min": { "x": 0.0, "y": 0.0 },
                "max": { "x": 10.0, "y": 10.0 },
                "scrollTime": 1.0
            }))),
        )
        .unwrap();
        let zone_b = og_world_spawn(engine, None).unwrap() as f64;
        og_world_insert(
            engine,
            zone_b,
            "og.CameraZone".into(),
            Some(&wire(json!({
                "min": { "x": 10.0, "y": 0.0 },
                "max": { "x": 20.0, "y": 10.0 },
                "scrollTime": 1.0
            }))),
        )
        .unwrap();

        // Spawn a CameraRail entity and two VirtualCameras to test rail + brain blend.
        let rail_ent = og_world_spawn(
            engine,
            Some(&wire(
                json!({ "position": { "x": 10.0, "y": 0.0, "z": 0.0 } }),
            )),
        )
        .unwrap() as f64;
        og_world_insert(
            engine,
            rail_ent,
            "og.CameraRail".into(),
            Some(&wire(json!({
                "points": 2,
                "p0": { "x": 0.0, "y": 0.0, "z": 0.0 },
                "p1": { "x": 10.0, "y": 0.0, "z": 0.0 },
                "smoothTime": 1.0
            }))),
        )
        .unwrap();

        let vcam_a = og_world_spawn(
            engine,
            Some(&wire(
                json!({ "position": { "x": 0.0, "y": 2.0, "z": 5.0 } }),
            )),
        )
        .unwrap() as f64;
        og_world_insert(
            engine,
            vcam_a,
            "og.VirtualCamera".into(),
            Some(&wire(json!({ "priority": 10, "blendTime": 1.0 }))),
        )
        .unwrap();
        let vcam_b = og_world_spawn(
            engine,
            Some(&wire(
                json!({ "position": { "x": 10.0, "y": 2.0, "z": 5.0 } }),
            )),
        )
        .unwrap() as f64;
        og_world_insert(
            engine,
            vcam_b,
            "og.VirtualCamera".into(),
            Some(&wire(json!({ "priority": 5, "blendTime": 1.0 }))),
        )
        .unwrap();

        // Prime tick 0: enter zone A, cut to vcam_a.
        assert!(og_engine_advance(engine, 1).ok);

        // Trigger zone A -> zone B scroll, vcam_a -> vcam_b blend, and shake trauma.
        og_world_set(
            engine,
            target,
            "og.Transform".into(),
            &wire(json!({ "position": { "x": 15.0, "y": 5.0, "z": 0.0 } })),
        )
        .unwrap();
        og_world_set(
            engine,
            vcam_b,
            "og.VirtualCamera".into(),
            &wire(json!({ "priority": 20 })),
        )
        .unwrap();
        og_camera_shake(engine, 1.0).unwrap();
        assert!(og_engine_advance(engine, 1).ok);

        let cam_before = res_json(engine, "og.Camera");
        let brain_before = res_json(engine, "og.CameraBrain");
        let scroll_before = cam_before["zoneScroll"].as_f64().unwrap();
        let blend_before = brain_before["blend"].as_f64().unwrap();
        let pos_x_before = cam_before["position"]["x"].as_f64().unwrap();
        let trauma_before = cam_before["trauma"].as_f64().unwrap();
        assert!(trauma_before > 0.99);
        assert!(scroll_before < 0.01);
        assert!(blend_before < 0.01);

        // Pause simulation (timeScale = 0) and advance 20 ticks:
        // shake must still decay (unscaled dt), while zoneScroll, brain blend and rail freeze.
        og_time_set_scale(engine, 0.0).unwrap();
        assert!(og_engine_advance(engine, 20).ok);

        let cam_paused = res_json(engine, "og.Camera");
        let brain_paused = res_json(engine, "og.CameraBrain");
        assert!(
            cam_paused["trauma"].as_f64().unwrap() < trauma_before - 0.3,
            "shake should decay during pause/hitstop"
        );
        assert_eq!(cam_paused["zoneScroll"].as_f64().unwrap(), scroll_before);
        assert_eq!(brain_paused["blend"].as_f64().unwrap(), blend_before);
        assert_eq!(cam_paused["position"]["x"].as_f64().unwrap(), pos_x_before);

        // Unpause: zoneScroll, brain blend and camera position resume advancing.
        og_time_set_scale(engine, 1.0).unwrap();
        assert!(og_engine_advance(engine, 15).ok);

        let cam_resumed = res_json(engine, "og.Camera");
        let brain_resumed = res_json(engine, "og.CameraBrain");
        assert!(cam_resumed["zoneScroll"].as_f64().unwrap() > 0.15);
        assert!(brain_resumed["blend"].as_f64().unwrap() > 0.15);
        assert!(cam_resumed["position"]["x"].as_f64().unwrap() > pos_x_before + 0.5);

        let _ = og_engine_destroy(engine);
    }
}
