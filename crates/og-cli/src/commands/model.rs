//! Model inspection, preview, processing and baking commands. Every
//! result is the kernel's; these modules only read inputs, call the
//! kernel and write its outputs.
//!
//! Entry: [`source::load_mesh`] reads a GLB or glTF mesh file through
//! a [`Files`] that does the I/O (plain files for the command line, a
//! confined workspace for the server). Each command is one module:
//!
//! - [`measure`]: measures as JSON, with no thresholds.
//! - [`preview`]: engine-rendered views and UV layouts.
//! - [`export`]: GLB or OBJ.
//! - [`repair`], [`decimate`], [`unwrap`]: the mesh tools on a mesh file.
//! - [`place`]: a mesh file turned, sized and moved to a base pivot.
//! - [`process`]: the chain import → repair → decimate → unwrap →
//!   measure → export under a triangle budget, or a prop folder.
//! - [`bake`]: base colour projected from concept images onto the UVs.
//!
//! Reports are JSON with keys in a fixed order ([`report`]); errors are
//! [`Failure`] values. [`actions`] owns the typed requests.

// The mesh pipeline and each standalone operation expose the same flat
// fields. Share their conversion without changing either request schema.
macro_rules! mesh_options {
    ($standalone:ty, $method:item) => {
        impl $standalone {
            $method
        }
        impl super::actions::ProcessMeshReq {
            $method
        }
    };
}

pub mod actions;
pub mod axes;
pub mod bake;
pub mod collide;
pub mod compare;
pub mod decimate;
pub mod export;
mod face;
pub mod measure;
pub mod place;
pub mod preview;
pub mod process;
pub mod repair;
pub mod report;
mod round_trip;
pub mod source;
pub mod thin;
pub mod unwrap;
pub mod views;

pub use source::Files;

/// Why a command did not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The command was asked wrongly (a missing or unknown option).
    Usage(String),
    /// The command ran and failed: the kernel's error, or an I/O error.
    Failed(String),
    /// A missing hardware renderer is not a defect in the model.
    NoAdapter(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Usage(w) | Failure::Failed(w) | Failure::NoAdapter(w) => f.write_str(w),
        }
    }
}

impl std::error::Error for Failure {}

/// A kernel error as a failure.
pub fn failed(e: impl std::fmt::Display) -> Failure {
    Failure::Failed(e.to_string())
}

fn import(
    unit_mm: Option<f64>,
    z_up: bool,
    up: Option<&str>,
    front: Option<&str>,
) -> Result<og_shape_tools::Import, Failure> {
    use og_shape_tools::{Axis, Import};
    fn axis(what: &str, v: &str) -> Result<Axis, Failure> {
        Axis::parse(v).ok_or_else(|| {
            Failure::Usage(format!(
                "{what}: {v:?} is not an axis: +x, -x, +y, -y, +z or -z"
            ))
        })
    }
    Ok(Import {
        unit_mm: unit_mm.unwrap_or_default(),
        z_up,
        up: up.map(|v| axis("--up", v)).transpose()?,
        front: front.map(|v| axis("--front", v)).transpose()?,
    })
}

/// Execute a model operation in-process with optional filesystem confinement
/// (`ctx.confine_root`), structured JSON output, and explicit PNG image paths.
pub(super) fn execute(
    ctx: &crate::action::ProjectCtx,
    image_pointers: &[&str],
    operation: impl FnOnce() -> Result<String, Failure>,
) -> Result<crate::action::ActionOutput<serde_json::Value>, crate::output_error::OgCliError> {
    use crate::output_error::OgCliError;
    let result = match &ctx.confine_root {
        Some(root) => source::with_confined_root(root, operation),
        None => operation(),
    };
    let out = match result {
        Ok(text) => text,
        Err(Failure::Usage(why)) => return Err(OgCliError::new("CLI_INVALID_ARGS", why)),
        Err(Failure::Failed(why)) => return Err(OgCliError::new("CLI_MODEL_ERROR", why)),
        Err(Failure::NoAdapter(why)) => return Err(OgCliError::new("CLI_MODEL_ERROR", why)
            .with_context(serde_json::json!({"reason":"noGpuAdapter", "engineVersion":crate::project::own_version()}))),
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
