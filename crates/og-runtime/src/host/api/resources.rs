//! World's resources and events.

use super::*;

pub(super) fn time_json(t: Time, scale: og_core::TimeScale) -> Value {
    let mut v =
        json!({ "tick": t.tick, "dt": t.seconds(1), "elapsed": t.elapsed(), "rate": t.rate });
    if let (Value::Object(o), Value::Object(s)) =
        (&mut v, crate::present::feel::time_scale_json(scale, t))
    {
        o.extend(s);
    }
    v
}

pub(super) fn rng_json(r: &Rng) -> Value {
    json!({ "seed": r.seed(), "state": r.save() })
}

/// A resource's current value as JSON, outside or inside a system.
pub(crate) fn resource_value(eng: &Engine, name: &str) -> Result<Value, String> {
    if let Some(f) = running(eng.id) {
        // SAFETY: the frame is published while its system runs.
        let ctx = unsafe { f.ctx() };
        let st = eng.state.borrow();
        let s = &st.systems[f.system];
        let declared = s.reads.iter().chain(&s.writes).any(|r| r == name);
        if name == Time::NAME {
            return Ok(time_json(ctx.time(), ctx.time_scale()));
        }
        if !declared {
            let system = f.system;
            drop(st);
            return Err(undeclared(eng, system, "read", name));
        }
        if name == Rng::NAME {
            return ctx.resource::<Rng>().map(|r| rng_json(&r)).map_err(err);
        }
        drop(st);
        let (layout, bytes) = resource_packed(eng, name)?;
        return Ok(layout.decode(&bytes));
    }
    if name == Time::NAME {
        let w = eng.world_ref()?;
        return Ok(time_json(w.time(), w.time_scale()));
    }
    if name == Rng::NAME {
        let w = eng.world_ref()?;
        return w.resource::<Rng>().map(|r| rng_json(&r)).map_err(err);
    }
    let (layout, bytes) = resource_packed(eng, name)?;
    Ok(layout.decode(&bytes))
}

/// Generated typed read of a reflected resource directly from packed bytes (zero OGWire double serialization).
pub(crate) fn resource_read_typed<T: wire::FromPacked + Default>(
    eng: &Engine,
    name: &str,
) -> Result<T, String> {
    let (layout, bytes) = resource_packed(eng, name)?;
    layout.read(&bytes)
}

fn resource_packed(eng: &Engine, name: &str) -> Result<(Layout, Vec<u8>), String> {
    if let Some(f) = running(eng.id) {
        let st = eng.state.borrow();
        let s = &st.systems[f.system];
        if !s.reads.iter().chain(&s.writes).any(|r| r == name) {
            drop(st);
            return Err(undeclared(eng, f.system, "read", name));
        }
        drop(st);
        let (layout, id) = running_record(eng, name, RecordKind::Resource)?;
        // SAFETY: the frame is published while its system runs.
        let bytes = unsafe { f.ctx() }.resource_bytes(id).map_err(err)?;
        return Ok((layout, bytes));
    }
    let w = eng.world_ref()?;
    let layout = eng
        .state
        .borrow()
        .layouts
        .get(name)
        .filter(|l| l.kind == RecordKind::Resource)
        .cloned()
        .ok_or_else(|| format!("'{name}' is not a registered resource"))?;
    // A lazy resource no game has named yet (og.TimeGroups): its default,
    // read without registering it, so reading leaves the hash alone.
    let Ok(id) = w.id_by_name(name) else {
        if crate::engine::lazy::is_deferred(eng, name) {
            let bytes = layout.encode(None, None)?;
            return Ok((layout, bytes));
        }
        return Err(format!("no type named '{name}'"));
    };
    let bytes = w.resource_bytes(id).map_err(err)?;
    Ok((layout, bytes))
}

pub fn og_world_resource(world: u32, res: String) -> Result<wire::WireValue, String> {
    let eng = engine(world)?;
    if res == Time::NAME || res == Rng::NAME {
        return resource_value(&eng, &res).map(Into::into);
    }
    let (layout, bytes) = resource_packed(&eng, &res)?;
    layout.read::<wire::WireValue>(&bytes)
}

pub(super) fn event_layout(eng: &Engine, name: &str) -> Result<(Layout, og_ecs::SchemaId), String> {
    if crate::engine::lazy::is_deferred(eng, name)
        && eng.world_ref().is_ok_and(|w| w.id_by_name(name).is_err())
    {
        crate::engine::lazy::ensure(eng, &mut *eng.world()?, name)?;
    }
    let st = eng.state.borrow();
    match st.layouts.get(name) {
        Some(l) if l.kind == RecordKind::Event => {
            let l = l.clone();
            drop(st);
            let id = eng.world_ref()?.id_by_name(name).map_err(err)?;
            Ok((l, id))
        }
        _ => Err(st
            .warnings
            .iter()
            .find(|w| w.starts_with(&format!("{name} ")))
            .cloned()
            .unwrap_or_else(|| format!("'{name}' is not a registered event"))),
    }
}

/// `world.events`: inside a system, the events delivered this tick (sent
/// during the previous one), which the system must declare among its reads;
/// between ticks, the events sent since the last tick, which the next tick
/// delivers. The IDL answers a list, so a refusal is an empty list.
pub fn og_world_events(world: u32, event: String) -> Vec<wire::WireValue> {
    let list = (|| -> Result<Vec<wire::WireValue>, String> {
        let eng = engine(world)?;
        let bytes = if let Some(f) = running(world) {
            if crate::host::platform::is_platform_event(&event)
                && crate::host::platform::withheld(world)
            {
                return Ok(Vec::new());
            }
            let (layout, id) = running_record(&eng, &event, RecordKind::Event)?;
            // SAFETY: the frame is published while its system runs.
            let all = unsafe { f.ctx() }
                .events_bytes(id)
                .map_err(|_| undeclared(&eng, f.system, "read", &event))?;
            (layout, all)
        } else {
            let (layout, id) = event_layout(&eng, &event)?;
            let all = eng.world_ref()?.pending_events_bytes(id).map_err(err)?;
            (layout, all)
        };
        bytes.1.iter().map(|b| bytes.0.read(b)).collect()
    })();
    list.unwrap_or_default()
}

pub fn og_world_emit(world: u32, event: String, payload: &[u8]) -> Result<(), String> {
    if let Some(f) = running(world) {
        return (|| {
            let eng = engine(world)?;
            let (layout, id) = running_record(&eng, &event, RecordKind::Event)?;
            let declared = eng.state.borrow().systems[f.system].writes.contains(&event);
            if !declared {
                return Err(undeclared(&eng, f.system, "write", &event));
            }
            let bytes = layout.encode(
                None,
                Some(&wire::decode::<wire::WireValue>(Some(payload), "payload")?.to_json()),
            )?;
            // SAFETY: the frame is published while its system runs.
            unsafe { f.ctx() }
                .send_bytes(id, &bytes)
                .map_err(|_| undeclared(&eng, f.system, "write", &event))
        })();
    }
    (|| {
        let eng = engine(world)?;
        let (layout, id) = event_layout(&eng, &event)?;
        let bytes = layout.encode(
            None,
            Some(&wire::decode::<wire::WireValue>(Some(payload), "payload")?.to_json()),
        )?;
        eng.world()?.send_bytes(id, &bytes).map_err(err)
    })()
}
