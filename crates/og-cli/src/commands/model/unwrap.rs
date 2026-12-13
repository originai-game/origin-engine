//! `shape unwrap <mesh> [-o out]`: the file's parts joined and UV-unwrapped
//! (`og_shape_tools::unwrap`), as JSON: the charts, the UV scale and the
//! measures with the new UVs. With `-o`, writes a plain GLB with the UVs
//! (OBJ carries none). A skinned file of one part is unwrapped as
//! it is; the plain GLB refuses its skin.

use std::path::PathBuf;

use og_author::source_schemas::world::model::process::UnwrapBackend;
use og_shape_tools::{Import, Measure, Unwrap};

use super::args::{Args, IMPORT_OPTIONS};
use super::export::write_solid;
use super::report::{self, object};
use super::source::{Local, load_mesh};
use super::{Failure, Files, failed};

/// What to unwrap. The zero value has no input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnwrapDesc {
    /// The mesh file.
    pub input: PathBuf,
    /// How to read the mesh file: its unit (OBJ) and axes.
    pub import: Import,
    /// The unwrap.
    pub unwrap: Unwrap,
    /// Unwrap backend (`auto`, `xatlas`, `planar`).
    pub backend: Option<UnwrapBackend>,
    /// Where to write the result, if anywhere.
    pub out: Option<PathBuf>,
}

/// The unwrap report: `unwrap` (charts, scale), `measures`, `output`.
pub fn unwrap(files: &dyn Files, d: &UnwrapDesc) -> Result<String, Failure> {
    let mesh = load_mesh(files, &d.input, &d.import)?;
    let s = match &mesh.imported.parts[..] {
        [one] if one.solid.skin.is_some() => one.solid.clone(),
        _ => mesh.joined()?,
    };
    let mut s = s;
    let uvs = og_cook::cook::mesh_ops::unwrap(&mut s, &d.unwrap, d.backend).map_err(failed)?;
    let m = og_shape_tools::measure(
        &s,
        &Measure {
            uv_resolution: d.unwrap.resolution,
            ..Default::default()
        },
    );
    let (mut material, defaults, mut dropped) = mesh.material();
    dropped.extend(super::process::drop_maps(&mut material));
    let output = if let Some(out) = d.out.as_deref() {
        let clips = match &mesh.imported.parts[..] {
            [one] => &one.clips,
            _ => &mesh.clips()?,
        };
        write_solid(files, &mesh.name, &s, &material, clips, false, Some(out))?
    } else {
        "null".into()
    };
    Ok(object(&[
        ("unwrap", report::unwrap(&uvs)),
        ("measures", m.to_json()),
        ("material", report::material(&material, &defaults, &dropped)),
        ("output", output),
    ]))
}

/// The unwrap options of the command line.
pub const OPTIONS: [&str; 6] = [
    "--angle",
    "--resolution",
    "--padding",
    "--shared",
    "--conformal",
    "--seams",
];

/// [`OPTIONS`] read into an unwrap desc.
pub fn options(a: &Args) -> Result<Unwrap, Failure> {
    Ok(Unwrap {
        angle: a.number("--angle")?.unwrap_or(0.0),
        resolution: a.number("--resolution")?.unwrap_or(0),
        padding: a.number("--padding")?.unwrap_or(0.0),
        shared: a.switch("--shared"),
        conformal: a.switch("--conformal"),
        seams: a.switch("--seams"),
    })
}

/// The command line.
pub fn run(a: &Args) -> Result<String, Failure> {
    let mut known = vec!["-o", "--out", "--backend"];
    known.extend(IMPORT_OPTIONS);
    known.extend(OPTIONS);
    a.only(&known)?;
    let backend = match a.value(&["--backend"])? {
        None | Some("auto") => None,
        Some("xatlas") => Some(UnwrapBackend::Xatlas),
        Some("planar") => Some(UnwrapBackend::Planar),
        Some(other) => {
            return Err(Failure::Usage(format!(
                "--backend: expected xatlas, planar or auto, got {other:?}"
            )));
        }
    };
    unwrap(
        &Local,
        &UnwrapDesc {
            input: a.input()?,
            import: a.import()?,
            unwrap: options(a)?,
            backend,
            out: a.out_opt()?,
        },
    )
}
