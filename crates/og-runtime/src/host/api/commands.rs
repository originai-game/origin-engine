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
fn member(probe: u32, method: &str, params: Value) -> Value {
    let frame =
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let answer = super::engine::call_rpc(probe, &frame);
    let v: Value = serde_json::from_str(&answer).unwrap_or(Value::Null);
    v.get("result").cloned().unwrap_or(Value::Null)
}

pub fn og_runtime_probe_get_engine_build(_probe: u32) -> String {
    og_core::build_identity::ENGINE.to_owned()
}

pub fn og_runtime_probe_tick(probe: u32) -> u32 {
    og_world_get_tick(probe)
}

pub fn og_runtime_probe_state(probe: u32) -> Value {
    member(probe, "state", json!({}))
}

pub fn og_runtime_probe_advance(probe: u32, steps: u32) -> u32 {
    let v = member(
        probe,
        "advance",
        json!({ "steps": steps.min(og_probe::PLAYTEST_MAX_TICKS as u32) }),
    );
    v.as_u64()
        .map_or_else(|| og_world_get_tick(probe), |t| t as u32)
}

pub fn og_runtime_probe_pause(probe: u32) -> bool {
    member(probe, "pause", json!({})).as_bool().unwrap_or(false)
}

pub fn og_runtime_probe_resume(probe: u32) -> bool {
    member(probe, "resume", json!({}))
        .as_bool()
        .unwrap_or(false)
}

pub fn og_runtime_probe_input(probe: u32, event: &[u8]) -> bool {
    let Ok(ev) = wire::decode_value(Some(event)) else {
        return false;
    };
    member(probe, "input", json!({ "event": ev }))
        .as_bool()
        .unwrap_or(false)
}

pub fn og_runtime_probe_accepted(probe: u32) -> u32 {
    member(probe, "accepted", json!({})).as_u64().unwrap_or(0) as u32
}

pub fn og_runtime_probe_pick(probe: u32, x: f64, y: f64) -> Value {
    member(probe, "pick", json!({ "x": x, "y": y }))
}

pub fn og_engine_probe_pick_ui(probe: u32, x: f64, y: f64) -> Value {
    member(probe, "pick_ui", json!({ "x": x, "y": y }))
}

pub fn og_engine_probe_ui(probe: u32, within: Option<&[u8]>) -> Value {
    let within = wire::decode_value(within).unwrap_or(Value::Null);
    member(probe, "ui", json!({ "within": within }))
}

pub fn og_engine_probe_ui_act(probe: u32, request: &[u8]) -> Value {
    member(
        probe,
        "ui_act",
        wire::decode_value(Some(request)).unwrap_or(json!({})),
    )
}

pub fn og_runtime_probe_entity(probe: u32, id: String) -> Value {
    member(probe, "entity", json!({ "id": id }))
}

pub fn og_runtime_probe_bounds(probe: u32, id: String) -> Value {
    member(probe, "bounds", json!({ "id": id }))
}

pub fn og_runtime_probe_patch(probe: u32, id: String, parameter: String, value: &[u8]) -> bool {
    let Ok(value) = wire::decode_value(Some(value)) else {
        return false;
    };
    member(
        probe,
        "patch",
        json!({ "id": id, "parameter": parameter, "value": value }),
    )
    .as_bool()
    .unwrap_or(false)
}

pub fn og_runtime_probe_run(probe: u32, program: &[u8]) -> Value {
    let program = wire::decode_value(Some(program)).unwrap_or(json!([]));
    member(probe, "run", json!({ "program": program }))
}

pub fn og_engine_probe_hello(probe: u32) -> Value {
    member(
        probe,
        "hello",
        json!({"engineBuild": og_core::build_identity::ENGINE}),
    )
}

pub fn og_engine_probe_capture(
    probe: u32,
    width: Option<u32>,
    height: Option<u32>,
    fit: Option<u32>,
    region: Option<&[u8]>,
) -> Value {
    let mut params = json!({ "width": width.unwrap_or(0), "height": height.unwrap_or(0) });
    if let Some(fit) = fit {
        params["fit"] = json!(fit);
    }
    if let Some(region) = wire::decode_value(region).ok().filter(|r| !r.is_null()) {
        params["region"] = region;
    }
    member(probe, "capture", params)
}

pub fn og_engine_probe_marks(probe: u32, desc: Option<&[u8]>) -> Value {
    member(
        probe,
        "marks",
        wire::decode_value(desc).unwrap_or(json!({})),
    )
}

pub fn og_engine_probe_capture_views(
    probe: u32,
    views: &[u8],
    width: Option<u32>,
    height: Option<u32>,
    fit: Option<u32>,
) -> Value {
    let mut params = json!({
        "views": wire::decode_value(Some(views)).unwrap_or(json!(null)),
        "width": width.unwrap_or(0),
        "height": height.unwrap_or(0),
    });
    if let Some(fit) = fit {
        params["fit"] = json!(fit);
    }
    member(probe, "capture_views", params)
}

pub fn og_engine_probe_visible(probe: u32, id: String) -> Value {
    member(probe, "visible", json!({ "id": id }))
}

pub fn og_engine_probe_timeline(probe: u32) -> Value {
    member(probe, "timeline", json!({}))
}

pub fn og_engine_probe_sweep(probe: u32, desc: Option<&[u8]>) -> Value {
    member(
        probe,
        "sweep",
        wire::decode_value(desc).unwrap_or(json!({})),
    )
}

pub fn og_engine_probe_reload(probe: u32) -> Value {
    member(probe, "reload", json!({}))
}

pub fn og_engine_probe_snapshot(probe: u32) -> Value {
    member(probe, "snapshot", json!({}))
}

pub fn og_engine_probe_restore(probe: u32, id: String) -> bool {
    member(probe, "restore", json!({ "id": id }))
        .as_bool()
        .unwrap_or(false)
}

pub fn og_engine_probe_dump(probe: u32, desc: Option<&[u8]>) -> Value {
    let mut d = wire::decode_value(desc).unwrap_or(json!({}));
    if d["what"].is_null() {
        d["what"] = json!("world");
    }
    member(probe, "dump", d)
}

pub fn og_engine_probe_commands(probe: u32, script: String) -> Value {
    member(probe, "commands", json!({ "script": script }))
}

pub fn og_engine_probe_listen(probe: u32, seconds: Option<f64>) -> Value {
    member(
        probe,
        "listen",
        json!({ "seconds": seconds.unwrap_or(1.0) }),
    )
}

pub fn og_engine_probe_memory(probe: u32) -> Value {
    member(probe, "memory", json!({}))
}

/// `joints`: "all" (none given), "humanoid" or "none".
pub fn og_engine_probe_describe(probe: u32, joints: Option<String>) -> Value {
    let params = match joints {
        Some(j) => json!({ "joints": j }),
        None => json!({}),
    };
    member(probe, "describe", params)
}

/// A malformed expectation answers null (the call's error names why).
pub fn og_engine_probe_expect(probe: u32, what: String) -> Value {
    member(probe, "expect", json!({ "what": what }))
}

pub fn og_engine_probe_expectations(probe: u32) -> Value {
    member(probe, "expectations", json!({}))
}

pub fn og_engine_probe_assertions(probe: u32, take: Option<bool>) -> Value {
    member(
        probe,
        "assertions",
        json!({ "take": take.unwrap_or(false) }),
    )
}

pub fn og_engine_probe_observe(probe: u32, records: Option<&[u8]>, types: Option<bool>) -> Value {
    let records = wire::decode::<Option<Vec<String>>>(records, "records")
        .ok()
        .flatten()
        .filter(|a| !a.is_empty());
    let mut out = member(
        probe,
        "observe",
        json!({ "records": records, "types": types.unwrap_or(false) }),
    );
    // Each record's kind, from the layouts the game declared.
    if let (Some(types), Ok(eng)) = (out["types"].as_object_mut(), crate::engine::engine(probe)) {
        let st = eng.state.borrow();
        for (name, t) in types.iter_mut() {
            if let Some(l) = st.layouts.get(name) {
                t["kind"] = json!(match l.kind {
                    crate::host::codec::RecordKind::Component => "component",
                    crate::host::codec::RecordKind::Resource => "resource",
                    crate::host::codec::RecordKind::Event => "event",
                });
            }
        }
    }
    out
}

pub fn og_engine_probe_assertion_events(probe: u32) -> Value {
    member(probe, "assertion_events", json!({}))
}

pub fn og_engine_probe_logs(probe: u32, take: Option<bool>) -> Value {
    member(probe, "logs", json!({ "take": take.unwrap_or(false) }))
}

pub fn og_engine_probe_set(probe: u32, target: String, value: &[u8]) -> Value {
    let val: Value = wire::decode_value(Some(value)).unwrap_or(Value::Null);
    member(probe, "set", json!({ "target": target, "value": val }))
}

pub fn og_engine_probe_get(probe: u32, target: String) -> Value {
    member(probe, "get", json!({ "target": target }))
}
