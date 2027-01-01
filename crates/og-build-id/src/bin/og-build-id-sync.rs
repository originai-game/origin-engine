//! Syncs `packages/engine/src/build-identity.ts` from the single Rust source of truth (`og-build-id`).

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(root) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: og-build-id-sync <repository root>");
        return ExitCode::FAILURE;
    };
    if let Err(e) = og_build_id::write_ts_module(&root) {
        eprintln!("og-build-id-sync: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
