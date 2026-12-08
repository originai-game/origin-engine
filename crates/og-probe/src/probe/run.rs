//! Batch execution (`Probe::run`) supporting all 33 core operations with
//! `stopOnFail` in a single round-trip.
//!
//! Entire module is compiled out under `--features publish`.

#![cfg(not(feature = "publish"))]

use super::*;
use crate::protocol::RunProgramParams;

/// All 33 operations supported by [`Probe::run_program`].
pub const RUN_OPS: &[&str] = &[
    "pause",
    "resume",
    "advance",
    "input",
    "wait_until",
    "snapshot",
    "restore",
    "set",
    "patch",
    "get",
    "read",
    "pick",
    "entity",
    "expect",
    "describe",
    "marks",
    "visible",
    "ui",
    "ui_act",
    "ui_facts",
    "dump",
    "query",
    "diff",
    "trace_events",
    "raycast",
    "project",
    "clearance",
    "capture",
    "capture_views",
    "capture_strip",
    "frame_telemetry",
    "world_semantics",
    "listen",
    "tables",
    "table_get",
    "table_patch",
];

impl Probe {
    /// Executes a batch program of operations with configurable `stop_on_fail`.
    ///
    /// Each step accepts either `{ "method": "<op>", "params": { ... } }` or
    /// `{ "op": "<op>", ...fields }`.
    pub fn run_program(
        &mut self,
        world: &mut World,
        params: &RunProgramParams,
    ) -> og_core::Result<Value> {
        let mut results = Vec::new();
        if params.steps.len() > PROBE_PROGRAM_MAX_OPERATIONS {
            return Ok(json!({
                "results": results,
                "refused": 0,
                "tick": self.tick(world),
            }));
        }

        // Pre-watch any `expect:event:<Name>` predicates in the batch.
        let watched: Vec<String> = params
            .steps
            .iter()
            .filter_map(|step| {
                let (op, body) = split_step(step)?;
                if op != "expect" {
                    return None;
                }
                body.get("what")
                    .and_then(Value::as_str)
                    .and_then(|w| w.strip_prefix("event:"))
                    .map(|w| w.split(':').next().unwrap_or("").to_owned())
            })
            .collect();
        self.checks.watch_events(watched.iter().map(String::as_str));

        let mut refused: Option<usize> = None;

        for (index, step) in params.steps.iter().enumerate() {
            let Some((op, body)) = split_step(step) else {
                if refused.is_none() {
                    refused = Some(index);
                }
                if params.stop_on_fail {
                    return Ok(json!({
                        "results": results,
                        "refused": index,
                        "tick": self.tick(world),
                    }));
                }
                results.push(
                    json!({"ok": false, "error": "step must have a string `method` or `op`"}),
                );
                continue;
            };

            if !RUN_OPS.contains(&op) {
                if refused.is_none() {
                    refused = Some(index);
                }
                if params.stop_on_fail {
                    return Ok(json!({
                        "results": results,
                        "refused": index,
                        "tick": self.tick(world),
                    }));
                }
                results.push(json!({"ok": false, "error": format!("unsupported run op '{op}'")}));
                continue;
            }

            let step_outcome = self.exec_run_op(world, op, &body)?;
            match step_outcome {
                StepOutcome::Ok(val) => results.push(val),
                StepOutcome::Refused(val) => {
                    if refused.is_none() {
                        refused = Some(index);
                    }
                    if let Some(v) = val {
                        results.push(v);
                    }
                    if params.stop_on_fail {
                        return Ok(json!({
                            "results": results,
                            "refused": index,
                            "tick": self.tick(world),
                        }));
                    }
                }
            }
        }

        Ok(json!({
            "results": results,
            "refused": refused,
            "tick": self.tick(world),
        }))
    }

    /// Convenience entry passing a raw slice of steps with `stop_on_fail = true`.
    pub fn run(&mut self, world: &mut World, program: &[Value]) -> og_core::Result<Value> {
        self.run_program(
            world,
            &RunProgramParams {
                steps: program.to_vec(),
                stop_on_fail: true,
            },
        )
    }

    fn exec_run_op(
        &mut self,
        world: &mut World,
        op: &str,
        body: &Value,
    ) -> og_core::Result<StepOutcome> {
        match op {
            "read" => {
                if let Some(target) = body.get("target").and_then(Value::as_str) {
                    let v = self.get_target(world, target);
                    return Ok(if v["ok"] == json!(true) {
                        StepOutcome::Ok(v)
                    } else {
                        StepOutcome::Refused(Some(v))
                    });
                }
                Ok(StepOutcome::Ok(
                    json!({"tick": self.tick(world), "state": self.state(world)}),
                ))
            }
            "advance" => match body
                .get("steps")
                .and_then(Value::as_u64)
                .filter(|s| (1..=PLAYTEST_MAX_TICKS).contains(s))
            {
                Some(steps) => Ok(StepOutcome::Ok(json!(self.advance(world, steps)?))),
                None => Ok(StepOutcome::Refused(None)),
            },
            "input" => {
                let accepted = body.get("event").is_some_and(|v| {
                    InjectedInput::from_json(v)
                        .is_some_and(|e| self.input_at(world, &e, stamp_of(v)))
                });
                if accepted {
                    Ok(StepOutcome::Ok(json!(true)))
                } else {
                    Ok(StepOutcome::Refused(None))
                }
            }
            "ui_act" => {
                let answer = match UiAct::from_json(body) {
                    Ok(act) => self.ui_act(world, &act),
                    Err(error) => json!({"ok": false, "error": error, "candidates": []}),
                };
                if answer["ok"] == json!(true) {
                    Ok(StepOutcome::Ok(answer))
                } else {
                    Ok(StepOutcome::Refused(Some(answer)))
                }
            }
            "entity" => match body
                .get("id")
                .and_then(Value::as_str)
                .and_then(|id| self.entity(world, id))
            {
                Some(map) => Ok(StepOutcome::Ok(Value::Object(map))),
                None => Ok(StepOutcome::Refused(None)),
            },
            "expect" => match body
                .get("what")
                .and_then(Value::as_str)
                .and_then(|what| self.expect(world, what).ok())
            {
                Some(r) => Ok(StepOutcome::Ok(r.to_json())),
                None => Ok(StepOutcome::Refused(None)),
            },
            "set" => {
                let target = match body.get("target").and_then(Value::as_str) {
                    Some(t) => t.to_owned(),
                    None => return Ok(StepOutcome::Refused(None)),
                };
                let Some(val) = body.get("value") else {
                    return Ok(StepOutcome::Refused(None));
                };
                let res = self.set_target(world, &target, val);
                if res["ok"] == json!(true) {
                    Ok(StepOutcome::Ok(res))
                } else {
                    Ok(StepOutcome::Refused(Some(res)))
                }
            }
            "get" => {
                let Some(target) = body.get("target").and_then(Value::as_str) else {
                    return Ok(StepOutcome::Refused(None));
                };
                let res = self.get_target(world, target);
                if res["ok"] == json!(true) {
                    Ok(StepOutcome::Ok(res))
                } else {
                    Ok(StepOutcome::Refused(Some(res)))
                }
            }
            _ => match self.invoke(world, op, body) {
                Ok(Value::Bool(false)) => Ok(StepOutcome::Refused(None)),
                Ok(val) => {
                    if op == "wait_until" && val.get("matched") == Some(&Value::Bool(false)) {
                        Ok(StepOutcome::Refused(Some(val)))
                    } else {
                        Ok(StepOutcome::Ok(val))
                    }
                }
                Err(err) => {
                    if err.code == crate::rpc::INTERNAL_ERROR {
                        Err(Error::new(ErrorKind::Invalid, err.message))
                    } else {
                        Ok(StepOutcome::Refused(None))
                    }
                }
            },
        }
    }
}

enum StepOutcome {
    Ok(Value),
    Refused(Option<Value>),
}

fn split_step(step: &Value) -> Option<(&str, Value)> {
    let obj = step.as_object()?;
    if let Some(method) = obj.get("method").and_then(Value::as_str) {
        let params = obj
            .get("params")
            .cloned()
            .filter(|v| !v.is_null())
            .unwrap_or_else(|| Value::Object(Map::new()));
        return Some((method, params));
    }
    if let Some(op) = obj.get("op").and_then(Value::as_str) {
        let mut params = obj.clone();
        params.remove("op");
        return Some((op, Value::Object(params)));
    }
    None
}
