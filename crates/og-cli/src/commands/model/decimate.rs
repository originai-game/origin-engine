//! `shape decimate <mesh> (--ratio R | --target N | --lod-ratios A,B,…) [--lods N] [-o out]`:
//! the file's parts joined and decimated (`og_shape_tools::decimate`), as
//! JSON: per level, the decimation's report and the measures after. With
//! `--lods N`, N levels, each decimated from the one before
//! (`og_shape_tools::lods`): level k keeps `ratio`^k of the triangles, or,
//! with a target, level 1 keeps `target` and each next level half the
//! one before. GLB chains preserve the source scene and add MSFT_lod;
//! OBJ levels are separate files.

use std::path::{Path, PathBuf};

use og_author::source_schemas::world::model::process::DecimateBackend;
use og_cook::cook::mesh_ops;
use og_shape::mesh::{SkinClip, Solid};
use og_shape_tools::{Decimate, Import, Material, Measure};

use super::actions::ProcessDecimateReq;
use super::report::{self, array, object};
use super::source::{Local, extension, load_mesh};
use super::{Failure, Files, failed};
use crate::action::ProjectCtx;

/// What to decimate. The zero value has no input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DecimateDesc {
    /// The mesh file.
    pub input: PathBuf,
    /// How to read the mesh file: its unit (OBJ) and axes.
    pub import: Import,
    /// The decimation of each level (a ratio or a triangle target).
    pub decimate: Decimate,
    /// Decimation backend (`auto`, `meshopt`, `qem`).
    pub backend: Option<DecimateBackend>,
    /// Levels of detail, each from the one before; 0 is one level
    /// written to `out` itself. Level k keeps `ratio`^k of the
    /// triangles; with a `target`, level 1 keeps it and each next level
    /// half the level before.
    pub lods: u32,
    /// The levels' shares of the input's triangles, one a level, each
    /// level decimated from the one before (`[0.5, 0.2, 0.05]`); empty
    /// for `lods`' rule. Each over 0 and at most 1, falling. Not with
    /// `lods`, a ratio or a target.
    pub lod_ratios: Vec<f64>,
    /// Where to write the result, if anywhere.
    pub out: Option<PathBuf>,
}

/// `<stem>.lod<k>.<ext>` beside `out`.
pub fn lod_path(out: &Path, k: u32) -> PathBuf {
    let stem = out.file_stem().and_then(|s| s.to_str()).unwrap_or("mesh");
    out.with_file_name(format!("{stem}.lod{k}.{}", extension(out)))
}

/// The levels of [`DecimateDesc::lods`]: `ratio`^k, or the target
/// halved at each level after the first. (Repeating one desc gave every
/// level the same count, since `og_shape_tools::lods` takes a ratio of the
/// input.)
fn lod_levels(d: &Decimate, n: u32) -> Vec<Decimate> {
    let mut levels = Vec::new();
    let (mut ratio, mut target) = (d.ratio, d.target);
    for _ in 0..n {
        levels.push(Decimate {
            ratio,
            target,
            ..*d
        });
        ratio *= d.ratio;
        target = target.div_ceil(2);
    }
    levels
}

/// Writes `solid`, decimated as one, as a part for each material: a face
/// keeps the name of the part it came of (`og_shape_tools::join`), and
/// decimation holds the line between two parts.
fn write_materials(
    files: &dyn Files,
    name: &str,
    solid: &Solid,
    materials: &[(Material, Vec<&str>)],
    clips: &[SkinClip],
    out: &Path,
) -> Result<String, Failure> {
    let mut parts: Vec<(String, Solid, &Material)> = Vec::new();
    for (material, names) in materials {
        let tags: Vec<_> = names.iter().filter_map(|n| solid.names.get(n)).collect();
        let mut part = solid.clone();
        part.retain_triangles(|i| solid.face_tags[i].iter().any(|t| tags.contains(t)));
        if !part.triangles.is_empty() {
            parts.push((names[0].to_string(), part, material));
        }
    }
    let scene = og_shape_tools::Scene {
        name: name.into(),
        parts: parts
            .iter()
            .enumerate()
            .map(|(k, (name, solid, material))| og_shape_tools::Part {
                material: (*material).clone(),
                // They share one skeleton, which one part's clips move.
                clips: if k == 0 { clips } else { &[] },
                ..og_shape_tools::Part::new(name, solid)
            })
            .collect(),
    };
    let bytes = super::export::encode_scene(&scene, out)?;
    files.write(out, &bytes)?;
    Ok(super::export::written(out, bytes.len()))
}

/// The decimation report: `triangles_in` and `levels`, each with
/// `decimate`, `measures` and `output`. A model of several materials is
/// written with all of them, listed as `materials`.
pub fn decimate(files: &dyn Files, d: &DecimateDesc) -> Result<String, Failure> {
    if (d.lods > 0 || !d.lod_ratios.is_empty())
        && let Some(out) = &d.out
        && extension(out) == "glb"
    {
        let dec = &d.decimate;
        if d.import != Import::default()
            || dec.lock_border
            || dec.merge_charts != 0.0
            || dec.cross_color_borders
            || d.backend == Some(DecimateBackend::Qem)
        {
            return Err(Failure::Usage("GLB chains use the source axes and meshopt with material and deformation seams; omit axis and QEM options".into()));
        }
        if d.lods > 7
            || (d.lods > 0 && (!d.lod_ratios.is_empty() || (dec.target == 0) == (dec.ratio == 0.0)))
            || (d.lods == 0 && (dec.target != 0 || dec.ratio != 0.0))
        {
            return Err(Failure::Usage(
                "use --lod-ratios alone or --lods 1..7 with either --ratio or --target".into(),
            ));
        }
        let levels = lod_levels(dec, d.lods);
        return super::source::edit(
            files,
            &d.input,
            out,
            og_cook::cook::asset::Edit::Lods {
                ratios: d
                    .lod_ratios
                    .iter()
                    .copied()
                    .chain(levels.iter().filter(|l| l.target == 0).map(|l| l.ratio))
                    .map(|r| r as f32)
                    .collect(),
                targets: levels.iter().map(|l| l.target).filter(|&t| t > 0).collect(),
                max_error: (dec.max_error != 0.0).then_some(dec.max_error as f32),
            },
        );
    }
    let mut mesh = load_mesh(files, &d.input, &d.import)?;
    let clips = mesh.clips()?;
    let joined = mesh.take_joined()?;
    let levels = if !d.lod_ratios.is_empty() {
        let falling = d.lod_ratios.windows(2).all(|w| w[1] < w[0]);
        let shares = d.lod_ratios.iter().all(|&r| r > 0.0 && r <= 1.0);
        if d.lods > 0 || d.decimate.ratio != 0.0 || d.decimate.target != 0 || !falling || !shares {
            return Err(Failure::Usage(
                "lod ratios: shares of the input over 0 and at most 1, falling, and no \
                 --lods, --ratio or --target with them"
                    .into(),
            ));
        }
        let each: Vec<Decimate> = d
            .lod_ratios
            .iter()
            .map(|&ratio| Decimate {
                ratio,
                ..d.decimate
            })
            .collect();
        mesh_ops::lods(&joined, &each, d.backend).map_err(failed)?
    } else if d.lods == 0 {
        vec![mesh_ops::decimate(&joined, &d.decimate, d.backend).map_err(failed)?]
    } else {
        let lv = lod_levels(&d.decimate, d.lods);
        mesh_ops::lods(&joined, &lv, d.backend).map_err(failed)?
    };
    let (material, defaults, dropped) = mesh.material();
    let materials = mesh.materials();
    let mut list = Vec::new();
    for (k, (s, r)) in levels.iter().enumerate() {
        let several = d.lods > 0 || !d.lod_ratios.is_empty();
        let out = match (&d.out, several) {
            (None, _) => None,
            (Some(o), false) => Some(o.clone()),
            (Some(o), true) => Some(lod_path(o, k as u32 + 1)),
        };
        let m = og_shape_tools::measure(s, &Measure::default());
        let output = match &out {
            Some(out) if materials.len() > 1 => {
                write_materials(files, &mesh.name, s, &materials, &clips, out)?
            }
            _ => super::export::write_solid(
                files,
                &mesh.name,
                s,
                &material,
                &clips,
                false,
                out.as_deref(),
            )?,
        };
        list.push(object(&[
            ("decimate", report::decimate(r)),
            ("measures", m.to_json()),
            ("output", output),
        ]));
    }
    if materials.len() > 1 {
        let each: Vec<String> = materials
            .iter()
            .map(|(m, _)| report::material(m, &[], &[]))
            .collect();
        return Ok(object(&[
            ("triangles_in", joined.triangles.len().to_string()),
            ("materials", array(&each)),
            ("levels", array(&list)),
        ]));
    }
    Ok(object(&[
        ("triangles_in", joined.triangles.len().to_string()),
        ("material", report::material(&material, &defaults, &dropped)),
        ("levels", array(&list)),
    ]))
}

/// The command line.
pub fn run(ctx: &ProjectCtx, req: &ProcessDecimateReq) -> Result<String, Failure> {
    let backend = match req.backend.as_deref() {
        None | Some("auto") => None,
        Some("meshopt") => Some(DecimateBackend::Meshopt),
        Some("qem") => Some(DecimateBackend::Qem),
        Some(other) => {
            return Err(Failure::Usage(format!(
                "--backend: expected meshopt, qem or auto, got {other:?}"
            )));
        }
    };
    let dec = Decimate {
        ratio: req.ratio.unwrap_or(0.0),
        target: req.target.unwrap_or(0) as usize,
        max_error: req.max_error.unwrap_or(0.0),
        lock_border: req.lock_border,
        merge_charts: req.merge_charts.unwrap_or(0.0),
        cross_color_borders: req.cross_color_borders,
        ..Default::default()
    };
    // `--lod-ratios 0.5,0.2,0.05`: one share a level.
    let lod_ratios: Vec<f64> = match req.lod_ratios.as_deref() {
        None => Vec::new(),
        Some(list) => list
            .split(',')
            .map(|x| x.trim().parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|_| Failure::Usage("--lod-ratios: numbers with commas between".into()))?,
    };
    if dec.ratio == 0.0 && dec.target == 0 && lod_ratios.is_empty() {
        return Err(Failure::Usage(
            "give --ratio R, --target N or --lod-ratios A,B,…".into(),
        ));
    }
    decimate(
        &Local,
        &DecimateDesc {
            input: ctx.resolve_caller_path(&req.input),
            import: super::import(
                req.unit_mm,
                req.z_up,
                req.up.as_deref(),
                req.front.as_deref(),
            )?,
            decimate: dec,
            backend,
            lods: req.lods.unwrap_or(0),
            lod_ratios,
            out: req.out.as_deref().map(|p| ctx.resolve_caller_path(p)),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_shape::math::{DVec3, Frame};
    use og_shape::mesh::{Bone, Skin, Weights};

    struct Memory(std::cell::RefCell<std::collections::BTreeMap<PathBuf, Vec<u8>>>);

    impl Files for Memory {
        fn read(&self, path: &Path) -> Result<Vec<u8>, Failure> {
            Ok(self.0.borrow()[path].clone())
        }
        fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), Failure> {
            self.0.borrow_mut().insert(path.into(), bytes.into());
            Ok(())
        }
    }

    /// A metre of flat cloth from `x` on, 12 by 12 squares, on one bone.
    fn cloth(x: f64) -> Solid {
        let n = 12u32;
        let mut s = Solid::default();
        for j in 0..=n {
            for i in 0..=n {
                let at = |k: u32| f64::from(k) * 1000.0 / f64::from(n);
                s.positions.push(DVec3::new(x + at(i), at(j), 0.0));
            }
        }
        for j in 0..n {
            for i in 0..n {
                let a = j * (n + 1) + i;
                s.push_triangle([a, a + 1, a + n + 2], 0, &["cloth"]);
                s.push_triangle([a, a + n + 2, a + n + 1], 0, &["cloth"]);
            }
        }
        s.skin = Some(Skin {
            bones: vec![Bone::new("hips", None, Frame::IDENTITY)],
            weights: vec![Weights::from_raw([(0, 1.0)]); s.positions.len()],
        });
        s
    }

    #[test]
    fn parts_of_several_materials_keep_them_on_one_skeleton() {
        let (red, blue) = (cloth(0.0), cloth(1000.0));
        let part = |name: &'static str, solid, color| og_shape_tools::Part {
            material: Material {
                color: Some(color),
                color_space: og_shape_tools::ColorSpace::Linear,
                ..Default::default()
            },
            ..og_shape_tools::Part::new(name, solid)
        };
        let colors = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let scene = og_shape_tools::Scene {
            name: "coat".into(),
            parts: vec![part("red", &red, colors[0]), part("blue", &blue, colors[1])],
        };
        let files = Memory(Default::default());
        let path = |p: &str| PathBuf::from(p);
        let bytes = super::super::export::encode_scene(&scene, &path("in.glb"));
        let bytes = bytes.unwrap_or_else(|_| panic!("the scene is written"));
        assert!(files.write(&path("in.glb"), &bytes).is_ok());
        for backend in [DecimateBackend::Qem, DecimateBackend::Meshopt] {
            let desc = DecimateDesc {
                input: path("in.glb"),
                out: Some(path("out.glb")),
                backend: Some(backend),
                decimate: Decimate {
                    ratio: 0.3,
                    ..Default::default()
                },
                ..Default::default()
            };
            assert!(decimate(&files, &desc).is_ok());
            let Ok(out) = load_mesh(&files, &path("out.glb"), &Import::default()) else {
                panic!("the result reads back")
            };
            assert_eq!(out.imported.parts.len(), 2);
            for (k, p) in out.imported.parts.iter().enumerate() {
                assert_eq!(p.material.color, Some(colors[k]));
                assert!(p.solid.triangles.len() < 200, "{}", p.solid.triangles.len());
                // Each keeps to its own metre of cloth, up to the line between them.
                let x = |i: &u32| p.solid.positions[*i as usize].x / 1000.0 - k as f64;
                let across: Vec<f64> = p.solid.triangles.iter().flatten().map(x).collect();
                assert!(across.iter().all(|x| (-1e-3..=1.001).contains(x)));
                assert!(across.iter().any(|x| *x < 0.001) && across.iter().any(|x| *x > 0.999));
            }
            let written = files.0.borrow()[&path("out.glb")].clone();
            let text = String::from_utf8_lossy(&written);
            assert_eq!(text.matches("inverseBindMatrices").count(), 1);
        }
    }
}
