//! `og-probe` contract tests: typed `ProbeRequest`, paginated `query`
//! (>256 entities), `wait_until`, `capture_strip`, 33-op `Probe::run` with
//! `stopOnFail`, and Seam 5 fact hooks.
#![cfg(not(feature = "publish"))]

use crate::support::{Transform, build};
use og_ecs::World;
use og_probe::protocol::{
    ClearanceParams, ClearanceResult, EcsDiffParams, EcsDiffResult, FrameTelemetry,
    FrameTelemetryParams, OverlapParams, ProjectParams, ProjectedPoint, RaycastHit, RaycastParams,
    TraceEventEntry, TraceEventsParams, TraceEventsResult, UiFactsParams, UnprojectParams,
    UnprojectResult, WorldSemanticsParams,
};
use og_probe::{ProbeRequest, RUN_OPS, Seam5Facts};
use serde_json::{Value, json};

struct MockSeam5;

impl Seam5Facts for MockSeam5 {
    fn project(
        &self,
        _world: &World,
        params: &ProjectParams,
    ) -> Result<Vec<ProjectedPoint>, String> {
        Ok(params
            .points
            .iter()
            .map(|&p| ProjectedPoint {
                world: p,
                ndc: [0.0, 0.0, 0.5],
                screen_px: [640.0, 360.0],
                camera_space: [p[0], p[1], -5.0],
                in_frustum: true,
                clip_flags: Vec::new(),
            })
            .collect())
    }

    fn unproject(
        &self,
        _world: &World,
        _params: &UnprojectParams,
    ) -> Result<UnprojectResult, String> {
        Ok(UnprojectResult {
            origin: [0.0, 0.0, 10.0],
            dir: [0.0, 0.0, -1.0],
        })
    }

    fn raycast(&self, _world: &World, _params: &RaycastParams) -> Result<Vec<RaycastHit>, String> {
        Ok(vec![RaycastHit {
            entity: "crate".into(),
            collider_index: 0,
            distance: 5.0,
            point: [5.0, 0.0, 0.0],
            normal: [-1.0, 0.0, 0.0],
            sensor: false,
            layer: 1,
        }])
    }

    fn overlap(&self, _world: &World, _params: &OverlapParams) -> Result<Vec<String>, String> {
        Ok(vec!["player".into(), "crate".into()])
    }

    fn clearance(
        &self,
        _world: &World,
        params: &ClearanceParams,
    ) -> Result<ClearanceResult, String> {
        Ok(ClearanceResult {
            entity: params.entity.clone(),
            collider_world_aabb: Some([[-0.5, 0.0, -0.5], [0.5, 1.8, 0.5]]),
            visual_mesh_world_aabb: Some([[-0.5, 0.0, -0.5], [0.5, 1.8, 0.5]]),
            ground_clearance_m: Some(0.0),
            ground_entity: Some("floor".into()),
            collider_vs_mesh_bottom_delta_m: Some(0.0),
            penetrating_contacts: Vec::new(),
        })
    }

    fn diff(&self, world: &World, params: &EcsDiffParams) -> Result<EcsDiffResult, String> {
        Ok(EcsDiffResult {
            from_tick: params.since_tick,
            to_tick: world.time().tick,
            spawned: vec!["crate".into()],
            despawned: Vec::new(),
            modified: Vec::new(),
            resources_modified: vec!["Stats".into()],
            truncated: false,
        })
    }

    fn trace_events(
        &self,
        world: &World,
        _params: &TraceEventsParams,
    ) -> Result<TraceEventsResult, String> {
        let mut events = Vec::new();
        if world.time().tick >= 5 {
            events.push(TraceEventEntry {
                tick: 5,
                seq: 0,
                event: "og.Damaged".into(),
                entity: Some("crate".into()),
                payload: json!({"amount": 25}),
            });
        }
        Ok(TraceEventsResult { events, dropped: 0 })
    }

    fn ui_facts(&self, world: &World, _params: &UiFactsParams) -> Result<Value, String> {
        Ok(json!({ "tick": world.time().tick, "elements": [], "warnings": [] }))
    }

    fn frame_telemetry(
        &self,
        world: &World,
        _params: &FrameTelemetryParams,
    ) -> Result<FrameTelemetry, String> {
        Ok(FrameTelemetry {
            tick: world.time().tick,
            width: 64,
            height: 36,
            total_pixels: 64 * 36,
            draw_calls: 12,
            triangles: 1024,
            ..Default::default()
        })
    }

    fn world_semantics(
        &self,
        _world: &World,
        _params: &WorldSemanticsParams,
    ) -> Result<Value, String> {
        Ok(json!({ "terrainId": "main", "seed": 7, "features": [] }))
    }
}

#[test]
fn query_paginates_more_than_256_entities_without_truncation() {
    let mut h = build(7, false);
    for i in 0..300 {
        let e = h.world.spawn((Transform::at(i as f32, 0.0, 0.0),)).unwrap();
        h.world.set_name(e, &format!("prop-{i:03}")).unwrap();
    }

    let mut seen = Vec::new();
    let mut cursor = Value::Null;
    loop {
        let res = h.result(
            "query",
            json!({
                "ids": ["prop-*"],
                "with": ["og.Transform"],
                "fields": ["og.Transform.position"],
                "limit": 64,
                "cursor": cursor,
            }),
        );
        assert_eq!(res["totalMatched"], json!(300));
        for row in res["rows"].as_array().unwrap() {
            seen.push(row["id"].as_str().unwrap().to_owned());
        }
        if res["nextCursor"].is_null() {
            break;
        }
        cursor = res["nextCursor"].clone();
    }
    assert_eq!(seen.len(), 300);
}

#[test]
fn seam5_rpcs_wait_until_capture_strip_and_33_op_run() {
    assert_eq!(RUN_OPS.len(), 36);
    let mut h = build(7, true);
    h.probe.set_seam5_facts(Box::new(MockSeam5));

    // Typed ProbeRequest round-trip.
    let req: ProbeRequest = serde_json::from_value(json!({
        "method": "project",
        "params": { "points": [[1.0, 2.0, 3.0]] }
    }))
    .expect("deserialize ProbeRequest::Project");
    assert_eq!(req.method_name(), "project");

    // wait_until event condition advances deterministically until tick 5.
    let waited = h.result(
        "wait_until",
        json!({
            "condition": { "event": "og.Damaged", "entity": "crate", "fieldEq": { "amount": 25 } },
            "maxTicks": 20,
            "step": 1,
        }),
    );
    assert_eq!(waited["matched"], json!(true));
    assert_eq!(waited["tick"], json!(5));
    assert_eq!(waited["ticksAdvanced"], json!(5));

    // A strip waits for each of its frames to be read back.
    let params = json!({ "everyTicks": 2, "count": 4, "cols": 2 });
    h.probe
        .set_capture(Box::new(crate::support::ReadbackCapture::default()));
    for tick in [5, 7, 9, 11] {
        assert!(h.result("capture_strip", params.clone()).is_null());
        assert_eq!(h.world.time().tick, tick);
    }
    let strip = h.result("capture_strip", params);
    assert_eq!(strip["tiles"].as_array().unwrap().len(), 4);
    assert_eq!(strip["tiles"][0]["tick"], json!(5));
    assert_eq!(strip["tiles"][3]["tick"], json!(11));

    // Probe::run supports { method, params } across Seam 5 ops and stopOnFail.
    let batch = h.result(
        "run",
        json!({
            "stopOnFail": false,
            "steps": [
                { "method": "snapshot", "params": {} },
                { "method": "project", "params": { "points": [[0.0, 0.0, 0.0]] } },
                { "method": "raycast", "params": { "origin": [0.0, 0.0, 0.0], "dir": [1.0, 0.0, 0.0], "maxDistance": 10.0 } },
                { "method": "clearance", "params": { "entity": "player" } },
                { "method": "ui_facts", "params": {} },
                { "method": "frame_telemetry", "params": {} },
                { "method": "world_semantics", "params": {} },
                { "method": "diff", "params": { "sinceTick": 0 } },
                { "method": "trace_events", "params": {} },
                { "method": "entity", "params": { "id": "missing" } },
                { "method": "get", "params": { "target": "player.Health.hp" } }
            ]
        }),
    );
    assert_eq!(batch["refused"], json!(9));
    // With stopOnFail: false, step 10 still executed after step 9 refused.
    assert_eq!(batch["results"].as_array().unwrap().len(), 10);
    assert_eq!(batch["results"][9]["value"], json!(100.0));
}

struct MockTableProbe(std::cell::RefCell<serde_json::Map<String, Value>>);

impl og_probe::TableProbe for MockTableProbe {
    fn tables(&self, _world: &World) -> Result<og_probe::protocol::TablesResult, String> {
        Ok(og_probe::protocol::TablesResult {
            tables: vec![og_probe::protocol::TableSummary {
                path: "base/items".into(),
                schema: "Item".into(),
                row_count: 1,
                rows: vec!["sword".into()],
                fields: vec![og_probe::protocol::TableFieldMeta {
                    name: "damage".into(),
                    kind: "u32".into(),
                    min: Some(1.0),
                    max: Some(999.0),
                    step: Some(1.0),
                    tunable: true,
                    unit: None,
                    variants: Vec::new(),
                    list: None,
                }],
            }],
        })
    }

    fn table_get(
        &self,
        _world: &World,
        params: &og_probe::protocol::TableGetParams,
    ) -> Result<og_probe::protocol::TableGetResult, String> {
        if params.table != "base/items" {
            return Err(format!("unknown table {}", params.table));
        }
        let val = Value::Object(self.0.borrow().clone());
        Ok(og_probe::protocol::TableGetResult {
            table: "base/items".into(),
            schema: "Item".into(),
            row: Some(og_probe::protocol::TableRowEntry {
                id: "sword".into(),
                handle: 42,
                values: val,
            }),
            rows: Vec::new(),
            next_cursor: None,
        })
    }

    fn table_patch(
        &self,
        _world: &World,
        params: &og_probe::protocol::TablePatchParams,
    ) -> Result<og_probe::protocol::TablePatchResult, String> {
        let mut map = self.0.borrow_mut();
        for (k, v) in &params.values {
            map.insert(k.clone(), v.clone());
        }
        Ok(og_probe::protocol::TablePatchResult {
            ok: true,
            table: params.table.clone(),
            row: params.row.clone(),
            handle: 42,
            values: Value::Object(map.clone()),
        })
    }
}

#[test]
fn table_probe_rpcs_list_read_and_patch() {
    let mut h = build(9, false);
    let mut init = serde_json::Map::new();
    init.insert("damage".into(), json!(12));
    h.probe
        .set_table_probe(Box::new(MockTableProbe(std::cell::RefCell::new(init))));
    let listed = h.result("tables", json!({}));
    assert_eq!(listed["tables"][0]["path"], json!("base/items"));
    let got = h.result(
        "table_get",
        json!({ "table": "base/items", "row": "sword" }),
    );
    assert_eq!(got["row"]["values"]["damage"], json!(12));
    let patched = h.result(
        "table_patch",
        json!({ "table": "base/items", "row": "sword", "values": { "damage": 25 } }),
    );
    assert_eq!(patched["ok"], json!(true));
    assert_eq!(patched["values"]["damage"], json!(25));
    let after = h.result(
        "table_get",
        json!({ "table": "base/items", "row": "sword" }),
    );
    assert_eq!(after["row"]["values"]["damage"], json!(25));
}

/// A component that draws, as og.Model's `visible` says.
#[derive(Clone, Copy, Debug, PartialEq, og_core::Reflect)]
struct Lamp {
    visible: bool,
}

/// A scene view whose renderer has drawn nothing yet.
struct NoRecord;

impl og_probe::SceneView for NoRecord {
    fn seen(&mut self, _: &World, _: &[[f32; 4]]) -> Option<og_probe::Seen> {
        None
    }
    fn pick(&mut self, _: &World, _: f32, _: f32) -> Option<og_probe::Pick> {
        None
    }
    fn drawn(&self, _: &World) -> Result<Vec<og_probe::Drawn>, String> {
        Err("no readback landed".into())
    }
}

/// Without a cull record, what draws is `no_cull` with why, never a
/// verdict; a hidden one is still `hidden`, known from its components.
#[test]
fn dump_drawn_without_a_cull_record_says_so() {
    let mut h = build(3, false);
    h.world.register::<Lamp>().unwrap();
    let lit = h.world.spawn((Lamp { visible: true },)).unwrap();
    let off = h.world.spawn((Lamp { visible: false },)).unwrap();
    h.world.set_name(lit, "lit").unwrap();
    h.world.set_name(off, "off").unwrap();
    let reason = |dump: &Value, name: &str| -> (Value, Value, Value) {
        let e = dump["entities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == json!(name))
            .unwrap_or_else(|| panic!("{name} is in the dump: {dump}"))
            .clone();
        (
            e["reason"].clone(),
            e["visible"].clone(),
            e["detail"].clone(),
        )
    };
    let dump = h.probe.dump_drawn(&h.world);
    assert_eq!(reason(&dump, "lit").0, json!("no_cull"));
    h.probe.set_scene_view(Box::new(NoRecord));
    let dump = h.probe.dump_drawn(&h.world);
    assert_eq!(
        reason(&dump, "lit"),
        (json!("no_cull"), Value::Null, json!("no readback landed"))
    );
    assert_eq!(reason(&dump, "off").0, json!("hidden"));
    assert_eq!(
        (dump["drawn"].clone(), dump["notDrawn"].clone()),
        (json!(0), json!(1))
    );
}

#[test]
fn a_wait_step_holds_the_script_until_its_expectation_and_keeps_the_spacing_after_it() {
    let crate_x = |h: &crate::support::Harness| {
        let e = h.probe.names().resolve(&h.world, "crate").unwrap();
        h.world.get::<Transform>(e).unwrap().position.x
    };
    // The player walks 2 m/s from 0: it passes 1 m half a second in.
    let mut h = build(7, false);
    let start = h.world.time().tick;
    h.probe
        .schedule(
            &h.world,
            "wait:5:entity:player:og.Transform.position.x>=0.99;teleport:crate:9,0,0;wait:0.5;teleport:crate:7,0,0",
        )
        .unwrap();
    let mut held = 0;
    while crate_x(&h) != 9.0 {
        assert!(h.player_x() < 0.99 + 2.0 / 60.0, "the step ran late");
        h.probe.step(&mut h.world).unwrap();
        held += 1;
        assert!(held < 100, "the wait never let the script on");
    }
    // The step after it ran the tick the player got there, not at its written time.
    assert!(h.player_x() >= 0.99);
    let waited = h.world.time().tick - start;
    assert!((29..=31).contains(&waited), "it waited {waited} ticks");
    // The step after a wait of 0.5 s runs 30 ticks after it.
    for _ in 0..29 {
        h.probe.step(&mut h.world).unwrap();
    }
    assert_eq!(crate_x(&h), 9.0);
    h.probe.step(&mut h.world).unwrap();
    assert_eq!(crate_x(&h), 7.0);
    // It is one passed expectation, whatever it took.
    let checked = h.probe.take_expectations();
    assert_eq!(checked.len(), 1);
    assert_eq!(checked[0].status, og_probe::Status::Pass);

    // One that runs out fails, and the script goes on at its limit.
    let start = h.world.time().tick;
    h.probe
        .schedule(
            &h.world,
            "wait:0.5:entity:player:og.Transform.position.x<0;teleport:crate:1,0,0",
        )
        .unwrap();
    for _ in 0..30 {
        h.probe.step(&mut h.world).unwrap();
    }
    assert_eq!(crate_x(&h), 7.0, "held for its 30 ticks");
    h.probe.step(&mut h.world).unwrap();
    assert_eq!(crate_x(&h), 1.0);
    assert_eq!(h.world.time().tick - start, 31);
    let checked = h.probe.take_expectations();
    assert_eq!(checked.len(), 1);
    assert_eq!(checked[0].status, og_probe::Status::Fail);

    // Its limit is the seconds written, past a minute too.
    h.probe
        .schedule(
            &h.world,
            "wait:61:entity:player:og.Transform.position.x<0;teleport:crate:3,0,0",
        )
        .unwrap();
    for _ in 0..3660 {
        h.probe.step(&mut h.world).unwrap();
    }
    assert_eq!(crate_x(&h), 1.0, "held for its 61 s");
    h.probe.step(&mut h.world).unwrap();
    assert_eq!(crate_x(&h), 3.0);
}

/// A `screenshot` step writes, beside each frame, what the frame is of; the
/// passes of one step are of one state, and the inputs' digest follows what
/// the run was given.
#[test]
fn a_screenshot_says_what_its_frame_is_of_and_its_passes_share_one_state() {
    use og_probe::Payload;
    let run = |script: &str| {
        let mut h = build(7, true);
        h.probe.schedule(&h.world, script).unwrap();
        let mut hashes = std::collections::BTreeMap::new();
        for _ in 0..12 {
            hashes.insert(h.world.time().tick, h.world.world_hash());
            h.probe.step(&mut h.world).unwrap();
        }
        let files: Vec<(String, Payload)> = h
            .probe
            .take_outputs()
            .into_iter()
            .map(|o| (o.file_name(), o.payload))
            .collect();
        (files, hashes)
    };
    let facts = |files: &[(String, Payload)], name: &str| -> Value {
        match files.iter().find(|(n, _)| n == name) {
            Some((_, Payload::Json(v))) => v.clone(),
            _ => panic!(
                "no {name} among {:?}",
                files.iter().map(|f| &f.0).collect::<Vec<_>>()
            ),
        }
    };

    let script = "key_down:ArrowLeft;wait:0.1;screenshot:shots/a.png:pass=direct+final";
    let (files, hashes) = run(script);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    // The frame as played first, whatever order the passes were named in.
    assert_eq!(
        names,
        [
            "shots/a.png",
            "shots/a.shot.json",
            "shots/a.direct.png",
            "shots/a.direct.shot.json"
        ]
    );
    let played = facts(&files, "shots/a.shot.json");
    let lit = facts(&files, "shots/a.direct.shot.json");
    assert_eq!(played["shot"], "shots/a.png");
    assert_eq!(played["pass"], "final");
    assert_eq!(lit["shot"], "shots/a.direct.png");
    assert_eq!(lit["pass"], "direct");
    let tick = played["tick"].as_u64().unwrap();
    assert_eq!(tick, 6);
    assert_eq!(played["seed"], 7);
    assert_eq!(
        (played["width"].as_u64(), played["height"].as_u64()),
        (Some(64), Some(36))
    );
    assert_eq!(played["backend"], "vulkan");
    assert!(!played["engine"].as_str().unwrap().is_empty());
    assert_eq!(played["worldHash"], format!("{:016x}", hashes[&tick]));
    for key in [
        "tick",
        "seed",
        "width",
        "height",
        "backend",
        "engine",
        "camera",
        "inputs",
        "inputHash",
        "worldHash",
    ] {
        assert_eq!(played[key], lit[key], "{key}");
    }

    // The same script again is the same inputs; another key is not, and no
    // input at all is the digest's start.
    let again = facts(&run(script).0, "shots/a.shot.json");
    assert_eq!(again, played);
    let other = facts(
        &run("key_down:ArrowRight;wait:0.1;screenshot:shots/a.png").0,
        "shots/a.shot.json",
    );
    assert_eq!(other["inputs"], played["inputs"]);
    assert_ne!(other["inputHash"], played["inputHash"]);
    let none = facts(
        &run("wait:0.1;screenshot:shots/a.png").0,
        "shots/a.shot.json",
    );
    assert_eq!(none["inputs"], 0);
    assert_eq!(none["inputHash"], "cbf29ce484222325");
    assert!(played["inputs"].as_u64().unwrap() >= 1);
}

/// A step whose arguments no world could make right refuses its script before
/// any of it runs, naming the step: found at the step's own time, it cost the
/// author the run up to there.
#[test]
fn a_step_that_can_never_work_refuses_its_script() {
    let mut h = build(7, true);
    for (step, reason) in [
        (
            "screenshot:a.png:pass=final+wireframe",
            "no pass 'wireframe' draws",
        ),
        ("screenshot:/tmp/a.png", "leaves the output directory"),
        ("dump_world:../w.json", "leaves the output directory"),
        ("dump_ui:layers:/tmp/u.json", "leaves the output directory"),
        ("get:og.Time:/tmp/t.json", "leaves the output directory"),
        ("listen:1:/tmp/a.wav", "leaves the output directory"),
    ] {
        let refused = h
            .probe
            .schedule(&h.world, &format!("key_down:ArrowLeft;{step}"))
            .unwrap_err();
        assert_eq!((refused.step, refused.text.as_str()), (2, step));
        assert!(
            refused.reason.contains(reason),
            "{step}: {}",
            refused.reason
        );
    }
    assert_eq!(h.probe.pending(), 0);
}

/// Steps run in order, each once the one before it is done: a step that
/// takes time holds the ones after it, and `on` runs beside them.
#[test]
fn each_step_waits_for_the_one_before_it_and_on_runs_beside_them() {
    let mut h = build(7, true);
    let run = |h: &mut crate::support::Harness, script: &str| -> Vec<(String, u64, bool)> {
        let start = h.world.time().tick;
        let asked = h.probe.steps(&h.world, Some(script), false);
        assert!(asked.get("refused").is_none(), "{asked}");
        let mut done = Vec::new();
        for _ in 0..600 {
            h.probe.step(&mut h.world).unwrap();
            let read = h.probe.steps(&h.world, None, false);
            for d in read["done"].as_array().unwrap() {
                done.push((
                    d["step"].as_str().unwrap().to_owned(),
                    d["tick"].as_u64().unwrap() - start,
                    d["ok"].as_bool().unwrap(),
                ));
            }
            if read["left"] == json!(0) {
                break;
            }
        }
        done
    };
    let at = |step: &str, tick: u64, ok: bool| (step.to_owned(), tick, ok);

    // Three characters take two ticks each; a wait of 1.4 ticks and one of
    // 1.2 are 2.6 together, not 1 and 1.
    assert_eq!(
        run(
            &mut h,
            "type:abc;pause;resume;wait:0.0233333;seed:1;wait:0.02;seed:2"
        ),
        [
            at("type:abc", 6, true),
            at("pause", 6, true),
            at("resume", 6, true),
            at("wait:0.0233333", 7, true),
            at("seed:1", 7, true),
            at("wait:0.02", 9, true),
            at("seed:2", 9, true),
        ]
    );

    // The player walks 2 m/s. `on` fires on the way, the steps go on.
    let x = h.player_x();
    let done = run(
        &mut h,
        &format!(
            "on:entity:player:og.Transform.position.x>={}=>seed:9;wait:1;seed:3",
            x + 0.99
        ),
    );
    assert_eq!(done.len(), 3, "{done:?}");
    assert!(done[0].0.starts_with("on:") && done[0].2);
    assert!((29..=31).contains(&done[0].1), "it fired at {}", done[0].1);
    assert_eq!(done[2], at("seed:3", 60, true));

    // One that never holds fails when the script is over.
    let done = run(
        &mut h,
        "on:entity:player:og.Transform.position.x<0=>seed:9;wait:0.1",
    );
    assert_eq!((done[1].1, done[1].2), (6, false));

    // So it does when the last step is a picture that lands a frame later.
    h.probe
        .set_capture(Box::new(crate::support::ReadbackCapture::default()));
    let done = run(
        &mut h,
        "on:entity:player:og.Transform.position.x<0=>seed:9;screenshot:a.png",
    );
    assert_eq!(done.len(), 2, "{done:?}");
    assert!(done[0].2 && !done[1].2, "{done:?}");
    h.probe.take_expectations();

    // A step that fails drops the ones after it, for the one who plays.
    let done = run(&mut h, "teleport:nobody:0,0,0;seed:4");
    assert_eq!(done, [at("teleport:nobody:0,0,0", 0, false)]);

    for (script, why) in [
        ("0.5:seed:1", "write `wait:<seconds>`"),
        ("on:state:a==1;seed:1", "no `=>`"),
        ("on:state:a==1=>wait:1", "takes more than its tick"),
        (
            "on:state:a==1=>screenshot:/tmp/a.png",
            "leaves the output directory",
        ),
        ("wait:soon", "takes seconds"),
        (
            "wait:1:region:0,0,1,1:color:#000000",
            "every tick cannot afford",
        ),
    ] {
        let asked = h.probe.steps(&h.world, Some(script), false);
        let refused = asked["refused"].as_str().unwrap_or_default();
        assert!(refused.contains(why), "{script}: {asked}");
    }
}

/// Holds ArrowRight until the player is at `to`.
#[cfg(not(feature = "publish"))]
#[derive(Clone)]
struct Walk {
    to: f32,
    held: bool,
}

#[cfg(not(feature = "publish"))]
impl og_probe::Player for Walk {
    fn tick(&mut self, world: &mut og_ecs::World) -> og_probe::Played {
        let player = og_probe::Names.resolve(world, "player").unwrap();
        let x = world.get::<crate::support::Transform>(player).unwrap();
        let there = x.position.x >= self.to;
        let failed = self.to < 0.0;
        let hold = !there && !failed;
        let input = (hold != self.held).then(|| og_probe::InjectedInput::Key {
            key: "ArrowRight".into(),
            action: if hold {
                og_input::KeyAction::Down
            } else {
                og_input::KeyAction::Up
            },
            modifiers: og_input::Modifiers::default(),
            subtick_q15: 0,
        });
        self.held = hold;
        og_probe::Played {
            input: input.into_iter().collect(),
            done: if failed {
                Some(Err("a wall is ahead".into()))
            } else {
                there.then_some(Ok(()))
            },
        }
    }
    fn copy(&self) -> Box<dyn og_probe::Player> {
        Box::new(self.clone())
    }
}

/// A step that plays holds the script until it is done, through input alone,
/// lets go of it, and one that fails says why and drops the steps after it.
#[cfg(not(feature = "publish"))]
#[test]
fn a_step_that_plays_the_game_holds_the_script_until_it_is_done() {
    let mut h = build(7, true);
    h.probe
        .register_player(
            "walk",
            og_probe::CommandDesc::default(),
            |args| {
                args.first()
                    .and_then(|a| a.parse::<f32>().ok())
                    .map(|_| ())
                    .ok_or_else(|| "write `walk:<x>`".into())
            },
            |_, args| {
                Ok(Box::new(Walk {
                    to: args[0].parse().unwrap(),
                    held: false,
                }))
            },
        )
        .unwrap();
    let play = |h: &mut crate::support::Harness, script: &str| {
        let asked = h.probe.steps(&h.world, Some(script), false);
        assert!(asked.get("refused").is_none(), "{asked}");
        let mut done = Vec::new();
        for _ in 0..600 {
            h.probe.step(&mut h.world).unwrap();
            let read = h.probe.steps(&h.world, None, false);
            for d in read["done"].as_array().unwrap() {
                let step = d["step"].as_str().unwrap().to_owned();
                done.push((step, d["ok"].as_bool().unwrap()));
            }
            if read["left"] == json!(0) {
                break;
            }
        }
        done
    };

    // Held, it goes 6 m/s, let go 2: 3 m take 30 ticks.
    let start = h.world.time().tick;
    let done = play(&mut h, "walk:3;teleport:crate:9,0,0");
    assert_eq!(
        done,
        [
            ("walk:3".to_owned(), true),
            ("teleport:crate:9,0,0".to_owned(), true)
        ]
    );
    let took = h.world.time().tick - start;
    assert!((29..=33).contains(&took), "it took {took} ticks");
    let x = h.player_x();
    for _ in 0..30 {
        h.probe.step(&mut h.world).unwrap();
    }
    assert!((h.player_x() - x - 1.0).abs() < 0.05, "the key is let go");

    let done = play(&mut h, "walk:-1;teleport:crate:1,0,0");
    assert_eq!(done, [("walk:-1".to_owned(), false)]);
    let failed = h.probe.take_expectations();
    assert!(
        format!("{failed:?}").contains("a wall is ahead"),
        "{failed:?}"
    );

    for (script, why) in [
        ("walk:far", "write `walk:<x>`"),
        ("on:state:draws>5=>walk:3", "takes more than its tick"),
    ] {
        let asked = h.probe.steps(&h.world, Some(script), false);
        let refused = asked["refused"].as_str().unwrap_or_default();
        assert!(refused.contains(why), "{script}: {asked}");
    }
}

/// A player's step and a recording give input alone, so the UI need not be
/// drawn on each of their ticks, unless a later step looks at it: that one may
/// run on the tick they end.
#[cfg(not(feature = "publish"))]
#[test]
fn a_step_that_gives_input_alone_does_not_look_at_the_ui() {
    for (script, looks) in [
        ("walk:3;expect:state:draws>5;quit", false),
        ("walk:3;expect:ui:text:Won;quit", true),
        ("replay:night.input.json;quit", false),
        ("replay:night.input.json;screenshot:end.png", true),
    ] {
        let mut h = build(7, true);
        h.probe
            .register_player(
                "walk",
                og_probe::CommandDesc::default(),
                |_| Ok(()),
                |_, _| {
                    Ok(Box::new(Walk {
                        to: 3.0,
                        held: false,
                    }))
                },
            )
            .unwrap();
        let asked = h.probe.steps(&h.world, Some(script), false);
        assert!(asked.get("refused").is_none(), "{asked}");
        assert_eq!(h.probe.looks_at_ui(&h.world), looks, "{script}");
    }
}

/// Scripts given one after another with `hold` play as the one they make up:
/// the clock stands between them, however many frames the host draws.
#[cfg(not(feature = "publish"))]
#[test]
fn scripts_given_with_hold_play_as_one() {
    let calls = [
        "key_down:ArrowRight;wait:0.0233",
        "wait:0.02;key_up:ArrowRight",
        "wait:0.5;seed:3",
    ];
    let mut whole = build(7, true);
    whole
        .probe
        .steps(&whole.world, Some(&calls.join(";")), true);
    while whole.probe.steps_left() > 0 {
        whole.probe.frame(&mut whole.world, 1).unwrap();
    }
    let (end, x) = (whole.world.time().tick, whole.player_x());

    let mut h = build(7, true);
    h.probe.steps(&h.world, None, true);
    let mut wrote = Vec::new();
    for script in calls.into_iter().chain(["dump_entity:player:p.json"]) {
        for _ in 0..5 {
            assert_eq!(
                h.probe.frame(&mut h.world, 1).unwrap(),
                0,
                "the clock stands"
            );
        }
        h.probe.steps(&h.world, Some(script), true);
        while h.probe.steps_left() > 0 {
            h.probe.frame(&mut h.world, 1).unwrap();
        }
        let read = h.probe.steps(&h.world, None, true);
        for d in read["done"].as_array().unwrap() {
            wrote.extend(d["wrote"].as_array().unwrap().iter().cloned());
        }
    }
    assert_eq!((h.world.time().tick, h.player_x()), (end, x));
    assert_eq!(wrote, [json!("p.json")]);
}
