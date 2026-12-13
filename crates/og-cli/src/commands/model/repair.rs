//! `shape repair <mesh> [-o out]`: the file's parts joined and repaired
//! (`og_shape_tools::repair`), as JSON: what each step changed and the
//! measures after. With `-o`, writes the repaired solid (GLB or OBJ).
//! The zero value of every option does the least.

use std::path::PathBuf;

use og_shape_tools::{Floaters, Import, Measure, Repair};

use super::actions::ProcessRepairReq;
use super::report::{self, object};
use super::source::{Local, load_mesh};
use super::{Failure, Files, failed};
use crate::action::ProjectCtx;

/// What to repair. The zero value has no input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RepairDesc {
    /// The mesh file.
    pub input: PathBuf,
    /// How to read the mesh file: its unit (OBJ) and axes.
    pub import: Import,
    /// The repair.
    pub repair: Repair,
    /// Where to write the result, if anywhere.
    pub out: Option<PathBuf>,
}

/// The repair report: `triangles_in`, `repair`, `measures`, `output`.
pub fn repair(files: &dyn Files, d: &RepairDesc) -> Result<String, Failure> {
    let mut mesh = load_mesh(files, &d.input, &d.import)?;
    let clips = mesh.clips()?;
    let joined = mesh.take_joined()?;
    let triangles_in = joined.triangles.len();
    let (fixed, r) = og_shape_tools::repair_owned(joined, &d.repair).map_err(failed)?;
    let m = og_shape_tools::measure(&fixed, &Measure::default());
    let (material, defaults, dropped) = mesh.material();
    let output = super::export::write_solid(
        files,
        &mesh.name,
        &fixed,
        &material,
        &clips,
        false,
        d.out.as_deref(),
    )?;
    Ok(object(&[
        ("triangles_in", triangles_in.to_string()),
        ("repair", report::repair(&r)),
        ("measures", m.to_json()),
        ("material", report::material(&material, &defaults, &dropped)),
        ("output", output),
    ]))
}

mesh_options!(
    ProcessRepairReq,
    pub(super) fn repair_options(&self) -> Repair {
        Repair {
            weld: self.weld.unwrap_or(0.0),
            weld_all: self.weld_all,
            floaters: Floaters {
                size: self.floater_size.unwrap_or(0.0),
                fraction: self.floaters.unwrap_or(0.0),
            },
            non_manifold: self.non_manifold,
            max_hole_edges: self.holes.unwrap_or(0) as usize,
            holes_through: self.holes_through,
            thicken: self.thicken.unwrap_or(0.0),
            fuse: self.fuse,
            min_edge: self.min_edge.unwrap_or(0.0),
            check_intersections: self.intersections,
        }
    }
);

/// The command line.
pub fn run(ctx: &ProjectCtx, req: &ProcessRepairReq) -> Result<String, Failure> {
    repair(
        &Local,
        &RepairDesc {
            input: ctx.resolve_caller_path(&req.input),
            import: super::import(
                req.unit_mm,
                req.z_up,
                req.up.as_deref(),
                req.front.as_deref(),
            )?,
            repair: req.repair_options(),
            out: req.out.as_deref().map(|p| ctx.resolve_caller_path(p)),
        },
    )
}
