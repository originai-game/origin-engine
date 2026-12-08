//! Model inspection, preview, processing and baking commands. Every
//! result is the kernel's; these modules only read inputs, call the
//! kernel and write its outputs.
//!
//! Entry: [`source::load`] reads a [`Source`]: a model program
//! (`og_shape::model::program`) or a mesh file (glb, gltf, obj, fbx), through
//! a [`Files`] that does the I/O (plain files for the command line, a
//! confined workspace for the server). Each command is one module:
//!
//! - [`build`]: the built model's parts and joints.
//! - [`measure`]: measures as JSON, with no thresholds.
//! - [`preview`]: the CPU turntable as one PNG.
//! - [`export`]: GLB, OBJ or STL.
//! - [`repair`], [`decimate`], [`unwrap`]: the mesh tools on a mesh file.
//! - [`place`]: a mesh file turned, sized and moved to a base pivot.
//! - [`process`]: the chain import → repair → decimate → unwrap →
//!   measure → export under a triangle budget, or a prop folder.
//! - [`bake`]: base colour projected from concept images onto the UVs.
//!
//! Reports are JSON with keys in a fixed order ([`report`]); errors are
//! [`Failure`] values. [`args`] reads the command line.

use std::process::ExitCode;

pub mod actions;
pub mod args;
pub mod axes;
pub mod bake;
pub mod build;
pub mod collide;
pub mod compare;
pub mod decimate;
pub mod export;
pub mod issues;
pub mod measure;
pub mod place;
pub mod preview;
pub mod process;
pub mod repair;
pub mod report;
pub mod rig;
pub mod source;
pub mod thin;
pub mod transfer;
pub mod unwrap;
pub mod views;

pub use source::{Files, Input};

/// Why a command did not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The command was asked wrongly (a missing or unknown option).
    Usage(String),
    /// The command ran and failed: the kernel's error, or an I/O error.
    Failed(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Usage(w) | Failure::Failed(w) => f.write_str(w),
        }
    }
}

impl std::error::Error for Failure {}

/// A kernel error as a failure.
pub fn failed(e: impl std::fmt::Display) -> Failure {
    Failure::Failed(e.to_string())
}

/// Execute a model operation in-process with optional filesystem confinement
/// (`ctx.confine_root`), structured JSON output, and explicit PNG image paths.
pub fn run_typed(
    ctx: &crate::action::ProjectCtx,
    argv: &[String],
    image_pointers: &[&str],
    operation: fn(&args::Args) -> Result<String, Failure>,
) -> Result<crate::action::ActionOutput<serde_json::Value>, crate::output_error::OgCliError> {
    use crate::output_error::OgCliError;
    let args = args::Args::new(argv);
    let result = match &ctx.confine_root {
        Some(root) => source::with_confined_root(root, || operation(&args)),
        None => operation(&args),
    };
    let out = match result {
        Ok(text) => text,
        Err(Failure::Usage(why)) => return Err(OgCliError::new("CLI_INVALID_ARGS", why)),
        Err(Failure::Failed(why)) => return Err(OgCliError::new("CLI_MODEL_ERROR", why)),
    };
    let parsed: serde_json::Value = if out.trim().is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_str(&out).unwrap_or_else(|_| serde_json::json!({ "value": out.clone() }))
    };
    let data = crate::action::subprocess::stamp_ok(parsed, true);
    let mut base_dirs = Vec::new();
    if let Some(root) = &ctx.root {
        base_dirs.push(root.clone());
    }
    if !base_dirs.contains(&ctx.caller_cwd) {
        base_dirs.push(ctx.caller_cwd.clone());
    }
    let images = crate::action::registry::extract_image_paths(&data, image_pointers, &base_dirs);
    Ok(crate::action::ActionOutput::new(data)
        .with_human(out)
        .with_images(images))
}

/// Temporary adapter for remaining model `LegacySpec`s until Phase B3.4.
pub fn execute(argv: &[&str], operation: fn(&args::Args) -> Result<String, Failure>) -> ExitCode {
    let owned: Vec<String> = argv.iter().map(|a| a.to_string()).collect();
    let result = operation(&args::Args::new(&owned));
    let json = argv.contains(&"--json");
    match result {
        Err(Failure::Usage(why)) if json => {
            println!("{}", serde_json::json!({ "error": why }));
            ExitCode::from(2)
        }
        Err(Failure::Failed(why)) if json => {
            println!("{}", serde_json::json!({ "error": why }));
            ExitCode::from(1)
        }
        Ok(out) => {
            if !out.is_empty() {
                println!("{out}");
            }
            ExitCode::SUCCESS
        }
        Err(Failure::Usage(why)) => {
            eprintln!("og: {why}; use og <command> --help");
            ExitCode::from(2)
        }
        Err(Failure::Failed(why)) => {
            eprintln!("og: {why}");
            ExitCode::from(1)
        }
    }
}
