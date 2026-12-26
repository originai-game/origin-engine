//! JSON-RPC 2.0 framing without batching for `og-probe`.
//!
//! `{"jsonrpc":"2.0","id":<n|s>,"method":"<member>","params":{...}}` →
//! `{"jsonrpc":"2.0","id":..,"result":<value>}` or
//! `{"jsonrpc":"2.0","id":..,"error":{"code":<int>,"message":<string>}}`.
//!
//! Every request deserializes into the strongly typed [`ProbeRequest`] enum.
//! Under `--features publish`, only the 7 player-facing methods are compiled
//! (`hello`, `tick`, `state`, `pick`, `entity`, `input`, `capture`); every other
//! method returns `-32601` (`METHOD_NOT_FOUND`).

use crate::input::InjectedInput;
use crate::probe::{
    MAX_CAPTURE_EDGE, MAX_SWEEP_VALUES, PLAYTEST_MAX_TICKS, Probe, SweepDesc, served_members,
};
use crate::protocol::{CaptureParams, ProbeRequest};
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
    pub(crate) fn invalid(message: impl Into<String>) -> RpcError {
        RpcError {
            code: INVALID_PARAMS,
            message: message.into(),
        }
    }

    pub(crate) fn internal(message: impl Into<String>) -> RpcError {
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

fn validate_size(width: Option<u32>, height: Option<u32>) -> Result<(u32, u32), RpcError> {
    let w = width.unwrap_or(0);
    let h = height.unwrap_or(0);
    if w > MAX_CAPTURE_EDGE || h > MAX_CAPTURE_EDGE {
        return Err(RpcError::invalid(
            "width and height must be integers in [0, 4096]",
        ));
    }
    match (w, h) {
        (0, 0) => Ok((0, 0)),
        (w, h) if w > 0 && h > 0 => Ok((w, h)),
        _ => Err(RpcError::invalid("width and height go together")),
    }
}

fn validate_fit(fit: Option<u32>) -> Result<u32, RpcError> {
    let f = fit.unwrap_or(crate::frame::MODEL_LONG_SIDE);
    if f > MAX_CAPTURE_EDGE {
        return Err(RpcError::invalid("fit must be an integer in [0, 4096]"));
    }
    Ok(f)
}

fn validate_region(r: &crate::protocol::ScreenRegion) -> Result<[f32; 4], RpcError> {
    if r.x.is_finite()
        && r.y.is_finite()
        && r.width.is_finite()
        && r.height.is_finite()
        && r.width > 0.0
        && r.height > 0.0
    {
        Ok([r.x, r.y, r.width, r.height])
    } else {
        Err(RpcError::invalid(
            "region must be { x, y, width, height } in CSS px, width and height above 0",
        ))
    }
}

fn or_null<T: Into<Value>>(value: Option<T>) -> Value {
    value.map_or(Value::Null, Into::into)
}

#[cfg(not(feature = "publish"))]
fn viewpoints(raw: &[Value]) -> Result<Vec<crate::Viewpoint>, RpcError> {
    let bad = || {
        RpcError::invalid(format!(
            "views must be 1 to {} of {{ position, target, up?, fov?, height?, near?, far?, hideUi?: boolean }}, vectors [x, y, z]",
            crate::MAX_CAPTURE_VIEWS
        ))
    };
    if raw.is_empty() || raw.len() > crate::MAX_CAPTURE_VIEWS {
        return Err(bad());
    }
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
    raw.iter()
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
                hide_ui: match v.get("hideUi") {
                    None => false,
                    Some(value) => value.as_bool().ok_or_else(bad)?,
                },
            })
        })
        .collect()
}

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
    /// The transport-free entry: one JSON-RPC text frame in, one out.
    pub fn call(&mut self, world: &mut World, frame: &str) -> String {
        match parse(frame) {
            Ok(call) => self.answer(world, &call),
            Err(error) => error,
        }
    }

    /// Answer a parsed call with its complete frame.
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

    /// One member by name with JSON params, parsed into [`ProbeRequest`] and dispatched.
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
        let req = ProbeRequest::from_method_params(method, p.clone()).map_err(RpcError::invalid)?;
        self.dispatch_request(world, req)
    }

    /// Executes a strongly typed [`ProbeRequest`] directly.
    pub fn dispatch_request(
        &mut self,
        world: &mut World,
        request: ProbeRequest,
    ) -> Result<Value, RpcError> {
        #[cfg(not(feature = "publish"))]
        let method = request.method_name();
        #[cfg(not(feature = "publish"))]
        let internal =
            |err: og_core::Error| RpcError::internal(format!("{method}: {}", err.reason()));
        #[cfg(not(feature = "publish"))]
        fn to_json_val<T: serde::Serialize>(method: &str, v: T) -> Result<Value, RpcError> {
            serde_json::to_value(v).map_err(|e| RpcError::internal(format!("{method}: {e}")))
        }

        Ok(match request {
            ProbeRequest::Hello(params) => {
                if params.host_build_id != og_core::build_identity::host_build() {
                    return Err(RpcError::invalid(
                        "probe peers use different host builds; hello.hostBuildId must match the exact HOST_BUILD_ID",
                    ));
                }
                if let Some(ref sim) = params.sim_abi_id
                    && sim != og_core::build_identity::sim_abi()
                {
                    return Err(RpcError::invalid(
                        "probe peers use different simulation ABIs; hello.simAbiId must match SIM_ABI_ID",
                    ));
                }
                self.hello(world)
            }
            ProbeRequest::Tick {} => json!(self.tick(world)),
            ProbeRequest::State {} => self.state(world),
            ProbeRequest::Pick(p) => {
                if !p.x.is_finite() || !p.y.is_finite() {
                    return Err(RpcError::invalid("x and y must be finite numbers"));
                }
                or_null(self.pick(world, p.x, p.y))
            }
            ProbeRequest::Entity(p) => or_null(self.entity(world, &p.id)),
            ProbeRequest::Input(p) => {
                let at = crate::probe::stamp_of(&p.event);
                json!(
                    InjectedInput::from_json(&p.event)
                        .is_some_and(|e| self.input_at(world, &e, at))
                )
            }
            ProbeRequest::Capture(p) => self.handle_capture(world, p)?,

            // ── Development-only methods (compiled out in `publish`) ────────
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Pause {} => json!(self.pause()),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Resume {} => json!(self.resume()),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Advance(p) => {
                if p.steps > PLAYTEST_MAX_TICKS {
                    return Err(RpcError::invalid(format!(
                        "steps must be an integer in [0, {PLAYTEST_MAX_TICKS}]"
                    )));
                }
                json!(self.advance(world, p.steps).map_err(internal)?)
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Accepted {} => json!(self.accepted()),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Run(p) => self.run_program(world, &p).map_err(internal)?,
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Read(p) => match p.target {
                Some(target) => self.get_target(world, &target),
                None => json!({"tick": self.tick(world), "state": self.state(world)}),
            },
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Set(p) => self.set_target(world, &p.target, &p.value),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Patch(p) => json!(self.patch(world, &p.id, &p.parameter, &p.value)),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Get(p) => self.get_target(world, &p.target),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Bounds(p) => or_null(self.bounds(world, &p.id)),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Expect(p) => match self.expect(world, &p.what) {
                Ok(r) => r.to_json(),
                Err(reason) => return Err(RpcError::invalid(reason)),
            },
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Expectations {} => expectations_json(&self.take_expectations()),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Assertions(p) => {
                let mut a = self.checks.assertions.borrow_mut();
                if p.take { a.take() } else { a.report() }
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::AssertionEvents {} => self.checks.assertions.borrow_mut().take_events(),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Logs(p) => self.logs(p.take),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Describe(p) => self.describe_with(
                world,
                crate::Joints::parse(p.joints.as_deref()).map_err(RpcError::invalid)?,
            ),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Marks(p) => {
                let (width, height) = validate_size(p.width, p.height)?;
                let max = p.max.unwrap_or(64);
                if max > 999 {
                    return Err(RpcError::invalid("max must be an integer in [0, 999]"));
                }
                or_null(self.marks(
                    world,
                    crate::probe::MarksDesc {
                        width,
                        height,
                        fit: validate_fit(p.fit)?,
                        ui: p.ui.unwrap_or(true),
                        entities: p.entities.unwrap_or(true),
                        max: max as usize,
                    },
                ))
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Visible(p) => or_null(self.visible(world, &p.id)),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::PickUi(p) => {
                if !p.x.is_finite() || !p.y.is_finite() {
                    return Err(RpcError::invalid("x and y must be finite numbers"));
                }
                or_null(self.pick_ui(world, p.x, p.y))
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Ui(p) => self.ui(world, p.within.as_deref()),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::UiAct(p) => {
                let act = crate::probe::UiAct::from_params(&p).map_err(RpcError::invalid)?;
                self.ui_act(world, &act)
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Listen(p) => {
                let secs = p.seconds.unwrap_or(1.0);
                if !secs.is_finite() || !(0.0..=2.0).contains(&secs) {
                    return Err(RpcError::invalid("seconds must be a number from 0 to 2"));
                }
                or_null(self.listen(world, secs))
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Memory {} => or_null(self.memory(world)),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Commands(p) => or_null(self.commands(world, &p.script)),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Steps(p) => self.steps(world, p.script.as_deref()),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Reload(p) => or_null(
                self.reload_with(world, p.preserve_fields)
                    .map_err(RpcError::invalid)?,
            ),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::CaptureViews(p) => {
                let views = viewpoints(&p.views)?;
                let (width, height) = validate_size(p.width, p.height)?;
                or_null(self.capture_views(world, &views, (width, height), validate_fit(p.fit)?))
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Sweep(p) => {
                if p.values.is_empty() || p.values.len() > MAX_SWEEP_VALUES {
                    return Err(RpcError::invalid(format!(
                        "values must be an array of 1 to {MAX_SWEEP_VALUES} values"
                    )));
                }
                if p.steps > PLAYTEST_MAX_TICKS {
                    return Err(RpcError::invalid(format!(
                        "steps must be an integer in [0, {PLAYTEST_MAX_TICKS}]"
                    )));
                }
                let (width, height) = validate_size(p.width, p.height)?;
                let desc = SweepDesc {
                    id: p.id,
                    parameter: p.parameter,
                    values: p.values,
                    steps: p.steps,
                    width,
                    height,
                };
                or_null(self.sweep(world, &desc).map_err(internal)?)
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Snapshot(_) => self.snapshot(world),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Restore(p) => json!(self.restore(world, &p.id)),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Timeline(_) => self.timeline(world),
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Dump(p) => {
                // Uniformly forward `id` followed by `args` to all dump handlers.
                let mut call_args: Vec<String> = Vec::new();
                if let Some(id) = p.id.filter(|s| !s.is_empty()) {
                    call_args.push(id);
                }
                call_args.extend(p.args);
                if p.what == "entity" && call_args.is_empty() {
                    return Err(RpcError::invalid("dump 'entity' requires `id`"));
                }
                let result = self
                    .dump_named(world, &p.what, &call_args)
                    .map_err(RpcError::invalid)?;
                if let (Some(path), Some(data)) = (p.path.as_ref(), result.as_ref()) {
                    let out_path =
                        crate::probe::output_path_checked(Some(path)).map_err(RpcError::invalid)?;
                    if let Some(p_str) = out_path {
                        self.out.emit(
                            world.time().elapsed(),
                            crate::Output {
                                tick: world.time().tick,
                                action: format!("dump_{}", p.what),
                                path: Some(p_str),
                                payload: crate::Payload::Json(data.clone()),
                            },
                        );
                    }
                }
                or_null(result)
            }

            // ── 13 Seam 5 read-only fact primitives ─────────────────────────
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Project(p) => {
                to_json_val(method, self.project(world, &p).map_err(RpcError::invalid)?)?
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Unproject(p) => to_json_val(
                method,
                self.unproject(world, &p).map_err(RpcError::invalid)?,
            )?,
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Raycast(p) => {
                to_json_val(method, self.raycast(world, &p).map_err(RpcError::invalid)?)?
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Overlap(p) => {
                to_json_val(method, self.overlap(world, &p).map_err(RpcError::invalid)?)?
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Query(p) => to_json_val(method, self.query(world, &p))?,
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Diff(p) => {
                to_json_val(method, self.diff(world, &p).map_err(RpcError::invalid)?)?
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::TraceEvents(p) => to_json_val(
                method,
                self.trace_events(world, &p).map_err(RpcError::invalid)?,
            )?,
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Clearance(p) => to_json_val(
                method,
                self.clearance(world, &p).map_err(RpcError::invalid)?,
            )?,
            #[cfg(not(feature = "publish"))]
            ProbeRequest::CaptureStrip(p) => {
                match self.capture_strip(world, &p).map_err(internal)? {
                    Some(res) => to_json_val(method, res)?,
                    None => Value::Null,
                }
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::UiFacts(p) => self.ui_facts(world, &p).map_err(RpcError::invalid)?,
            #[cfg(not(feature = "publish"))]
            ProbeRequest::FrameTelemetry(p) => to_json_val(
                method,
                self.frame_telemetry(world, &p).map_err(RpcError::invalid)?,
            )?,
            #[cfg(not(feature = "publish"))]
            ProbeRequest::WorldSemantics(p) => {
                self.world_semantics(world, &p).map_err(RpcError::invalid)?
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::WaitUntil(p) => {
                to_json_val(method, self.wait_until(world, &p).map_err(internal)?)?
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::Tables {} => {
                to_json_val(method, self.tables(world).map_err(RpcError::invalid)?)?
            }
            #[cfg(not(feature = "publish"))]
            ProbeRequest::TableGet(p) => to_json_val(
                method,
                self.table_get(world, &p).map_err(RpcError::invalid)?,
            )?,
            #[cfg(not(feature = "publish"))]
            ProbeRequest::TablePatch(p) => to_json_val(
                method,
                self.table_patch(world, &p).map_err(RpcError::invalid)?,
            )?,
        })
    }

    fn handle_capture(&mut self, world: &World, p: CaptureParams) -> Result<Value, RpcError> {
        let (width, height) = validate_size(p.width, p.height)?;
        let fit = validate_fit(p.fit)?;
        let region = match p.region.as_ref() {
            None => None,
            Some(r) => Some(validate_region(r)?),
        };
        #[cfg(not(feature = "publish"))]
        let captured = if p.debug_view.is_active() {
            self.capture_with_debug(world, width, height, fit, region, p.debug_view)
        } else {
            self.capture(world, width, height, fit, region)
        };
        #[cfg(feature = "publish")]
        let captured = self.capture(world, width, height, fit, region);
        if captured.is_none()
            && let Some(why) = self.host.capture.as_ref().and_then(|c| c.capture_error())
        {
            return Err(RpcError::internal(why));
        }
        Ok(or_null(captured))
    }
}
