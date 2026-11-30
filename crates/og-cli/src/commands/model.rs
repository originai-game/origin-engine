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

pub mod args;
pub mod axes;
pub mod bake;
pub mod build;
pub mod collide;
pub mod compare;
pub mod compress;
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

/// Adapt a registered operation to CLI reporting, without redispatching a
/// private command name. The registry chooses the operation exactly once.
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
