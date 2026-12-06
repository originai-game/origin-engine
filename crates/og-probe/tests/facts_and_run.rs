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
    assert_eq!(RUN_OPS.len(), 33);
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

    // capture_strip produces a grid PNG with tick-stamped tiles.
    let strip = h.result(
        "capture_strip",
        json!({ "everyTicks": 2, "count": 4, "cols": 2 }),
    );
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
