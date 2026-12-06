//! The `og` tool: one command contract for the shell and MCP.
mod commands;
use commands::*;
mod api_lookup;
mod author_types;
mod bundle_cache;
mod contact_sheet;
mod device;
mod keyframes;
mod module_state;
mod output;
mod output_error;
mod project;
mod publish;
mod relay;
mod spec;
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
    if matches!(args.as_slice(), ["--version"] | ["-V"] | ["version"]) {
        let version = project::own_version();
        println!("og {version} (origin-engine {version})");
        return ExitCode::SUCCESS;
    }
    if let Some(at) = args.iter().position(|a| matches!(*a, "--help" | "-h")) {
        if let Some(help) = spec::help(&args[..at]) {
            print!("{help}");
            return ExitCode::SUCCESS;
        }
        eprintln!("og: unknown command; use og --help");
        return ExitCode::from(2);
    }
    if args.is_empty() || args == ["help"] {
        print!("{}", spec::help(&[]).expect("command tree"));
        return if args.is_empty() {
            ExitCode::from(2)
        } else {
            ExitCode::SUCCESS
        };
    }
    // MCP already owns its JSON-RPC stream. Its calls capture individual
    // commands, never the server loop or the protocol's stdout itself.
    if args.first() == Some(&"mcp") {
        return spec::dispatch(
            &args
                .iter()
                .copied()
                .filter(|a| *a != "--json")
                .collect::<Vec<_>>(),
        );
    }
    if args.contains(&"--json") {
        match output::stream(|| spec::dispatch(&args)) {
            Ok(result) => {
                let code = result.code;
                for event in result.events {
                    println!("{event}");
                }
                eprint!("{}", result.stderr);
                code
            }
            Err(error) => {
                let err = output::OgCliError::new("CLI_TRANSPORT_ERROR", error).to_value();
                println!("{}", serde_json::json!({"ok":false,"error":err}));
                ExitCode::FAILURE
            }
        }
    } else {
        spec::dispatch(&args)
    }
}

pub(crate) fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join(og_idl::IDL_PATH).is_dir())
        .map(Path::to_path_buf)
}
