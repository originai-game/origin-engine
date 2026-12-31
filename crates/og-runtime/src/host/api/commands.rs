//! Command registration and probe binding calls.

use super::*;

// ── commands ────────────────────────────────────────────────────────────────

pub fn og_commands_register(name: String, handler: u32, desc: Option<&[u8]>) -> Result<(), String> {
    if let Some(why) = rprobe::reserved(&name) {
        return Err(why);
    }
    let valid = og_probe::command::parse(&name)
        .is_ok_and(|s| s.len() == 1 && s[0].action == name && s[0].args.is_empty());
    if !valid {
        return Err(format!(
            "'{name}' is not an action name (snake_case, such as `spawn_wave`)"
        ));
    }
    let desc: wire::CommandDesc = wire::decode(desc, "desc")?;
    let decl = CommandDecl {
        handler,
        usage: desc.usage,
        doc: desc.doc,
    };
    let taken = DECL.with(|d| {
        let mut d = d.borrow_mut();
        if d.commands.contains_key(&name) {
            return true;
        }
        d.commands.insert(name.clone(), decl.clone());
        false
    });
    if taken {
        return Err(format!("'{name}' is already registered"));
    }
    // Engines already running take it too.
    for id in super::engine::engine_ids() {
        if let Ok(eng) = engine(id) {
            if eng.state.borrow().commands.contains_key(&name) {
                continue;
            }
            eng.state
                .borrow_mut()
                .commands
                .insert(name.clone(), decl.clone());
            if let Ok(mut probe) = eng.probe.try_borrow_mut() {
                let _ = rprobe::register_one(&mut probe, id, &name, &decl.usage, &decl.doc);
            }
        }
    }
    Ok(())
}

pub fn og_commands_parse(
    script: String,
) -> Result<std::vec::Vec<crate::host::wire::CommandStep>, String> {
    match og_probe::command::parse(&script) {
        Ok(steps) => Ok(steps
            .into_iter()
            .map(|s| wire::CommandStep {
                action: s.action,
                args: s.args,
            })
            .collect::<Vec<_>>()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn og_commands_schedule(
    world: u32,
    script: String,
) -> Result<crate::host::wire::CommandsReport, String> {
    (|| {
        let eng = engine(world)?;
        if let Some(frame) = running(world) {
            // Inside a system the probe is the tick's: the script is checked
            // now and scheduled at the next tick boundary, from that tick.
            let steps = og_probe::command::parse(&script).map_err(|e| e.to_string())?;
            // SAFETY: the frame is published while its system runs, and its
            // context is read only for the tick's clock.
            let time = unsafe { frame.ctx() }.time();
            let next = time.tick + 1;
            eng.state.borrow_mut().queued_scripts.push(script);
            return Ok(wire::CommandsReport {
                scheduled: steps.len() as u32,
                until_tick: (next + og_probe::command::least_ticks(&steps, time.rate)) as u32,
                warnings: Vec::new(),
            });
        }
        with_probe(&eng, false, |p, w| p.schedule(w, &script))?
            .map(|r| wire::CommandsReport {
                scheduled: r.scheduled,
                until_tick: r.until_tick as u32,
                warnings: r.warnings,
            })
            .map_err(|e| e.to_string())
    })()
}

pub fn og_commands_help(world: u32) -> Vec<crate::host::wire::CommandInfo> {
    engine(world)
        .ok()
        .and_then(|eng| {
            eng.probe.try_borrow().ok().map(|p| {
                p.help()
                    .iter()
                    .map(|c| wire::CommandInfo {
                        name: c.name.clone(),
                        usage: c.usage.clone(),
                        doc: c.doc.clone(),
                        core: c.core,
                    })
                    .collect::<Vec<_>>()
            })
        })
        .unwrap_or_else(|| {
            og_probe::command::CORE_ACTIONS
                .iter()
                .map(|(n, u, d)| wire::CommandInfo {
                    name: n.to_string(),
                    usage: u.to_string(),
                    doc: d.to_string(),
                    core: true,
                })
                .collect()
        })
}

// ── probe ───────────────────────────────────────────────────────────────────

/// One probe member by name directly through og-probe's in-process dispatcher
/// (zero JSON-RPC 2.0 string round-trip), matching the WebSocket contract.
fn member_json(probe: u32, method: &str, params: Value) -> Value {
    super::engine::call_value(probe, method, params).unwrap_or(Value::Null)
}

/// Only the external probe retains JSON. Its answers use the generated IDL
/// reader, never a second hand-written reader for each probe result.
fn member<T: wire::FromWire + Default>(probe: u32, method: &str, params: Value) -> T {
    answer(method, member_json(probe, method, params))
}

fn answer<T: wire::FromWire + Default>(method: &str, value: Value) -> T {
    let bytes = wire::encode_value(&wire::WireValue::from(value));
    wire::decode(Some(&bytes), method).expect("probe answer must match its IDL")
}

pub fn og_runtime_probe_get_engine_build(_probe: u32) -> String {
    og_core::build_identity::engine().to_owned()
}

pub fn og_runtime_probe_tick(probe: u32) -> u32 {
    og_world_get_tick(probe)
}

pub fn og_runtime_probe_state(probe: u32) -> wire::ProbeState {
    member(probe, "state", json!({}))
}

pub fn og_runtime_probe_advance(probe: u32, steps: u32) -> u32 {
    let v = member_json(
        probe,
        "advance",
        json!({ "steps": steps.min(og_probe::PLAYTEST_MAX_TICKS as u32) }),
    );
    v.as_u64()
        .map_or_else(|| og_world_get_tick(probe), |t| t as u32)
}

pub fn og_runtime_probe_pause(probe: u32) -> bool {
    member_json(probe, "pause", json!({}))
        .as_bool()
        .unwrap_or(false)
}

pub fn og_runtime_probe_resume(probe: u32) -> bool {
    member_json(probe, "resume", json!({}))
        .as_bool()
        .unwrap_or(false)
}

fn convert_injected_input(
    ev: wire::InjectedInput,
) -> Option<(og_probe::input::InjectedInput, f32)> {
    use og_probe::input::{
        A11yAct, InjectedInput as PInput, KeyAction, Modifiers, PadLayout, PointerAction,
        PointerButton, RawPad,
    };
    let finite = |v: f32| v.is_finite().then_some(v);
    let clamp_at = |at: Option<f32>| {
        at.filter(|a| a.is_finite())
            .map_or(0.0, |a| a.clamp(-1.0, 1.0))
    };
    match ev {
        wire::InjectedInput::Key(k) => {
            if k.key.is_empty() {
                return None;
            }
            let action = match k.action {
                wire::KeyAction::Press => KeyAction::Press,
                wire::KeyAction::Down => KeyAction::Down,
                wire::KeyAction::Up => KeyAction::Up,
            };
            let modifiers = k.modifiers.map_or_else(Modifiers::default, |m| Modifiers {
                alt: m.alt,
                control: m.control,
                platform: m.platform,
                shift: m.shift,
            });
            Some((
                PInput::Key {
                    key: k.key,
                    action,
                    modifiers,
                    subtick_q15: 0,
                },
                clamp_at(k.at),
            ))
        }
        wire::InjectedInput::Pointer(p) => {
            let action = match p.action {
                wire::PointerAction::Click => PointerAction::Click,
                wire::PointerAction::Move => PointerAction::Move,
                wire::PointerAction::Down => PointerAction::Down,
                wire::PointerAction::Up => PointerAction::Up,
            };
            let button = match p.button {
                wire::PointerButton::None => PointerButton::None,
                wire::PointerButton::Left => PointerButton::Left,
                wire::PointerButton::Middle => PointerButton::Middle,
                wire::PointerButton::Right => PointerButton::Right,
            };
            Some((
                PInput::Pointer {
                    action,
                    x: finite(p.x)?,
                    y: finite(p.y)?,
                    button,
                    id: p.id.unwrap_or(0),
                    movement_x: finite(p.movement_x.unwrap_or(0.0))?,
                    movement_y: finite(p.movement_y.unwrap_or(0.0))?,
                    subtick_q15: 0,
                },
                clamp_at(p.at),
            ))
        }
        wire::InjectedInput::Wheel(w) => Some((
            PInput::Wheel {
                x: finite(w.x)?,
                y: finite(w.y)?,
                delta_x: finite(w.delta_x)?,
                delta_y: finite(w.delta_y)?,
            },
            0.0,
        )),
        wire::InjectedInput::PointerLock(l) => {
            Some((PInput::PointerLock { locked: l.locked }, 0.0))
        }
        wire::InjectedInput::Text(t) => Some((
            PInput::Text {
                text: t.text,
                composing: t.composing.unwrap_or(false),
            },
            0.0,
        )),
        wire::InjectedInput::A11y(a) => {
            if a.path.is_empty() {
                return None;
            }
            let action = match a.action {
                wire::A11yActionKind::Focus => A11yAct::Focus,
                wire::A11yActionKind::Activate => A11yAct::Activate,
                wire::A11yActionKind::Increment => A11yAct::Increment,
                wire::A11yActionKind::Decrement => A11yAct::Decrement,
                wire::A11yActionKind::Agent => A11yAct::Agent,
                wire::A11yActionKind::Release => A11yAct::Release,
            };
            let name = a.name.unwrap_or_default();
            if (action == A11yAct::Agent) == name.is_empty() {
                return None;
            }
            Some((
                PInput::A11y {
                    action,
                    path: a.path,
                    name,
                    value: a.value.unwrap_or_default(),
                },
                0.0,
            ))
        }
        wire::InjectedInput::Gamepad(g) => {
            let hat = u8::try_from(g.hat.unwrap_or(0)).ok().filter(|h| *h < 16)?;
            let layout = match g.layout {
                None | Some(wire::GamepadLayout::Standard) => PadLayout::Standard,
                Some(wire::GamepadLayout::Web) => PadLayout::Web,
                Some(wire::GamepadLayout::Linux) => PadLayout::Linux,
                Some(wire::GamepadLayout::Windows) => PadLayout::Windows,
                Some(wire::GamepadLayout::Macos) => PadLayout::Mac,
                Some(wire::GamepadLayout::Xinput) => PadLayout::XInput,
            };
            let mut raw = RawPad {
                pad: g.pad.unwrap_or(0),
                connected: g.connected.unwrap_or(true),
                layout,
                hat,
                ..RawPad::default()
            };
            if let Some(guid) = g.guid.as_deref() {
                if guid.len() != 32 {
                    return None;
                }
                for (i, b) in raw.guid.iter_mut().enumerate() {
                    *b = u8::from_str_radix(guid.get(2 * i..2 * i + 2)?, 16).ok()?;
                }
            }
            if let Some(buttons) = g.buttons {
                if buttons.len() > raw.buttons.len() {
                    return None;
                }
                for (o, v) in raw.buttons.iter_mut().zip(buttons) {
                    *o = finite(v)?;
                }
            }
            if let Some(axes) = g.axes {
                if axes.len() > raw.axes.len() {
                    return None;
                }
                for (o, v) in raw.axes.iter_mut().zip(axes) {
                    *o = finite(v)?;
                }
            }
            Some((PInput::Gamepad(raw), 0.0))
        }
    }
}

pub fn og_runtime_probe_input(probe: u32, event: &[u8]) -> bool {
    let Ok(ev) = wire::decode::<wire::InjectedInput>(Some(event), "event") else {
        return false;
    };
    let Some((input, at)) = convert_injected_input(ev) else {
        return false;
    };
    let Ok(eng) = engine(probe) else {
        return false;
    };
    if super::engine::tick_boundary(&eng).is_err() {
        return false;
    }
    let Some(input) = crate::present::opening::seen(&eng, input) else {
        return true;
    };
    rprobe::with_probe(&eng, true, |p, w| p.input_at(w, &input, at)).unwrap_or(false)
}

/// Decodes a batch of raw 64-byte input-ring slots directly in Rust and feeds
/// every event into the engine's input queue in a single FFI crossing.
pub fn pump_input_ring(
    engine_id: u32,
    slots: &[u8],
    now_epoch_ms: f64,
    ahead_ms: f64,
    tick_ms: f64,
) -> u32 {
    if slots.is_empty() {
        return 0;
    }
    let Ok(eng) = engine(engine_id) else {
        return 0;
    };
    if super::engine::tick_boundary(&eng).is_err() {
        return 0;
    }
    let events = og_input::ring::decode_slots_timed(slots);
    if events.is_empty() {
        return 0;
    }
    rprobe::with_probe(&eng, true, |p, w| {
        let mut accepted = 0u32;
        for (input, time_ms) in events {
            let at = if time_ms > 0.0 && tick_ms > 0.0 {
                let raw = (ahead_ms - (now_epoch_ms - time_ms)) / tick_ms;
                if raw.is_finite() {
                    raw.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            } else {
                0.0
            };
            let seen = crate::present::opening::seen(&eng, input);
            if seen.is_none_or(|input| p.input_at(w, &input, at as f32)) {
                accepted += 1;
            }
        }
        accepted
    })
    .unwrap_or(0)
}

pub fn og_runtime_probe_accepted(probe: u32) -> u32 {
    member_json(probe, "accepted", json!({}))
        .as_u64()
        .unwrap_or(0) as u32
}

pub fn og_runtime_probe_pick(probe: u32, x: f64, y: f64) -> Option<wire::PickResult> {
    member(probe, "pick", json!({ "x": x, "y": y }))
}

pub fn og_engine_probe_pick_ui(probe: u32, x: f64, y: f64) -> Option<wire::UiPickElement> {
    member(probe, "pick_ui", json!({ "x": x, "y": y }))
}

pub fn og_engine_probe_ui(probe: u32, within: Option<&[u8]>) -> wire::UiTreeResult {
    let within = wire::decode::<Option<String>>(within, "within").unwrap_or_default();
    member(probe, "ui", json!({ "within": within }))
}

pub fn og_engine_probe_ui_act(probe: u32, request: &[u8]) -> wire::UiActResult {
    member(
        probe,
        "ui_act",
        wire::decode::<wire::UiActRequest>(Some(request), "request")
            .map(|request| request.to_json())
            .unwrap_or(json!({})),
    )
}

pub fn og_runtime_probe_entity(
    probe: u32,
    id: String,
) -> Option<std::collections::BTreeMap<String, wire::WireValue>> {
    member(probe, "entity", json!({ "id": id }))
}

pub fn og_runtime_probe_bounds(
    probe: u32,
    id: String,
) -> Option<std::collections::BTreeMap<String, wire::ProbeTunable>> {
    member(probe, "bounds", json!({ "id": id }))
}

pub fn og_runtime_probe_patch(probe: u32, id: String, parameter: String, value: &[u8]) -> bool {
    let Ok(value) = wire::decode::<wire::WireValue>(Some(value), "value") else {
        return false;
    };
    member_json(
        probe,
        "patch",
        json!({ "id": id, "parameter": parameter, "value": value.to_json() }),
    )
    .as_bool()
    .unwrap_or(false)
}

pub fn og_runtime_probe_run(probe: u32, program: &[u8]) -> wire::ProbeProgramResult {
    let program = wire::decode::<Vec<wire::ProbeOperation>>(Some(program), "program")
        .unwrap_or_default()
        .to_json();
    member(probe, "run", json!({ "program": program }))
}

pub fn og_engine_probe_hello(probe: u32) -> wire::Hello {
    let mut raw = member_json(
        probe,
        "hello",
        json!({
            "hostBuildId": og_core::build_identity::host_build(),
            "simAbiId": og_core::build_identity::sim_abi(),
        }),
    );
    if let Some(obj) = raw.as_object_mut()
        && !obj.contains_key("engineBuild")
        && let Some(hb) = obj.get("hostBuildId").cloned()
    {
        obj.insert("engineBuild".into(), hb);
    }
    let value = wire::WireValue::from(raw);
    let bytes = wire::encode_value(&value);
    wire::decode(Some(&bytes), "hello").unwrap_or_default()
}

pub fn og_engine_probe_capture(
    probe: u32,
    width: Option<u32>,
    height: Option<u32>,
    fit: Option<u32>,
    region: Option<&[u8]>,
) -> Option<wire::Capture> {
    let mut params = json!({ "width": width.unwrap_or(0), "height": height.unwrap_or(0) });
    if let Some(fit) = fit {
        params["fit"] = json!(fit);
    }
    if let Some(region) = wire::decode::<Option<wire::ScreenBox>>(region, "region")
        .ok()
        .flatten()
    {
        params["region"] = region.to_json();
    }
    member(probe, "capture", params)
}

pub fn og_engine_probe_marks(probe: u32, desc: Option<&[u8]>) -> Option<wire::MarkedCapture> {
    member(
        probe,
        "marks",
        wire::decode::<wire::MarksDesc>(desc, "desc")
            .map(|desc| desc.to_json())
            .unwrap_or(json!({})),
    )
}

pub fn og_engine_probe_capture_views(
    probe: u32,
    views: &[u8],
    width: Option<u32>,
    height: Option<u32>,
    fit: Option<u32>,
) -> Option<wire::ViewFrames> {
    let mut params = json!({
        "views": wire::decode::<Vec<wire::Viewpoint>>(Some(views), "views").map(|views| views.to_json()).unwrap_or(Value::Null),
        "width": width.unwrap_or(0),
        "height": height.unwrap_or(0),
    });
    if let Some(fit) = fit {
        params["fit"] = json!(fit);
    }
    member(probe, "capture_views", params)
}

pub fn og_engine_probe_visible(probe: u32, id: String) -> Option<wire::Visibility> {
    member(probe, "visible", json!({ "id": id }))
}

pub fn og_engine_probe_timeline(probe: u32) -> wire::RunTimeline {
    member(probe, "timeline", json!({}))
}

pub fn og_engine_probe_sweep(probe: u32, desc: Option<&[u8]>) -> Option<wire::SweepResult> {
    member(
        probe,
        "sweep",
        wire::decode::<wire::SweepDesc>(desc, "desc")
            .map(|desc| desc.to_json())
            .unwrap_or(json!({})),
    )
}

pub fn og_engine_probe_reload(probe: u32) -> Option<wire::ReloadReport> {
    member(probe, "reload", json!({}))
}

pub fn og_engine_probe_snapshot(probe: u32) -> Option<wire::SnapshotInfo> {
    member(probe, "snapshot", json!({}))
}

pub fn og_engine_probe_restore(probe: u32, id: String) -> bool {
    member_json(probe, "restore", json!({ "id": id }))
        .as_bool()
        .unwrap_or(false)
}

pub fn og_engine_probe_dump(probe: u32, desc: Option<&[u8]>) -> Option<wire::DumpResult> {
    let mut d = wire::decode::<wire::DumpDesc>(desc, "desc")
        .map(|desc| desc.to_json())
        .unwrap_or(json!({}));
    if d["what"].is_null() {
        d["what"] = json!("world");
    }
    member(probe, "dump", d)
}

pub fn og_engine_probe_commands(probe: u32, script: String) -> Option<wire::CommandsReport> {
    member(probe, "commands", json!({ "script": script }))
}

pub fn og_engine_probe_listen(probe: u32, seconds: Option<f64>) -> Option<wire::Heard> {
    member(
        probe,
        "listen",
        json!({ "seconds": seconds.unwrap_or(1.0) }),
    )
}

pub fn og_engine_probe_memory(probe: u32) -> Option<wire::ProbeMemory> {
    member(probe, "memory", json!({}))
}

/// `joints`: "all" (none given), "humanoid" or "none".
pub fn og_engine_probe_describe(probe: u32, joints: Option<String>) -> wire::Description {
    let params = match joints {
        Some(j) => json!({ "joints": j }),
        None => json!({}),
    };
    member(probe, "describe", params)
}

/// The external JSON-RPC entry reports a malformed expectation as a call error.
pub fn og_engine_probe_expect(probe: u32, what: String) -> wire::ExpectResult {
    member(probe, "expect", json!({ "what": what }))
}

pub fn og_engine_probe_expectations(probe: u32) -> wire::ExpectReport {
    member(probe, "expectations", json!({}))
}

pub fn og_engine_probe_assertions(probe: u32, take: Option<bool>) -> wire::AssertReport {
    member(
        probe,
        "assertions",
        json!({ "take": take.unwrap_or(false) }),
    )
}

pub fn og_engine_probe_observe(
    probe: u32,
    records: Option<&[u8]>,
    types: Option<bool>,
) -> wire::WireValue {
    let records = wire::decode::<Option<Vec<String>>>(records, "records")
        .ok()
        .flatten()
        .filter(|a| !a.is_empty());
    let with_types = types.unwrap_or(false);
    let mut out = json!({ "tick": 0, "resources": {}, "components": {} });
    if let Ok(eng) = crate::engine::engine(probe)
        && let Ok(world) = eng.world_ref()
    {
        let mut resources = serde_json::Map::new();
        let mut components = serde_json::Map::new();
        let mut type_map = serde_json::Map::new();
        let query_res = member_json(probe, "query", json!({ "limit": 1024 }));
        if let Some(rows) = query_res.get("rows").and_then(Value::as_array) {
            for row in rows {
                let Some(id) = row.get("id").and_then(Value::as_str) else {
                    continue;
                };
                if let Some(comps) = row.get("components").and_then(Value::as_object) {
                    for (name, val) in comps {
                        let wanted = match &records {
                            Some(r) => r.contains(name),
                            None => !name.starts_with("og."),
                        };
                        if !wanted {
                            continue;
                        }
                        components
                            .entry(name.clone())
                            .or_insert_with(|| Value::Object(serde_json::Map::new()))
                            .as_object_mut()
                            .unwrap()
                            .insert(id.to_owned(), val.clone());
                    }
                }
            }
        }
        for i in 0..world.type_count() {
            let sid = og_ecs::SchemaId::from_index(i as u32);
            let Ok(schema) = world.schema(sid) else {
                continue;
            };
            let wanted = match &records {
                Some(r) => r.contains(&schema.name),
                None => !schema.name.starts_with("og."),
            };
            if !wanted {
                continue;
            }
            if world.has_resource_id(sid)
                && let Some(v) = og_probe::resource_json(&world, &schema.name)
            {
                resources.insert(schema.name.clone(), v);
            }
            if with_types {
                let fields: Vec<Value> = schema
                    .fields
                    .iter()
                    .map(|f| {
                        json!({
                            "name": f.name,
                            "type": f.ty.name(),
                            "min": f.min,
                            "max": f.max,
                            "variants": f.variants,
                        })
                    })
                    .collect();
                let kind = if resources.contains_key(&schema.name) {
                    "resource"
                } else if components.contains_key(&schema.name) {
                    "component"
                } else {
                    "event"
                };
                type_map.insert(
                    schema.name.clone(),
                    json!({ "kind": kind, "fields": fields }),
                );
            }
        }
        if with_types {
            let st = eng.state.borrow();
            for (name, t) in type_map.iter_mut() {
                if let Some(l) = st.layouts.get(name) {
                    t["kind"] = json!(match l.kind {
                        crate::host::codec::RecordKind::Component => "component",
                        crate::host::codec::RecordKind::Resource => "resource",
                        crate::host::codec::RecordKind::Event => "event",
                    });
                }
            }
        }
        out = json!({
            "tick": world.time().tick,
            "resources": resources,
            "components": components,
        });
        if with_types {
            out["types"] = Value::Object(type_map);
        }
    }
    out.into()
}

pub fn og_engine_probe_assertion_events(probe: u32) -> wire::AssertEvents {
    // A run's host reads these after every tick, so the read touches the
    // assertions alone: a probe call also rebuilds the names of the world.
    crate::engine::engine(probe).map_or_else(
        |_| Default::default(),
        |eng| {
            answer(
                "assertion_events",
                eng.assertions.borrow_mut().take_events(),
            )
        },
    )
}

pub fn og_engine_probe_logs(probe: u32, take: Option<bool>) -> wire::ProbeLogs {
    member(probe, "logs", json!({ "take": take.unwrap_or(false) }))
}

pub fn og_engine_probe_set(probe: u32, target: String, value: &[u8]) -> wire::ProbeSetResult {
    let val = wire::decode::<wire::WireValue>(Some(value), "value")
        .unwrap_or_default()
        .to_json();
    member(probe, "set", json!({ "target": target, "value": val }))
}

pub fn og_engine_probe_get(probe: u32, target: String) -> wire::ProbeGetResult {
    member(probe, "get", json!({ "target": target }))
}
