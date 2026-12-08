//! Pure-Rust Code Mode (`oxc` TypeScript transpilation + `rquickjs` isolated sandbox +
//! persistent loopback `og-probe` WebSocket client).

pub mod probe_client;
pub mod sandbox;
pub mod transpile;

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;

pub use sandbox::{EvalReq, EvalResp, run_codemode};

pub struct EvalAction;

impl Action for EvalAction {
    type Req = EvalReq;
    type Resp = EvalResp;

    const NAME: &'static str = "eval";
    const CLI_PATH: &'static str = "eval";
    const SUMMARY: &'static str = "Execute a TypeScript/JavaScript snippet in an isolated sandbox with persistent `og.probe` & `og.*` host bindings";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "code",
        required: true,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: EvalReq) -> Result<ActionOutput<EvalResp>, OgCliError> {
        run_codemode(ctx, req, None)
    }
}
