//! The `og` tool: one typed Action kernel for CLI, Code Mode, and MCP.
mod action;
mod api_lookup;
mod author_types;
mod bundle_cache;
mod codemode;
mod commands;
use commands::*;
mod contact_sheet;
mod device;
mod keyframes;
mod module_state;
mod output_error;
mod project;
mod publish;
mod relay;
mod style_check;
mod trace;
mod ui_components;
mod ui_data;
mod ui_lengths;
mod ui_slots;
mod ui_styles;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    og_build_id::init();
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    action::cli::main_dispatch(&args)
}

pub(crate) fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join(og_idl::IDL_PATH).is_dir())
        .map(Path::to_path_buf)
}
