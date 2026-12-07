//! Command registration and probe binding calls.

use super::*;

// ── commands ────────────────────────────────────────────────────────────────

pub fn og_commands_register(name: String, handler: u32, desc: Option<&[u8]>) -> Result<(), String> {
    if let Some(why) = rprobe::reserved(&name) {
        return Err(why);
    }
    let valid = og_probe::command::parse(&format!("0:{name}"))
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
                at: s.at as f32,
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
            let rate = f64::from(time.rate);
            let last = steps.iter().map(|s| (s.at * rate).round() as u64).max();
            eng.state.borrow_mut().queued_scripts.push(script);
            return Ok(wire::CommandsReport {
                scheduled: steps.len() as u32,
                until_tick: (next + last.unwrap_or(0)) as u32,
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

/// One probe member by name through og-probe's JSON entry, so the typed
/// binding symbols answer exactly what the WebSocket and the request ring do.
fn member_json(probe: u32, method: &str, params: Value) -> Value {
    let frame =
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let answer = super::engine::call_rpc(probe, &frame);
    let v: Value = serde_json::from_str(&answer).unwrap_or(Value::Null);
    v.get("result").cloned().unwrap_or(Value::Null)
}

/// Only the external probe retains JSON. Its answers use the generated IDL
/// reader, never a second hand-written reader for each probe result.
fn member<T: wire::FromWire + Default>(probe: u32, method: &str, params: Value) -> T {
    let value = wire::WireValue::from(member_json(probe, method, params));
    let bytes = wire::encode_value(&value);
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

pub fn og_runtime_probe_input(probe: u32, event: &[u8]) -> bool {
    let Ok(ev) = wire::decode::<wire::InjectedInput>(Some(event), "event") else {
        return false;
    };
    member_json(probe, "input", json!({ "event": ev.to_json() }))
        .as_bool()
        .unwrap_or(false)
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
        && let Ok(world) = eng.world()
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
    member(probe, "assertion_events", json!({}))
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
