//! `shape unwrap <mesh> [-o out]`: the file's parts joined and UV-unwrapped
//! (`og_shape_tools::unwrap`), as JSON: the charts, the UV scale and the
//! measures with the new UVs. With `-o`, writes a plain GLB with the UVs
//! (OBJ and STL carry none). A skinned file of one part is unwrapped as
//! it is; the plain GLB refuses its skin.

use std::path::PathBuf;

use og_shape_tools::{Import, Measure, Unwrap};

use super::args::{Args, IMPORT_OPTIONS};
use super::export::write_solid;
use super::report::{self, object};
use super::source::{Input, Local, load_mesh};
use super::{Failure, Files, failed};

/// UV unwrap backend selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnwrapBackend {
    /// Automatic: uses `xatlas` unless `--conformal` or `--seams` is set.
    #[default]
    Auto,
    /// `xatlas` charting and raster packing.
    Xatlas,
    /// Pure-Rust f64 planar/conformal/seamed unwrapping.
    Planar,
}

/// What to unwrap. The zero value has no input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnwrapDesc {
    /// The mesh file.
    pub input: Input,
    /// How to read the mesh file: its unit (OBJ) and axes.
    pub import: Import,
    /// The unwrap.
    pub unwrap: Unwrap,
    /// Unwrap backend (`auto`, `xatlas`, `planar`).
    pub backend: UnwrapBackend,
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
    let use_xatlas = match d.backend {
        UnwrapBackend::Xatlas => true,
        UnwrapBackend::Planar => false,
        UnwrapBackend::Auto => !d.unwrap.conformal && !d.unwrap.seams,
    };
    let uvs = if use_xatlas {
        og_cook::cook::mesh_ops::unwrap_solid_xatlas(&mut s, &d.unwrap).map_err(failed)?
    } else {
        og_shape_tools::unwrap(&mut s, &d.unwrap).map_err(failed)?
    };
    let m = og_shape_tools::measure(
        &s,
        &Measure {
            uv_resolution: d.unwrap.resolution,
            ..Default::default()
        },
    );
    let (mut material, defaults, mut dropped) = mesh.material();
    dropped.extend(super::process::drop_maps(&mut material));
    let output = write_solid(files, &mesh.name, &s, Some(&material), d.out.as_deref())?;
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
        None | Some("auto") => UnwrapBackend::Auto,
        Some("xatlas") => UnwrapBackend::Xatlas,
        Some("planar") => UnwrapBackend::Planar,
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
