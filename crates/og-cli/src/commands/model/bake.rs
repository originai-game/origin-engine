//! `og bake textures <model> --project <view>=<image.png> … [--out <folder>]`:
//! a model's base colour painted from concept images, one image a view
//! (`front`, `back`, `left`, `right`, `top`, `three_quarter` or
//! `camera:{…}`, framed as `og preview model` frames them,
//! [`super::views`]).
//!
//! Steps, each named below: [`surface`] lays the model's triangles out as
//! og-bake's projection level (the GLB's metres, +Y up, glTF UVs, one
//! label a material); [`view_image`] fits each image onto the model's
//! silhouette in its view (the image's alpha is its silhouette, as in
//! `og inspect model --compare`); og-bake's `project` writes every texel a view
//! sees into its material's texture, keeping per texel the view that sees
//! it most squarely (the cosine of the view angle) and seeing an edge of
//! the silhouette at less; `fill_unpainted` gives a texel no view saw the
//! colour of the painted texel nearest it on the model; `padded` grows
//! each chart's gutter. [`write`] puts the textures beside the model.
//!
//! A material no view saw keeps its colour. A mesh file keeps its UVs (one without is
//! refused: `og process mesh` or `og process unwrap` gives it some), and
//! is rewritten with the textures as its materials' base-colour maps.
//!
//! The report: `views` (each view's image, its fitted scale, and
//! `written`), `coverage` per material (`texels` in its charts, `covered`
//! the share a view painted, `filled` the share filled from neighbours)
//! and `output`.

use std::path::{Path, PathBuf};

use glam::{Vec2, Vec3};
use image::RgbaImage;
use og_bake::projection::{
    GBuffer, Level, Paint, Texels, ViewKind, ViewSpec, fill_unpainted, padded, project, silhouette,
};
use og_shape_tools::{Import, Material, Part, Scene, Texture, ViewCamera};
use serde_json::{Value, json};

use super::actions::BakeTexturesReq;
use super::source::{Local, load_mesh};
use super::views::View;
use super::{Failure, Files, failed};
use crate::action::ProjectCtx;

/// What to bake. The zero value has no input and no views.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakeDesc {
    /// A mesh file with UVs.
    pub input: PathBuf,
    /// Each view and the image drawn in it.
    pub project: Vec<(View, PathBuf)>,
    /// Texels across each texture; 0 is 1024.
    pub size: u32,
    /// Pixels across each view's render; 0 is 1024.
    pub view_size: u32,
    /// Where to write; `None` beside the model.
    pub out: Option<PathBuf>,
}

/// The model's triangles as og-bake's level, every corner its own vertex
/// (so each material's texture sees its triangles alone), with each
/// triangle's material: the level, and the materials in label order.
struct Surface {
    positions: Vec<Vec3>,
    uvs: Vec<Vec2>,
    labels: Vec<u16>,
    materials: Vec<(String, Material)>,
}

/// A part's material key: its material's name, else the part's.
fn key(p: &Part) -> String {
    if p.material.name.is_empty() {
        p.name.clone()
    } else {
        p.material.name.clone()
    }
}

/// The scene as a [`Surface`]; a part without UVs fails.
fn surface(scene: &Scene) -> Result<Surface, Failure> {
    let mut s = Surface {
        positions: Vec::new(),
        uvs: Vec::new(),
        labels: Vec::new(),
        materials: Vec::new(),
    };
    for p in &scene.parts {
        if p.solid.triangles.is_empty() {
            continue;
        }
        let Some(uvs) = &p.solid.uvs else {
            return Err(Failure::Failed(format!(
                "part {:?} has no UVs: og process mesh or og process unwrap gives it some",
                p.name
            )));
        };
        let k = key(p);
        let label = match s.materials.iter().position(|(n, _)| *n == k) {
            Some(i) => i,
            None => {
                s.materials.push((k, p.material.clone()));
                s.materials.len() - 1
            }
        };
        for (t, corner_uvs) in p.solid.triangles.iter().zip(uvs) {
            for (c, uv) in t.iter().zip(corner_uvs) {
                let q = p.solid.positions[*c as usize];
                // Kernel mm, +Z up, to the GLB's metres, +Y up; kernel UVs
                // (v up) to glTF's (v down).
                s.positions.push(Vec3::new(
                    (q.x * 0.001) as f32,
                    (q.z * 0.001) as f32,
                    (-q.y * 0.001) as f32,
                ));
                s.uvs.push(Vec2::new(uv.x as f32, (1.0 - uv.y) as f32));
            }
            s.labels.push(label as u16);
        }
    }
    if s.labels.is_empty() {
        return Err(Failure::Failed("the model has no triangles".into()));
    }
    Ok(s)
}

impl Surface {
    /// The level, with the UVs of material `only`'s triangles (the others'
    /// collapsed to a point, which the rasteriser skips), or of all.
    fn level(&self, only: Option<u16>) -> Level {
        let uvs = match only {
            None => self.uvs.clone(),
            Some(m) => self
                .uvs
                .iter()
                .enumerate()
                .map(|(i, &uv)| {
                    if self.labels[i / 3] == m {
                        uv
                    } else {
                        Vec2::ZERO
                    }
                })
                .collect(),
        };
        Level::new(
            self.positions.clone(),
            Vec::new(),
            uvs,
            (0..self.positions.len() as u32).collect(),
            self.labels.clone(),
            self.materials.iter().map(|(n, _)| n.clone()).collect(),
        )
    }
}

/// The og-bake camera of a view's camera (kernel mm to the GLB's metres).
/// og-bake's cameras take their up from +Y; a camera looking straight
/// down is turned a hair toward its own up, so its image's up is the
/// view's.
fn spec(c: &ViewCamera) -> ViewSpec {
    let glb = |v: og_shape::math::DVec3, k: f64| {
        Vec3::new((v.x * k) as f32, (v.z * k) as f32, (-v.y * k) as f32)
    };
    let (mut eye, target, up) = (glb(c.position, 0.001), glb(c.target, 0.001), glb(c.up, 1.0));
    let d = target - eye;
    if Vec2::new(d.x, d.z).length() < 1e-3 * d.length() {
        eye -= up * (1e-3 * d.length());
    }
    let mut s = ViewSpec::looking(
        eye,
        target,
        c.fov.map_or(0.0, |f| f.to_degrees() as f32),
        ViewKind::Ground,
    );
    if c.fov.is_none() {
        s.ortho = (c.ortho_height * 0.0005) as f32;
    }
    s
}

/// The image fitted onto the model's silhouette in `g` (bounding boxes
/// centred, scaled by the square root of their areas' ratio, as compare
/// aligns them): a `g.size`² RGBA image, alpha 0 where the model or the
/// image shows nothing. Also the image's pixels per view pixel.
fn view_image(g: &GBuffer, img: &RgbaImage) -> Result<(Vec<[u8; 4]>, f64), Failure> {
    use crate::commands::compare::{aligned, bbox};
    let s = g.size;
    let model: Vec<bool> = g.hits.iter().map(Option::is_some).collect();
    let (mask, _) = crate::commands::compare::silhouette(img, 8.0);
    let (iw, ih) = img.dimensions();
    let to_image = aligned(&model, s, &mask, iw).ok_or_else(|| {
        Failure::Failed(
            "no silhouette to fit: the model draws nothing in this view, or the image has no object"
                .into(),
        )
    })?;
    let scale = match (bbox(&model, s), bbox(&mask, iw)) {
        (Some(a), Some(b)) => (((b.2 - b.0) * (b.3 - b.1)) / ((a.2 - a.0) * (a.3 - a.1))).sqrt(),
        _ => 1.0,
    };
    let out = (0..s * s)
        .map(|i| {
            if !model[i as usize] {
                return [0; 4];
            }
            let (x, y) = to_image(f64::from(i % s) + 0.5, f64::from(i / s) + 0.5);
            let (x, y) = (x.floor(), y.floor());
            if x < 0.0 || y < 0.0 || x >= f64::from(iw) || y >= f64::from(ih) {
                return [0; 4];
            }
            let (x, y) = (x as u32, y as u32);
            if !mask[(y * iw + x) as usize] {
                return [0; 4];
            }
            let p = img.get_pixel(x, y);
            [p[0], p[1], p[2], 255]
        })
        .collect();
    Ok((out, scale))
}

/// The baked report (see the module doc).
pub fn bake(files: &dyn Files, d: &BakeDesc) -> Result<String, Failure> {
    if d.project.is_empty() {
        return Err(Failure::Usage(
            "give at least one --project <view>=<image.png>".into(),
        ));
    }
    let input = &d.input;
    let mesh = load_mesh(files, &d.input, &Import::default())?;
    if mesh.skinned() {
        return Err(Failure::Usage(
            "bake --project paints a model at rest; this file is skinned".into(),
        ));
    }
    let size = if d.size == 0 { 1024 } else { d.size };
    let images: Vec<RgbaImage> = d
        .project
        .iter()
        .map(|(_, p)| {
            image::load_from_memory(&files.read(p)?)
                .map(|i| i.to_rgba8())
                .map_err(|e| Failure::Failed(format!("{}: {e}", p.display())))
        })
        .collect::<Result<_, _>>()?;
    super::preview::with_scene(&mesh, None, &[], |scene| {
        let (views_report, coverage, maps) = paint(scene, d, &images, size)?;
        if maps.is_empty() {
            return Err(Failure::Failed(format!(
                "no view painted a texel: the images do not fall on the model's UVs (coverage {})",
                Value::Array(coverage)
            )));
        }
        let dir = d
            .out
            .as_deref()
            .or_else(|| input.parent())
            .unwrap_or(Path::new(""));
        let output = write(files, dir, scene, &maps)?;
        Ok(json!({
            "size": size,
            "views": views_report,
            "coverage": coverage,
            "output": output,
        })
        .to_string())
    })
}

/// The views' reports, the coverage per material, and each painted
/// material's texture as PNG.
type Painted = (Vec<Value>, Vec<Value>, Vec<(String, Vec<u8>)>);

/// Paints every view's image into each material's texture.
fn paint(scene: &Scene, d: &BakeDesc, images: &[RgbaImage], size: u32) -> Result<Painted, Failure> {
    let vs = if d.view_size == 0 { 1024 } else { d.view_size };
    let surf = surface(scene)?;
    let whole = surf.level(None);
    let mut textures: Vec<(Texels, Paint, Vec<Value>)> = (0..surf.materials.len())
        .map(|m| {
            let t = Texels::rasterise(&surf.level(Some(m as u16)), size, 0);
            let p = Paint::new(&t);
            (t, p, Vec::new())
        })
        .collect();
    let mut views_report = Vec::new();
    for ((view, path), img) in d.project.iter().zip(images) {
        let camera = og_shape_tools::preview::cameras(scene, &view.preview((vs, vs)))
            .map_err(super::failed)?[0];
        let g = GBuffer::cast(&whole, spec(&camera), vs, 0);
        let (painting, scale) = view_image(&g, img)?;
        let edge = silhouette(&g);
        let mut written = 0;
        for (t, p, per_view) in &mut textures {
            let r = project(t, p, &g, &edge, &painting, 1.0, 0);
            written += r.written;
            per_view.push(json!({ "view": view.name(), "written": r.written }));
        }
        views_report.push(json!({
            "view": view.name(),
            "image": path.display().to_string(),
            "imagePixelsPerViewPixel": scale,
            "written": written,
        }));
    }
    let mut coverage = Vec::new();
    let mut maps = Vec::new();
    for ((t, p, per_view), (name, material)) in textures.iter_mut().zip(&surf.materials) {
        let covered = p.coverage();
        let filled = fill_unpainted(t, p, 0);
        coverage.push(json!({
            "material": name,
            "texels": t.len(),
            "covered": covered,
            "filled": filled as f64 / t.len().max(1) as f64,
            "views": per_view,
        }));
        // A material no view saw keeps its colour, and gets no map.
        if covered > 0.0 {
            let rgb = padded(t, p, 4, super::measure::colour(material));
            maps.push((name.clone(), encode(&rgb, size)?));
        }
    }
    Ok((views_report, coverage, maps))
}

/// An RGB texture as PNG.
fn encode(rgb: &[[u8; 3]], size: u32) -> Result<Vec<u8>, Failure> {
    let img = image::RgbImage::from_raw(size, size, rgb.concat())
        .ok_or_else(|| Failure::Failed("the texture has the wrong size".into()))?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(failed)?;
    Ok(out.into_inner())
}

/// Writes each material's texture as `<name>.<material>.basecolor.png`,
/// then the mesh file with the maps.
fn write(
    files: &dyn Files,
    dir: &Path,
    scene: &Scene,
    maps: &[(String, Vec<u8>)],
) -> Result<Value, Failure> {
    let mut baked = scene.clone();
    let name = &baked.name;
    let mut textures = Vec::new();
    for (material, png) in maps {
        let file = format!(
            "{name}.{}.basecolor.png",
            super::process::file_stem(material)
        );
        let path = dir.join(&file);
        files.write(&path, png)?;
        textures.push(
            json!({ "material": material, "path": path.display().to_string(), "bytes": png.len() }),
        );
        for part in &mut baked.parts {
            if key(part) == *material {
                part.material.map = Some(Texture::from_bytes(&file, png.clone()));
                part.material.color = None;
            }
        }
    }
    let path = dir.join(format!("{name}.glb"));
    let bytes = og_interop::gltf::write::glb(&baked).map_err(failed)?;
    files.write(&path, &bytes)?;
    let model = json!({ "path": path.display().to_string(), "bytes": bytes.len() });
    Ok(json!({ "textures": textures, "model": model }))
}

/// `--project <view>=<image>`, each.
fn projections(ctx: &ProjectCtx, project: &[String]) -> Result<Vec<(View, PathBuf)>, Failure> {
    project
        .iter()
        .map(|v| {
            let v = super::actions::resolve_image(ctx, v);
            let (view, image) = v.split_once('=').ok_or_else(|| {
                Failure::Usage(format!("--project {v:?}: give <view>=<image.png>"))
            })?;
            Ok((View::parse(view)?, PathBuf::from(image)))
        })
        .collect()
}

/// The command line.
pub fn run(ctx: &ProjectCtx, req: &BakeTexturesReq) -> Result<String, Failure> {
    let out = req.out.as_deref().map(|p| ctx.resolve_caller_path(p));
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir)
            .map_err(|e| Failure::Failed(format!("{}: {e}", dir.display())))?;
    }
    let project = projections(ctx, &req.project)?;
    bake(
        &Local,
        &BakeDesc {
            input: ctx.resolve_caller_path(&req.input),
            project,
            size: req.size.unwrap_or(0),
            view_size: req.view_size.unwrap_or(0),
            out,
        },
    )
}
