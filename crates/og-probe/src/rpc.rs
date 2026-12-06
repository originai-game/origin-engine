//! JSON-RPC 2.0 framing without batching (`engine/docs/probe-wire.md`):
//!
//! `{"jsonrpc":"2.0","id":<n|s>,"method":"<member>","params":{...}}` →
//! `{"jsonrpc":"2.0","id":..,"result":<value>}` or
//! `{"jsonrpc":"2.0","id":..,"error":{"code":<int>,"message":<string>}}`.
//!
//! A refusal is `result: false` or `null`, exactly as in-page; `error` is only
//! for a malformed call (`-32700`, `-32600`, `-32602`), an unknown method
//! (`-32601`, also every member a `publish` build drops), or a fault inside
//! the world (`-32603`: a system that failed, a panic).

use crate::input::InjectedInput;
use crate::probe::{
    MAX_CAPTURE_EDGE, MAX_SWEEP_VALUES, PLAYTEST_MAX_TICKS, Probe, SweepDesc, served_members,
};
use og_ecs::World;
use serde_json::{Map, Value, json};

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL_ERROR: i64 = -32603;

/// A parsed call: the id to answer with, the member and its params.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub id: Value,
    pub method: String,
    pub params: Value,
}

/// Why a call has no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

impl RpcError {
    fn invalid(message: impl Into<String>) -> RpcError {
        RpcError {
            code: INVALID_PARAMS,
            message: message.into(),
        }
    }

    fn internal(message: impl Into<String>) -> RpcError {
        RpcError {
            code: INTERNAL_ERROR,
            message: message.into(),
        }
    }
}

/// The result frame.
pub fn result_frame(id: &Value, value: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": value}).to_string()
}

/// The error frame.
pub fn error_frame(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

/// Parse one text frame. `Err` is the complete error frame to send back.
pub fn parse(text: &str) -> Result<Call, String> {
    let value: Value = serde_json::from_str(text)
        .map_err(|_| error_frame(&Value::Null, PARSE_ERROR, "parse error"))?;
    if value.is_array() {
        return Err(error_frame(
            &Value::Null,
            INVALID_REQUEST,
            "batching is not supported",
        ));
    }
    let Some(object) = value.as_object() else {
        return Err(error_frame(
            &Value::Null,
            INVALID_REQUEST,
            "a call is a JSON object",
        ));
    };
    let id = match object.get("id") {
        Some(id @ (Value::Number(_) | Value::String(_))) => id.clone(),
        _ => {
            return Err(error_frame(
                &Value::Null,
                INVALID_REQUEST,
                "a numeric or string id is required (notifications are not served)",
            ));
        }
    };
    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(error_frame(&id, INVALID_REQUEST, "jsonrpc must be \"2.0\""));
    }
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        return Err(error_frame(&id, INVALID_REQUEST, "method must be a string"));
    };
    let params = match object.get("params") {
        None | Some(Value::Null) => Value::Object(Map::new()),
        Some(p @ Value::Object(_)) => p.clone(),
        Some(_) => return Err(error_frame(&id, INVALID_PARAMS, "params must be an object")),
    };
    Ok(Call {
        id,
        method: method.to_owned(),
        params,
    })
}

fn string<'a>(params: &'a Value, key: &str) -> Result<&'a str, RpcError> {
    params
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::invalid(format!("{key} must be a string")))
}

/// Validate the fixed-step count for a probe advance.
pub fn steps(params: &Value) -> Result<u64, RpcError> {
    params
        .get("steps")
        .and_then(Value::as_u64)
        .filter(|s| *s <= PLAYTEST_MAX_TICKS)
        .ok_or_else(|| {
            RpcError::invalid(format!(
                "steps must be an integer in [0, {PLAYTEST_MAX_TICKS}]"
            ))
        })
}

/// `width`/`height`: absent, null or 0 is the render target's; otherwise
/// both, each in [1, 4096].
fn size(params: &Value) -> Result<(u32, u32), RpcError> {
    let edge = |key: &str| -> Result<u32, RpcError> {
        match params.get(key) {
            None | Some(Value::Null) => Ok(0),
            Some(v) => v
                .as_u64()
                .filter(|n| *n <= u64::from(MAX_CAPTURE_EDGE))
                .map(|n| n as u32)
                .ok_or_else(|| RpcError::invalid("width and height must be integers in [0, 4096]")),
        }
    };
    match (edge("width")?, edge("height")?) {
        (0, 0) => Ok((0, 0)),
        (w, h) if w > 0 && h > 0 => Ok((w, h)),
        _ => Err(RpcError::invalid("width and height go together")),
    }
}

/// `fit`: the long side a capture is fitted to, CAPTURE_FIT when absent.
fn fit(params: &Value) -> Result<u32, RpcError> {
    match params.get("fit") {
        None | Some(Value::Null) => Ok(crate::frame::MODEL_LONG_SIDE),
        Some(v) => v
            .as_u64()
            .filter(|n| *n <= u64::from(MAX_CAPTURE_EDGE))
            .map(|n| n as u32)
            .ok_or_else(|| RpcError::invalid("fit must be an integer in [0, 4096]")),
    }
}

/// A `{ x, y, width, height }` box of the play surface with a positive size.
fn screen_box(v: &Value) -> Result<[f32; 4], RpcError> {
    let n = |k: &str| v.get(k).and_then(Value::as_f64).filter(|n| n.is_finite());
    match (n("x"), n("y"), n("width"), n("height")) {
        (Some(x), Some(y), Some(w), Some(h)) if w > 0.0 && h > 0.0 => {
            Ok([x as f32, y as f32, w as f32, h as f32])
        }
        _ => Err(RpcError::invalid(
            "region must be { x, y, width, height } in CSS px, width and height above 0",
        )),
    }
}

fn or_null<T: Into<Value>>(value: Option<T>) -> Value {
    value.map_or(Value::Null, Into::into)
}

fn coordinate(params: &Value, key: &str) -> Option<f32> {
    params
        .get(key)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && v.abs() <= f64::from(f32::MAX))
        .map(|v| v as f32)
}

/// `capture_views`' viewpoints: 1 to MAX_CAPTURE_VIEWS of `{position,
/// target, up?, fov?, height?, near?, far?}`, vectors as `[x, y, z]` or
/// `{x, y, z}`.
#[cfg(not(feature = "publish"))]
fn viewpoints(p: &Value) -> Result<Vec<crate::Viewpoint>, RpcError> {
    let bad = || {
        RpcError::invalid(format!(
            "views must be 1 to {} of {{ position, target, up?, fov?, height?, near?, far? }}, vectors [x, y, z]",
            crate::MAX_CAPTURE_VIEWS
        ))
    };
    let views = p
        .get("views")
        .and_then(Value::as_array)
        .filter(|v| !v.is_empty() && v.len() <= crate::MAX_CAPTURE_VIEWS)
        .ok_or_else(bad)?;
    let num = |v: Option<&Value>| {
        v.and_then(Value::as_f64)
            .filter(|n| n.is_finite())
            .map(|n| n as f32)
    };
    let vec3 = |v: Option<&Value>| -> Option<[f32; 3]> {
        match v? {
            Value::Array(a) if a.len() == 3 => {
                Some([num(a.first())?, num(a.get(1))?, num(a.get(2))?])
            }
            o @ Value::Object(_) => Some([num(o.get("x"))?, num(o.get("y"))?, num(o.get("z"))?]),
            _ => None,
        }
    };
    let optional = |v: &Value, k: &str| -> Result<Option<f32>, RpcError> {
        match v.get(k) {
            None | Some(Value::Null) => Ok(None),
            some => num(some).filter(|n| *n > 0.0).map(Some).ok_or_else(bad),
        }
    };
    views
        .iter()
        .map(|v| {
            let position = vec3(v.get("position")).ok_or_else(bad)?;
            let target = vec3(v.get("target")).ok_or_else(bad)?;
            let up = match v.get("up") {
                None | Some(Value::Null) => [0.0, 1.0, 0.0],
                some => vec3(some).ok_or_else(bad)?,
            };
            let fov = optional(v, "fov")?.unwrap_or(50.0);
            if position == target || fov >= 180.0 {
                return Err(bad());
            }
            Ok(crate::Viewpoint {
                position,
                target,
                up,
                fov,
                height: optional(v, "height")?,
                near: optional(v, "near")?,
                far: optional(v, "far")?,
            })
        })
        .collect()
}

/// `sweep`'s parameters.
#[cfg(not(feature = "publish"))]
fn sweep_desc(p: &Value) -> Result<SweepDesc, RpcError> {
    let values = p
        .get("values")
        .and_then(Value::as_array)
        .filter(|v| !v.is_empty() && v.len() <= MAX_SWEEP_VALUES)
        .ok_or_else(|| {
            RpcError::invalid(format!(
                "values must be an array of 1 to {MAX_SWEEP_VALUES} values"
            ))
        })?;
    let (width, height) = size(p)?;
    Ok(SweepDesc {
        id: string(p, "id")?.to_owned(),
        parameter: string(p, "parameter")?.to_owned(),
        values: values.clone(),
        steps: steps(p)?,
        width,
        height,
    })
}

/// `marks`' parameters.
#[cfg(not(feature = "publish"))]
fn marks_desc(p: &Value) -> Result<crate::probe::MarksDesc, RpcError> {
    let (width, height) = size(p)?;
    let flag = |k: &str| p.get(k).and_then(Value::as_bool).unwrap_or(true);
    let max = match p.get("max") {
        None | Some(Value::Null) => 64,
        Some(v) => v
            .as_u64()
            .filter(|n| *n <= 999)
            .ok_or_else(|| RpcError::invalid("max must be an integer in [0, 999]"))?
            as usize,
    };
    Ok(crate::probe::MarksDesc {
        width,
        height,
        fit: fit(p)?,
        ui: flag("ui"),
        entities: flag("entities"),
        max,
    })
}

/// `dump`'s parameters: what to dump, optional entity/target `id`, and optional
/// extra positional `args` forwarded to registered subsystem `dump_<what>`
/// handlers (such as `dump_ai` and `dump_nav`).
#[cfg(not(feature = "publish"))]
fn dump_target(p: &Value) -> Result<(&str, Vec<String>), RpcError> {
    let what = string(p, "what")?;
    let mut args = Vec::new();
    if what == "entity" {
        args.push(string(p, "id")?.to_owned());
    } else if let Some(v) = p.get("id").filter(|v| !v.is_null()) {
        let id = v
            .as_str()
            .ok_or_else(|| RpcError::invalid("id must be a string"))?;
        if !id.is_empty() {
            args.push(id.to_owned());
        }
    }
    if let Some(v) = p.get("args").filter(|v| !v.is_null()) {
        let list = v
            .as_array()
            .ok_or_else(|| RpcError::invalid("args must be an array of strings"))?;
        for item in list {
            let s = item
                .as_str()
                .ok_or_else(|| RpcError::invalid("args entries must be strings"))?;
            args.push(s.to_owned());
        }
    }
    Ok((what, args))
}

/// `listen`'s seconds: 0 to 2, 1 when absent.
#[cfg(not(feature = "publish"))]
fn listen_seconds(p: &Value) -> Result<f32, RpcError> {
    Ok(match p.get("seconds") {
        None | Some(Value::Null) => 1.0,
        Some(v) => v
            .as_f64()
            .filter(|s| s.is_finite() && (0.0..=2.0).contains(s))
            .ok_or_else(|| RpcError::invalid("seconds must be a number from 0 to 2"))?
            as f32,
    })
}

/// `expectations`' answer: the results taken, counted by status.
#[cfg(not(feature = "publish"))]
fn expectations_json(taken: &[crate::expect::ExpectResult]) -> Value {
    let failed = taken
        .iter()
        .filter(|r| r.status == crate::expect::Status::Fail)
        .count();
    let passed = taken
        .iter()
        .filter(|r| r.status == crate::expect::Status::Pass)
        .count();
    json!({
        "passed": passed,
        "failed": failed,
        "unchecked": taken.len() - passed - failed,
        "results": taken.iter().map(|r| r.to_json()).collect::<Vec<_>>(),
    })
}

impl Probe {
    /// The transport-free entry: one JSON-RPC text frame in, one out. The web
    /// host drives it from its request ring; the WebSocket server from its
    /// queue. Never call it while a system runs.
    pub fn call(&mut self, world: &mut World, frame: &str) -> String {
        match parse(frame) {
            Ok(call) => self.answer(world, &call),
            Err(error) => error,
        }
    }

    /// Answer a parsed call with its complete frame. A fault inside the world
    /// still answers (`-32603`), so a caller never waits forever.
    pub fn answer(&mut self, world: &mut World, call: &Call) -> String {
        let answered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.invoke(world, &call.method, &call.params)
        }));
        match answered {
            Ok(Ok(value)) => result_frame(&call.id, value),
            Ok(Err(err)) => error_frame(&call.id, err.code, &err.message),
            Err(panic) => {
                let detail = panic
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| panic.downcast_ref::<&str>().copied())
                    .unwrap_or("unknown fault");
                error_frame(
                    &call.id,
                    INTERNAL_ERROR,
                    &format!("{} failed: {detail}", call.method),
                )
            }
        }
    }

    /// One member by name with JSON params, as the wire carries it.
    pub fn invoke(
        &mut self,
        world: &mut World,
        method: &str,
        p: &Value,
    ) -> Result<Value, RpcError> {
        if !served_members().contains(&method) {
            return Err(RpcError {
                code: METHOD_NOT_FOUND,
                message: format!("method not found: {method}"),
            });
        }
        // A publish build compiles only the player-facing members' arms
        // (served_members refuses the rest above), so the others' code is
        // not in the module.
        #[cfg(not(feature = "publish"))]
        let internal =
            |err: og_core::Error| RpcError::internal(format!("{method}: {}", err.reason()));
        Ok(match method {
            "hello" => {
                if p["engineBuild"].as_str() != Some(og_core::build_identity::engine()) {
                    return Err(RpcError::invalid(
                        "probe peers use different engine builds; hello.engineBuild must match the exact engine build",
                    ));
                }
                self.hello(world)
            }
            "tick" => json!(self.tick(world)),
            "state" => self.state(world),
            #[cfg(not(feature = "publish"))]
            "advance" => json!(self.advance(world, steps(p)?).map_err(internal)?),
            #[cfg(not(feature = "publish"))]
            "pause" => json!(self.pause()),
            #[cfg(not(feature = "publish"))]
            "resume" => json!(self.resume()),
            #[cfg(not(feature = "publish"))]
            "accepted" => json!(self.accepted()),
            "input" => {
                let event = p
                    .get("event")
                    .ok_or_else(|| RpcError::invalid("event is required"))?;
                let at = crate::probe::stamp_of(event);
                json!(InjectedInput::from_json(event).is_some_and(|e| self.input_at(world, &e, at)))
            }
            "pick" => match (coordinate(p, "x"), coordinate(p, "y")) {
                (Some(x), Some(y)) => or_null(self.pick(world, x, y)),
                _ => return Err(RpcError::invalid("x and y must be finite numbers")),
            },
            #[cfg(not(feature = "publish"))]
            "pick_ui" => match (coordinate(p, "x"), coordinate(p, "y")) {
                (Some(x), Some(y)) => or_null(self.pick_ui(world, x, y)),
                _ => return Err(RpcError::invalid("x and y must be finite numbers")),
            },
            #[cfg(not(feature = "publish"))]
            "ui" => self.ui(world, p.get("within").and_then(Value::as_str)),
            #[cfg(not(feature = "publish"))]
            "ui_act" => {
                let act = crate::probe::UiAct::from_json(p).map_err(RpcError::invalid)?;
                self.ui_act(world, &act)
            }
            "entity" => or_null(self.entity(world, string(p, "id")?)),
            #[cfg(not(feature = "publish"))]
            "bounds" => or_null(self.bounds(world, string(p, "id")?)),
            #[cfg(not(feature = "publish"))]
            "patch" => {
                let id = string(p, "id")?.to_owned();
                let parameter = string(p, "parameter")?.to_owned();
                let value = p
                    .get("value")
                    .ok_or_else(|| RpcError::invalid("value is required"))?;
                json!(self.patch(world, &id, &parameter, value))
            }
            #[cfg(not(feature = "publish"))]
            "run" => {
                let program = p
                    .get("program")
                    .and_then(Value::as_array)
                    .ok_or_else(|| RpcError::invalid("program must be an array"))?;
                self.run(world, program).map_err(internal)?
            }
            "capture" => {
                let (width, height) = size(p)?;
                let region = match p.get("region") {
                    None | Some(Value::Null) => None,
                    Some(r) => Some(screen_box(r)?),
                };
                let captured = self.capture(world, width, height, fit(p)?, region);
                if captured.is_none()
                    && let Some(why) = self.host.capture.as_ref().and_then(|c| c.capture_error())
                {
                    return Err(RpcError::internal(why));
                }
                or_null(captured)
            }
            #[cfg(not(feature = "publish"))]
            "capture_views" => {
                let views = viewpoints(p)?;
                or_null(self.capture_views(world, &views, size(p)?, fit(p)?))
            }
            #[cfg(not(feature = "publish"))]
            "marks" => or_null(self.marks(world, marks_desc(p)?)),
            #[cfg(not(feature = "publish"))]
            "timeline" => self.timeline(world),
            #[cfg(not(feature = "publish"))]
            "sweep" => or_null(self.sweep(world, &sweep_desc(p)?).map_err(internal)?),
            #[cfg(not(feature = "publish"))]
            "reload" => or_null(self.reload(world)),
            #[cfg(not(feature = "publish"))]
            "snapshot" => self.snapshot(world),
            #[cfg(not(feature = "publish"))]
            "restore" => json!(self.restore(world, string(p, "id")?)),
            #[cfg(not(feature = "publish"))]
            "dump" => {
                let (what, args) = dump_target(p)?;
                or_null(
                    self.dump_named(world, what, &args)
                        .map_err(RpcError::invalid)?,
                )
            }
            #[cfg(not(feature = "publish"))]
            "visible" => or_null(self.visible(world, string(p, "id")?)),
            #[cfg(not(feature = "publish"))]
            "commands" => or_null(self.commands(world, string(p, "script")?)),
            #[cfg(not(feature = "publish"))]
            "listen" => or_null(self.listen(world, listen_seconds(p)?)),
            #[cfg(not(feature = "publish"))]
            "memory" => or_null(self.memory(world)),
            #[cfg(not(feature = "publish"))]
            "describe" => {
                let joints = p.get("joints").and_then(Value::as_str);
                self.describe_with(
                    world,
                    crate::Joints::parse(joints).map_err(RpcError::invalid)?,
                )
            }
            #[cfg(not(feature = "publish"))]
            "expect" => match self.expect(world, string(p, "what")?) {
                Ok(r) => r.to_json(),
                Err(reason) => return Err(RpcError::invalid(reason)),
            },
            #[cfg(not(feature = "publish"))]
            "expectations" => expectations_json(&self.take_expectations()),
            #[cfg(not(feature = "publish"))]
            "assertions" => {
                let take = p.get("take").and_then(Value::as_bool).unwrap_or(false);
                let mut a = self.checks.assertions.borrow_mut();
                if take { a.take() } else { a.report() }
            }
            #[cfg(not(feature = "publish"))]
            "observe" => {
                let records: Option<Vec<String>> =
                    p.get("records").and_then(Value::as_array).map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    });
                let types = p.get("types").and_then(Value::as_bool).unwrap_or(false);
                self.observe(world, records.as_deref(), types)
            }
            #[cfg(not(feature = "publish"))]
            "assertion_events" => self.checks.assertions.borrow_mut().take_events(),
            #[cfg(not(feature = "publish"))]
            "logs" => {
                let take = p.get("take").and_then(Value::as_bool).unwrap_or(false);
                self.logs(take)
            }
            #[cfg(not(feature = "publish"))]
            "set" => {
                let target = string(p, "target")?.to_owned();
                let value = p
                    .get("value")
                    .ok_or_else(|| RpcError::invalid("value is required"))?;
                self.set_target(world, &target, value)
            }
            #[cfg(not(feature = "publish"))]
            "get" => {
                let target = string(p, "target")?;
                self.get_target(world, target)
            }
            _ => unreachable!("served_members lists only implemented members"),
        })
    }
}
