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

use super::args::{Args, IMPORT_OPTIONS};
use super::export::{encode_scene, written};
use super::report::{array, object, string};
use super::source::{Local, load_mesh, scene};
use super::{Failure, Files};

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

/// The options [`options`] reads.
pub const OPTIONS: [&str; 4] = ["--hulls", "--concavity", "--max-vertices", "--no-merge"];

/// The `Collide` the command line gives: `--hulls N`, `--concavity MM`,
/// `--max-vertices N`, `--no-merge`.
pub fn options(a: &Args) -> Result<Collide, Failure> {
    Ok(Collide {
        max_hulls: a.number("--hulls")?.unwrap_or(0),
        concavity: a.number("--concavity")?.unwrap_or(0.0),
        max_vertices: a.number("--max-vertices")?.unwrap_or(0),
        no_merge: a.switch("--no-merge"),
        lookahead: 0,
    })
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
pub fn run(a: &Args) -> Result<String, Failure> {
    let mut known = vec!["-o", "--out"];
    known.extend(IMPORT_OPTIONS);
    known.extend(OPTIONS);
    a.only(&known)?;
    collide(
        &Local,
        &CollideDesc {
            input: a.input()?,
            import: a.import()?,
            collide: options(a)?,
            out: a.out_opt()?,
        },
    )
}
