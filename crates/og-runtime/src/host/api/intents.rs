//! Reflected gameplay inputs. Presentation never supplies a simulation snapshot.
use super::*;

pub(crate) fn send_intent(
    eng: &Engine,
    ctx: Option<&og_ecs::SystemContext<'_>>,
    name: &str,
    payload: &[u8],
) -> Result<(), String> {
    let (layout, id) = if ctx.is_some() {
        running_record(eng, name, RecordKind::Event)?
    } else {
        event_layout(eng, name)?
    };
    let schema = layout.schema();
    let hash = schema.layout_hash();
    og_input::InputLayer::validate_intent(&schema, hash, payload).map_err(err)?;
    let tick = if let Some(ctx) = ctx {
        ctx.send_bytes(id, payload).map_err(err)?;
        ctx.note_input_event(id);
        ctx.time().tick + 1
    } else {
        let mut world = eng.world()?;
        og_input::InputLayer::new()
            .inject_intent(&mut world, name, hash, payload)
            .map_err(err)?;
        world.time().tick
    };
    let record = wire::RecordedIntent {
        tick: tick as f64,
        name: name.to_string(),
        layout_hash: hash.to_string(),
        payload: payload.iter().map(|&b| u32::from(b)).collect(),
    };
    eng.state.borrow_mut().recorded_intents.push(record);
    Ok(())
}

pub fn og_input_intent(world: u32, event: String, payload: &[u8]) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let frame = running(world);
        let (layout, _) = if frame.is_some() {
            running_record(&eng, &event, RecordKind::Event)?
        } else {
            event_layout(&eng, &event)?
        };
        let payload = wire::decode::<wire::WireValue>(Some(payload), "payload")?;
        let bytes = layout.encode(None, Some(&payload.to_json()))?;
        // SAFETY: the frame's context remains live throughout this host call.
        let ctx = frame.as_ref().map(|frame| unsafe { frame.ctx() });
        send_intent(&eng, ctx.as_deref(), &event, &bytes)
    })()
}

/// The event types the input path has delivered in this world (og-input's
/// sink marks each intent's): input a restart check leaves out.
pub fn world_input_events(world: u32) -> Vec<String> {
    engine(world)
        .and_then(|eng| eng.world_ref().map(|w| w.input_events()))
        .unwrap_or_default()
}

pub fn og_input_take_intents(world: u32) -> Vec<wire::RecordedIntent> {
    engine(world).map_or_else(
        |_| Vec::new(),
        |eng| std::mem::take(&mut eng.state.borrow_mut().recorded_intents),
    )
}

pub fn og_input_replay_intent(world: u32, intent: &[u8]) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let record: wire::RecordedIntent = wire::decode(Some(intent), "intent")?;
        if record.tick < 0.0 || record.tick.fract() != 0.0 {
            return Err("recorded intent needs an integer tick".into());
        }
        let tick = record.tick as u64;
        if eng.world_ref()?.time().tick != tick {
            return Err(format!(
                "recorded intent tick {tick} differs from world tick {}",
                eng.world_ref()?.time().tick
            ));
        }
        let invalid = || "invalid recorded intent name, layoutHash or payload".to_string();
        let name = record.name;
        let layout_hash: u64 = record.layout_hash.parse().map_err(|_| invalid())?;
        let payload = record
            .payload
            .into_iter()
            .map(|b| u8::try_from(b).map_err(|_| invalid()))
            .collect::<Result<Vec<u8>, String>>()?;
        event_layout(&eng, &name)?;
        let mut w = eng.world()?;
        og_input::InputLayer::new()
            .inject_intent(&mut w, &name, layout_hash, &payload)
            .map_err(err)
    })()
}

/// The fields of this world's types that hold a stamp on the clock (unit
/// `tick` or `time`), as (type, field schema with its unit and default),
/// which a snapshot does not carry: a restart check reads them from each
/// world's clock.
pub fn world_clock_fields(world: u32) -> Vec<(String, og_core::reflect::FieldSchema)> {
    engine(world)
        .and_then(|eng| {
            eng.world_ref().map(|w| {
                w.schemas()
                    .into_iter()
                    .flat_map(|s| {
                        s.fields
                            .into_iter()
                            .filter(|f| matches!(f.unit.as_deref(), Some("tick" | "time")))
                            .map(move |f| (s.name.clone(), f))
                    })
                    .collect()
            })
        })
        .unwrap_or_default()
}
