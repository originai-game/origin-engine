//! `og process collide <input> [-o out]`: colliders for a mesh file's
//! parts (`og_shape_tools::colliders`): each part covered by convex
//! hulls, the shape a physics engine tests against. The report gives,
//! per part, each hull's vertices, triangles, volume, concavity (how
//! deep the part's surface lies under the hull) and `outside` (how far
//! the part pokes out of a hull thinned by `--max-vertices`). With `-o`,
//! writes the hulls alone as parts named `<part>.collider.<k>`: GLB or OBJ.

use std::path::PathBuf;

use og_shape::mesh::Solid;
use og_shape_tools::{Collide, Import, colliders};

use super::actions::ProcessCollideReq;
use super::export::{encode_scene, written};
use super::report::{array, object, string};
use super::source::{Local, load_mesh, scene};
use super::{Failure, Files};
use crate::action::ProjectCtx;

/// What to cover. The zero value has no input; with an input, one hull
/// a part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CollideDesc {
    /// A mesh file.
    pub input: PathBuf,
    /// How to read a mesh file.
    pub import: Import,
    /// How to cover each part.
    pub collide: Collide,
    /// Where to write the hulls, if anywhere.
    pub out: Option<PathBuf>,
}

/// The collide report: `parts` (per part its `name` and `colliders`, the
/// library's report, lengths in mm) and `output`.
pub fn collide(files: &dyn Files, d: &CollideDesc) -> Result<String, Failure> {
    let mesh = load_mesh(files, &d.input, &d.import)?;
    let parts = mesh.placed()?;
    let mut reports = Vec::new();
    let mut hulls: Vec<(String, Solid)> = Vec::new();
    for (part, solid) in &parts {
        // A group has no mesh of its own.
        if solid.triangles.is_empty() {
            continue;
        }
        let (made, r) =
            colliders(solid, &d.collide).map_err(|e| Failure::Failed(format!("{part}: {e}")))?;
        reports.push(object(&[
            ("name", string(part)),
            ("colliders", r.to_json()),
        ]));
        for (k, h) in made.into_iter().enumerate() {
            hulls.push((format!("{part}.collider.{k}"), h));
        }
    }
    let output = match &d.out {
        None => "null".to_string(),
        Some(path) => {
            let s = scene(&mesh.name, &hulls);
            let bytes = encode_scene(&s, path)?;
            files.write(path, &bytes)?;
            written(path, bytes.len())
        }
    };
    Ok(object(&[
        ("units", string("mm")),
        ("parts", array(&reports)),
        ("output", output),
    ]))
}

/// The command line.
pub fn run(ctx: &ProjectCtx, req: &ProcessCollideReq) -> Result<String, Failure> {
    collide(
        &Local,
        &CollideDesc {
            input: ctx.resolve_caller_path(&req.input),
            import: super::import(
                req.unit_mm,
                req.z_up,
                req.up.as_deref(),
                req.front.as_deref(),
            )?,
            collide: Collide {
                max_hulls: req.hulls.unwrap_or(0),
                concavity: req.concavity.unwrap_or(0.0),
                max_vertices: req.max_vertices.unwrap_or(0),
                no_merge: req.no_merge,
                lookahead: 0,
            },
            out: req.out.as_deref().map(|p| ctx.resolve_caller_path(p)),
        },
    )
}
