//! Syncs `packages/engine/src/build-identity.ts` from the single Rust source of truth (`og-build-id`).

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .to_path_buf()
        });
    if let Err(e) = og_build_id::write_ts_module(&root) {
        eprintln!("og-build-id-sync: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
