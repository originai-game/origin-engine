//! `shape place <mesh> [-o out]`: the file's parts turned, sized and
//! moved as one (`og_shape_tools::place`), so the model stands where a game
//! wants it: up along +Z and facing −Y, at a real size, its origin at
//! its base. Each step is optional and the report gives the numbers
//! before and after (`og_shape_tools::PlaceReport`). With `-o`, writes the
//! parts placed: GLB with their skins, UVs and base-colour textures, or
//! OBJ.
//!
//! `--up` and `--front` name the file's own axes (as every mesh command
//! reads them; `--z-up` is `--up +z --front -y`); the report's `up` and
//! `front` are the kernel axes of the file read plainly (Y up for OBJ
//! and glTF) that became up and front. Lengths are metres, or take a
//! unit: `1.2`, `1.2m`,
//! `90cm`, `900mm`.

use std::path::PathBuf;

use og_shape::mesh::Solid;
use og_shape_tools::{Import, Pivot, Place, Size, place as place_parts};

use super::actions::ProcessPlaceReq;
use super::export::{encode_parts, written};
use super::report::{self, object};
use super::source::{Local, extension, load_mesh};
use super::{Failure, Files, failed};
use crate::action::ProjectCtx;

/// What to place. The zero value has no input; with an input, it
/// changes nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaceDesc {
    /// The mesh file.
    pub input: PathBuf,
    /// How to read it: its unit, and the axes that are its up and front.
    pub import: Import,
    /// The placement. Its `up` and `front` are kernel axes, for a mesh
    /// read plainly; give them here or in `import`, not both.
    pub place: Place,
    /// Where to write the result, if anywhere.
    pub out: Option<PathBuf>,
}

/// The import options as a plain read and a [`Place`] that turns as they
/// would, merged into `place`.
pub fn plain_and_place(
    _format: &str,
    import: &Import,
    place: &Place,
) -> Result<(Import, Place), Failure> {
    let (plain, up, front) = import.as_turn().map_err(failed)?;
    if up.is_some() && (place.up.is_some() || place.front.is_some()) {
        return Err(Failure::Usage(
            "give up and front once: as the file's axes, or as the placement's".into(),
        ));
    }
    let mut p = *place;
    if up.is_some() {
        p.up = up;
        p.front = front;
    }
    Ok((plain, p))
}

pub(super) fn move_clips(
    clips: &mut [og_shape::mesh::SkinClip],
    placement: &og_shape_tools::PlaceReport,
) -> Result<(), Failure> {
    for clip in clips {
        *clip = clip
            .moved(&placement.matrix)
            .ok_or_else(|| Failure::Failed("the placement is singular".into()))?;
    }
    Ok(())
}

/// The place report: `import`, `place` (what was done, and the axis
/// measures before and after) and `output`.
pub fn place(files: &dyn Files, d: &PlaceDesc) -> Result<String, Failure> {
    let format = extension(&d.input);
    let (plain, p) = plain_and_place(&format, &d.import, &d.place)?;
    let mut mesh = load_mesh(files, &d.input, &plain)?;
    let imported = report::imported(&mesh.format, &mesh.imported);
    let placed = mesh.placed()?;
    let (names, solids): (Vec<_>, Vec<_>) = placed.into_iter().unzip();
    let (out, r) = place_parts(&solids, &p).map_err(failed)?;
    let parts: Vec<(String, Solid)> = names.into_iter().zip(out).collect();
    let output = match &d.out {
        None => "null".to_string(),
        Some(path) => {
            if extension(path) == "glb" {
                for part in &mut mesh.imported.parts {
                    move_clips(&mut part.clips, &r)?;
                }
            }
            let bytes = encode_parts(&mesh, &parts, path)?;
            files.write(path, &bytes)?;
            written(path, bytes.len())
        }
    };
    Ok(object(&[
        ("import", imported),
        ("place", r.to_json()),
        ("output", output),
    ]))
}

/// A length (`1.2m`, `90cm`, `900mm`; a bare number is metres, the
/// GLB's unit), in mm.
pub fn length(what: &str, v: &str) -> Result<f64, Failure> {
    let v = v.trim();
    let (number, unit) = [("mm", 1.0), ("cm", 10.0), ("m", 1000.0)]
        .iter()
        .find_map(|(u, f)| v.strip_suffix(u).map(|n| (n, *f)))
        .unwrap_or((v, 1000.0));
    number
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .map(|x| x * unit)
        .ok_or_else(|| Failure::Usage(format!("{what}: {v:?} is not a length (1.2, 1.2m, 900mm)")))
}

/// `--size x,y,z`: the extents asked in the GLB's frame (x across, y up,
/// z front to back), one unit after the last (metres if none), 0 for an
/// axis left free; in mm, in the kernel's axes (x, y front to back, z up).
pub fn size(v: &str) -> Result<glam::DVec3, Failure> {
    let v = v.trim();
    let unit = v.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
    let numbers: Vec<&str> = v[..v.len() - unit.len()].split(',').collect();
    if numbers.len() != 3 {
        return Err(Failure::Usage(format!(
            "size: {v:?} is not x,y,z (1.2,0.8,0.5 or 120,80,50cm; 0 leaves an axis free)"
        )));
    }
    let mut xyz = [0.0; 3];
    for (k, n) in numbers.iter().enumerate() {
        xyz[k] = length("size", &format!("{}{unit}", n.trim()))?;
    }
    Ok(glam::DVec3::new(xyz[0], xyz[2], xyz[1]))
}

/// A pivot: `base`, `center`, or a point `x,y,z` with a unit
/// (`0,0,-480mm`), in the input's coordinates.
pub fn pivot(v: &str) -> Result<Pivot, Failure> {
    match v.trim() {
        "base" => Ok(Pivot::Base),
        "center" | "centre" => Ok(Pivot::Center),
        p => {
            let bad = || {
                Failure::Usage(format!(
                    "pivot: {p:?} is not base, center or a point x,y,z with a unit (0,0,-480mm)"
                ))
            };
            let unit = p.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
            let numbers: Vec<&str> = p[..p.len() - unit.len()].split(',').collect();
            if numbers.len() != 3 || unit.is_empty() {
                return Err(bad());
            }
            let mut xyz = [0.0; 3];
            for (k, n) in numbers.iter().enumerate() {
                xyz[k] = length("pivot", &format!("{n}{unit}")).map_err(|_| bad())?;
            }
            Ok(Pivot::Point(xyz.into()))
        }
    }
}

mesh_options!(
    ProcessPlaceReq,
    pub(super) fn place_options(&self) -> Result<Place, Failure> {
        let mut sizes = Vec::new();
        for (name, value, size) in [
            ("--longest", &self.longest, Size::Longest as fn(f64) -> Size),
            ("--height", &self.height, Size::Height),
            ("--width", &self.width, Size::Width),
            ("--depth", &self.depth, Size::Depth),
        ] {
            if let Some(v) = value {
                sizes.push(size(length(name, v)?));
            }
        }
        if let Some(f) = self.scale {
            sizes.push(Size::Scale(f));
        }
        if let Some(v) = self.size.as_deref() {
            sizes.push(Size::Fit(size(v)?));
        }
        if sizes.len() > 1 {
            return Err(Failure::Usage(
                "one size: --longest, --height, --width, --depth, --size or --scale".into(),
            ));
        }
        Ok(Place {
            turn: self.turn.unwrap_or(0.0),
            size: sizes.pop().unwrap_or_default(),
            pivot: self
                .pivot
                .as_deref()
                .map(pivot)
                .transpose()?
                .unwrap_or_default(),
            ..Default::default()
        })
    }
);

/// The command line.
pub fn run(ctx: &ProjectCtx, req: &ProcessPlaceReq) -> Result<String, Failure> {
    place(
        &Local,
        &PlaceDesc {
            input: ctx.resolve_caller_path(&req.input),
            import: super::import(
                req.unit_mm,
                req.z_up,
                req.up.as_deref(),
                req.front.as_deref(),
            )?,
            place: req.place_options()?,
            out: req.out.as_deref().map(|p| ctx.resolve_caller_path(p)),
        },
    )
}
