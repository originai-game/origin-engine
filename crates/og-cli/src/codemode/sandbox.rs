//! Isolated `rquickjs` sandbox for pure-Rust Code Mode (`og eval` & MCP `execute`).
//!
//! Enforces strict memory (64 MiB), stack (2 MiB), and wall-clock timeout
//! (default 30s, max 120s) limits while exposing the synchronous `og` host SDK
//! backed by [`probe::ProbeClient`] and [`crate::action::dispatch`].
//!
//! Async scripts and `export default async () => ...` are fully supported:
//! QuickJS pending jobs are drained and returned Promises are awaited/unwrapped
//! (with rejections surfacing as `CODEMODE_RUNTIME_ERROR`).

use crate::action::dispatch::{
    dispatch_action_json, dispatch_api_search, dispatch_inspect, dispatch_verify,
};
use crate::action::{ActionOutput, ProjectCtx};
use crate::codemode::transpile::ts_to_js;
use crate::commands::probe::{self, ProbeClient};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use rquickjs::{CatchResultExt, Context, Exception, Function, Module, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MEMORY_LIMIT_BYTES: usize = 64 * 1024 * 1024;
const STACK_LIMIT_BYTES: usize = 2 * 1024 * 1024;
const DEFAULT_TIMEOUT_MS: u64 = 30_000;
const MIN_TIMEOUT_MS: u64 = 100;
const MAX_TIMEOUT_MS: u64 = 120_000;
const MAX_LOG_LINES: usize = 256;
const MAX_LOG_BYTES: usize = 32 * 1024;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvalReq {
    /// TypeScript or JavaScript program (script body or `export default ...`).
    pub code: String,
    /// Execution timeout in milliseconds (default 30000, range 100..=120000).
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    /// Default probe port for `og.probe.*` (default 47800 or `$OG_PROBE_PORT`).
    #[serde(default)]
    pub port: Option<u16>,
    /// Permit `og.apply(...)` writes from inside this sandbox (default false).
    #[serde(default)]
    pub allow_write: bool,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvalResp {
    pub ok: bool,
    pub value: Value,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub logs: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    pub elapsed_ms: u64,
}

struct HostState {
    ctx: ProjectCtx,
    probe: ProbeClient,
    allow_write: bool,
    confine_root: Option<PathBuf>,
    logs: Vec<String>,
    log_bytes: usize,
    images: Vec<PathBuf>,
}

impl HostState {
    fn push_log(&mut self, line: String) {
        if self.logs.len() >= MAX_LOG_LINES || self.log_bytes + line.len() > MAX_LOG_BYTES {
            return;
        }
        self.log_bytes += line.len();
        self.logs.push(line);
    }

    fn push_image(&mut self, path: PathBuf) {
        if !self.images.contains(&path) {
            self.images.push(path);
        }
    }

    fn sub_ctx(&self) -> ProjectCtx {
        let mut sub = self.ctx.clone();
        sub.json = true;
        sub.fields = None;
        sub.stream_to_stdout = false;
        sub.event_sink = None;
        sub
    }

    fn collect_output(&mut self, out: ActionOutput<Value>) -> Value {
        for img in out.images {
            self.push_image(img);
        }
        out.data
    }

    fn validate_image_path(&self, raw: &str) -> Result<PathBuf, String> {
        if raw.contains('\0') || raw.contains('\\') {
            return Err("invalid image path".into());
        }
        let mut bases = Vec::new();
        if let Some(root) = self.ctx.root.as_ref() {
            bases.push(root.clone());
        }
        if !bases.contains(&self.ctx.caller_cwd) {
            bases.push(self.ctx.caller_cwd.clone());
        }
        for base in &bases {
            let candidate = if Path::new(raw).is_absolute() {
                PathBuf::from(raw)
            } else {
                base.join(raw)
            };
            if let (Ok(canon_base), Ok(canon_path)) =
                (base.canonicalize(), candidate.canonicalize())
                && canon_path.starts_with(&canon_base)
                && canon_path.is_file()
            {
                return Ok(canon_path);
            }
        }
        Err(format!(
            "image path `{raw}` must be an existing file under project root or caller cwd"
        ))
    }

    fn dispatch(&mut self, op: &str, args: Value) -> Result<Value, String> {
        let sub_ctx = self.sub_ctx();
        let confine = self.confine_root.as_deref();
        match op {
            "probe" => {
                let method = args
                    .get("method")
                    .and_then(Value::as_str)
                    .ok_or("probe call requires string `method`")?;
                let params = args.get("params").cloned().unwrap_or_else(|| json!({}));
                let port = args
                    .get("port")
                    .and_then(Value::as_u64)
                    .and_then(|p| u16::try_from(p).ok());
                self.probe.call(method, params, port)
            }
            "game.start" | "game.status" | "game.logs" | "game.stop" => {
                let out =
                    dispatch_action_json(op, &sub_ctx, args, confine).map_err(|e| e.message)?;
                Ok(self.collect_output(out))
            }
            "apply" => {
                if !self.allow_write {
                    return Err(
                        "SANDBOX_WRITE_DISABLED: `og.apply` requires allowWrite=true (pass `--allow-write` or `allowWrite: true`)"
                            .into(),
                    );
                }
                let out = dispatch_action_json("apply", &sub_ctx, args, confine)
                    .map_err(|e| e.message)?;
                Ok(self.collect_output(out))
            }
            "inspect" => {
                let target = args
                    .get("target")
                    .and_then(Value::as_str)
                    .ok_or("inspect requires string `target`")?;
                let inner = args.get("args").cloned().unwrap_or_else(|| json!({}));
                let out =
                    dispatch_inspect(&sub_ctx, target, inner, confine).map_err(|e| e.message)?;
                Ok(self.collect_output(out))
            }
            "verify" => {
                let mode = args
                    .get("mode")
                    .and_then(Value::as_str)
                    .ok_or("verify requires string `mode`")?;
                let inner = args.get("args").cloned().unwrap_or_else(|| json!({}));
                let out = dispatch_verify(&sub_ctx, mode, inner, confine, false)
                    .map_err(|e| e.message)?;
                Ok(self.collect_output(out))
            }
            "experiment" => {
                let out = dispatch_action_json("experiment", &sub_ctx, args, confine)
                    .map_err(|e| e.message)?;
                Ok(self.collect_output(out))
            }
            "search" => {
                let map = args.as_object().ok_or("search requires an object")?;
                if map.contains_key("scope") {
                    return Err(
                        "`og.search` searches API docs only; use `og.schema(op?, { dts?, filter? })` for schemas and TypeScript declarations"
                            .into(),
                    );
                }
                let out = dispatch_api_search(&sub_ctx, map, confine).map_err(|e| e.message)?;
                Ok(self.collect_output(out))
            }
            "schema" => {
                let out = dispatch_action_json("schema", &sub_ctx, args, confine)
                    .map_err(|e| e.message)?;
                Ok(self.collect_output(out))
            }
            "attachImage" => {
                let raw = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or("attachImage requires string `path`")?;
                let canon = self.validate_image_path(raw)?;
                self.push_image(canon.clone());
                Ok(json!({ "attached": canon.to_string_lossy() }))
            }
            other => Err(format!("unknown host op `{other}`")),
        }
    }
}

/// Run a TypeScript/JavaScript snippet inside the isolated `rquickjs` sandbox.
pub fn run_codemode(
    ctx: &ProjectCtx,
    req: EvalReq,
    confine_root: Option<PathBuf>,
) -> Result<ActionOutput<EvalResp>, OgCliError> {
    let started = Instant::now();
    let transpiled =
        ts_to_js(&req.code).map_err(|e| OgCliError::new("CODEMODE_TRANSPILE_ERROR", e))?;

    let timeout_ms = req
        .timeout_ms
        .unwrap_or(DEFAULT_TIMEOUT_MS)
        .clamp(MIN_TIMEOUT_MS, MAX_TIMEOUT_MS);
    let port = req.port.unwrap_or_else(|| {
        std::env::var("OG_PROBE_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(probe::DEFAULT_PORT)
    });

    let rt = Runtime::new().map_err(|e| OgCliError::new("CODEMODE_INIT_ERROR", e.to_string()))?;
    rt.set_memory_limit(MEMORY_LIMIT_BYTES);
    rt.set_max_stack_size(STACK_LIMIT_BYTES);

    let timed_out = Arc::new(AtomicBool::new(false));
    let timed_out_flag = Arc::clone(&timed_out);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    rt.set_interrupt_handler(Some(Box::new(move || {
        if Instant::now() >= deadline {
            timed_out_flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    })));

    let js_ctx =
        Context::full(&rt).map_err(|e| OgCliError::new("CODEMODE_INIT_ERROR", e.to_string()))?;

    let host = Rc::new(RefCell::new(HostState {
        ctx: ctx.clone(),
        probe: ProbeClient::new(port, Duration::from_millis(timeout_ms), ctx.root.clone()),
        allow_write: req.allow_write,
        confine_root,
        logs: Vec::new(),
        log_bytes: 0,
        images: Vec::new(),
    }));

    let eval_result: Result<Value, String> = js_ctx.with(|qctx| {
        let host_call = Rc::clone(&host);
        let call_fn = Function::new(
            qctx.clone(),
            move |qctx: rquickjs::Ctx<'_>, op: String, raw_json: String| -> rquickjs::Result<String> {
                let parsed: Value = serde_json::from_str(&raw_json).map_err(|e| {
                    Exception::throw_message(&qctx, &format!("host call JSON error: {e}"))
                })?;
                let res = host_call.borrow_mut().dispatch(&op, parsed);
                match res {
                    Ok(val) => Ok(val.to_string()),
                    Err(msg) => Err(Exception::throw_message(&qctx, &msg)),
                }
            },
        )
        .map_err(|e| e.to_string())?;
        qctx.globals()
            .set("__og_host_call", call_fn)
            .map_err(|e| e.to_string())?;

        let host_log = Rc::clone(&host);
        let log_fn = Function::new(qctx.clone(), move |line: String| {
            host_log.borrow_mut().push_log(line);
        })
        .map_err(|e| e.to_string())?;
        qctx.globals()
            .set("__og_host_log", log_fn)
            .map_err(|e| e.to_string())?;

        qctx.eval::<(), _>(BOOTSTRAP_JS)
            .catch(&qctx)
            .map_err(format_caught)?;

        let mut result_val: rquickjs::Value<'_> = if transpiled.is_module {
            let module = Module::declare(qctx.clone(), "codemode.js", transpiled.js.as_str())
                .catch(&qctx)
                .map_err(format_caught)?;
            let (evaluated, mod_promise) = module.eval().catch(&qctx).map_err(format_caught)?;
            mod_promise
                .finish::<()>()
                .catch(&qctx)
                .map_err(format_caught)?;
            if transpiled.has_default_export {
                let exported: rquickjs::Value<'_> = evaluated
                    .get("default")
                    .catch(&qctx)
                    .map_err(format_caught)?;
                if let Some(func) = exported.as_function() {
                    func.call::<(), rquickjs::Value<'_>>(())
                        .catch(&qctx)
                        .map_err(format_caught)?
                } else {
                    exported
                }
            } else {
                rquickjs::Value::new_undefined(qctx.clone())
            }
        } else {
            qctx.eval(transpiled.js.as_str())
                .catch(&qctx)
                .map_err(format_caught)?
        };

        // Unwrap Promises returned by `async () => ...` or async expressions, draining microtasks.
        while let Some(promise) = result_val.as_promise().cloned() {
            result_val = promise
                .finish::<rquickjs::Value<'_>>()
                .catch(&qctx)
                .map_err(format_caught)?;
        }
        while qctx.execute_pending_job() {}

        qctx.globals()
            .set("__og_eval_out", result_val)
            .map_err(|e| e.to_string())?;
        let serialized: String = qctx
            .eval("JSON.stringify(globalThis.__og_eval_out === undefined ? null : globalThis.__og_eval_out)")
            .catch(&qctx)
            .map_err(format_caught)?;
        serde_json::from_str(&serialized).map_err(|e| format!("non-JSON result: {e}"))
    });

    let elapsed_ms = started.elapsed().as_millis() as u64;
    if timed_out.load(Ordering::Relaxed) {
        return Err(OgCliError::new(
            "CODEMODE_TIMEOUT",
            format!("Code Mode execution exceeded timeout of {timeout_ms}ms"),
        ));
    }

    let value = match eval_result {
        Ok(v) => v,
        Err(msg) => {
            let code = if msg.contains("out of memory") || msg.contains("memory limit") {
                "CODEMODE_OOM"
            } else if msg.contains("SANDBOX_WRITE_DISABLED") {
                "SANDBOX_WRITE_DISABLED"
            } else {
                "CODEMODE_RUNTIME_ERROR"
            };
            return Err(OgCliError::new(code, msg));
        }
    };

    let mut state = host.borrow_mut();
    let probe_images = state.probe.take_images();
    for p in probe_images {
        state.push_image(p);
    }
    let images = std::mem::take(&mut state.images);
    let image_strings: Vec<String> = images
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let logs = std::mem::take(&mut state.logs);
    drop(state);

    let resp = EvalResp {
        ok: true,
        value,
        logs,
        images: image_strings,
        elapsed_ms,
    };
    Ok(ActionOutput::new(resp).with_images(images))
}

fn format_caught(err: rquickjs::CaughtError<'_>) -> String {
    match err {
        rquickjs::CaughtError::Exception(ex) => {
            let msg = ex.message().unwrap_or_default();
            let stack = ex.stack().unwrap_or_default();
            if stack.is_empty() {
                msg
            } else {
                format!("{msg}\n{stack}")
            }
        }
        rquickjs::CaughtError::Value(v) => format!("{v:?}"),
        rquickjs::CaughtError::Error(e) => e.to_string(),
    }
}

const BOOTSTRAP_JS: &str = r#"
(function () {
  function fmt(args) {
    return args.map(function (a) {
      if (typeof a === "string") return a;
      try { return JSON.stringify(a); } catch (_) { return String(a); }
    }).join(" ");
  }
  globalThis.console = {
    log: function () { __og_host_log(fmt(Array.prototype.slice.call(arguments))); },
    warn: function () { __og_host_log("[warn] " + fmt(Array.prototype.slice.call(arguments))); },
    error: function () { __og_host_log("[error] " + fmt(Array.prototype.slice.call(arguments))); }
  };
  function invoke(op, payload) {
    return JSON.parse(__og_host_call(op, JSON.stringify(payload === undefined ? {} : payload)));
  }
  function toSnake(name) {
    return name.replace(/[A-Z]/g, function (c) { return "_" + c.toLowerCase(); });
  }
  const probeBase = {
    call: function (method, params, port) {
      return invoke("probe", { method: method, params: params || {}, port: port });
    }
  };
  const probeProxy = new Proxy(probeBase, {
    get: function (target, prop) {
      if (prop in target) return target[prop];
      if (typeof prop !== "string") return undefined;
      const method = toSnake(prop);
      return function (params, port) {
        var payload = { method: method, params: params || {} };
        if (port !== undefined) payload.port = port;
        return invoke("probe", payload);
      };
    }
  });
  globalThis.og = Object.freeze({
    probe: probeProxy,
    game: Object.freeze({
      start: function (opts) { return invoke("game.start", opts || {}); },
      status: function (opts) { return invoke("game.status", opts || {}); },
      logs: function (opts) { return invoke("game.logs", opts || {}); },
      stop: function (opts) { return invoke("game.stop", opts || {}); }
    }),
    apply: function (req) { return invoke("apply", req || {}); },
    inspect: function (target, args) { return invoke("inspect", { target: target, args: args || {} }); },
    verify: function (mode, args) { return invoke("verify", { mode: mode, args: args || {} }); },
    experiment: function (req) { return invoke("experiment", req || {}); },
    search: function (query, opts) {
      var payload = Object.assign({}, opts || {});
      if (typeof query === "string") payload.query = query;
      else if (query && typeof query === "object") Object.assign(payload, query);
      return invoke("search", payload);
    },
    schema: function (op, opts) {
      var payload = Object.assign({}, opts || {});
      if (typeof op === "string") payload.op = op;
      else if (op && typeof op === "object") Object.assign(payload, op);
      return invoke("schema", payload);
    },
    attachImage: function (path) { return invoke("attachImage", { path: path }); }
  });
})();
"#;
