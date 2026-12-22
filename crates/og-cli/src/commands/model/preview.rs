//! Inspect imported models with the engine renderer or lay out their UVs.
//!
//! The report (stdout, JSON) lists every PNG written with what it shows:
//! the cameras (`og_shape_tools::ViewCamera`, in the scene's frame and in
//! the GLB's), or a UV view's mapping from pixels to UVs; and the maps
//! not drawn, with why.

pub(super) mod gpu;
use std::path::{Path, PathBuf};

use og_shape_tools::{Part, Preview, Scene, UvView, ViewCamera, uv_view};

use super::actions::PreviewModelReq;
use super::export::written;
use super::report::{array, object, string};
use super::source::{Evidence, Local, Mesh, load_mesh};
use super::{Failure, Files, failed, views};
use crate::action::ProjectCtx;

/// The views and how to lay them out. The zero value is the kernel's
/// default turntable (`og_shape_tools::Preview`) in one row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreviewDesc {
    /// The views.
    pub preview: Preview,
    /// Views a row; 0 puts them all in one row.
    pub columns: u32,
    /// One image a view, each with its camera, instead of one sheet.
    pub each: bool,
    /// The UV layout of each material instead of views.
    pub uv: Option<UvView>,
    /// A skinned mesh file's clip to pose it by, by name; `""` with a
    /// `time` or `frames` is the file's first. `None` draws the bind pose.
    pub clip: Option<String>,
    /// Morph targets of a mesh file set to weights, by name, over the
    /// file's rest weights and a clip's (`NAME=WEIGHT`, as `--morph`
    /// takes them).
    pub morph: Vec<(String, f64)>,
    /// The time in the clip, seconds from its first key (held past its
    /// ends).
    pub time: f64,
    /// This many frames of the clip, evenly from its start to its end
    /// (the end left out, so a loop does not repeat a frame), one image
    /// each, the camera still; 0 draws one pose at `time`.
    pub frames: u32,
    /// A picture of what is all round the scene, to light it by in
    /// place of the plain sky over the ground ([`environment`]).
    pub environment: Option<og_render::EnvironmentMapData>,
    /// The engine's axes drawn over each view at the model's origin,
    /// labelled (`--axes`, [`super::axes`]): which way it faces.
    pub axes: bool,
}

/// The picture at `path` as the light all round a scene: an
/// equirectangular Radiance `.hdr`, or a PNG, JPEG, WebP or KTX2 image
/// taken as sRGB.
pub fn environment(
    files: &dyn Files,
    path: &Path,
) -> Result<og_render::EnvironmentMapData, Failure> {
    let bytes = files.read(path)?;
    let why = |e: String| Failure::Usage(format!("{}: {e}", path.display()));
    gpu::environment(bytes).map_err(why)
}

/// The most frames of one clip drawn at once.
pub const MAX_FRAMES: u32 = 720;

/// What [`render`] made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rendered {
    /// PNG bytes, each with a JSON object (text) saying what it shows.
    pub images: Vec<(Vec<u8>, String)>,
    /// `[{"part", "why"}, …]`: maps and vertex colours not drawn.
    pub undrawn: String,
}

fn triple(v: [f64; 3]) -> String {
    array(&v.map(num))
}

/// A number as JSON (`null` if not finite, which a camera never is).
fn num(v: f64) -> String {
    serde_json::Value::from(v).to_string()
}

/// A camera as JSON: in the scene's frame (kernel units, +Z up), and in
/// the GLB's (metres, +Y up: kernel x, z, −y over 1000).
pub fn camera(c: &ViewCamera) -> String {
    let p = |v: og_shape::math::DVec3| triple([v.x, v.y, v.z]);
    let gltf = |v: og_shape::math::DVec3, k: f64| triple([v.x * k, v.z * k, -v.y * k]);
    object(&[
        ("position", p(c.position)),
        ("target", p(c.target)),
        ("up", p(c.up)),
        ("fov", c.fov.map_or("null".into(), num)),
        ("ortho_height", num(c.ortho_height)),
        ("width", c.width.to_string()),
        ("height", c.height.to_string()),
        (
            "gltf",
            object(&[
                ("position", gltf(c.position, 0.001)),
                ("target", gltf(c.target, 0.001)),
                ("up", gltf(c.up, 1.0)),
                ("ortho_height", num(c.ortho_height * 0.001)),
            ]),
        ),
    ])
}

/// Preserve source triangle order for deformation measurements before welding.
pub(super) fn posed_parts(
    mesh: &Mesh,
    pose: Option<(&str, f64)>,
    morph: &[(String, f64)],
) -> Result<Vec<(String, og_shape::mesh::Solid)>, Failure> {
    let mut placed = mesh.placed()?;
    // Each target named must be one of some part's.
    for (name, _) in morph {
        let known = |s: &og_shape::mesh::Solid| {
            s.morphs
                .as_ref()
                .is_some_and(|m| m.targets.iter().any(|t| t.name == *name))
        };
        if !placed.iter().any(|(_, s)| known(s)) {
            let names: Vec<&str> = placed
                .iter()
                .flat_map(|(_, s)| s.morphs.iter().flat_map(|m| &m.targets))
                .map(|t| t.name.as_str())
                .collect();
            return Err(Failure::Failed(format!(
                "no morph target {name:?}; the file's targets: {names:?}"
            )));
        }
    }
    // A part's weights: its rest ones, a clip's over them, the
    // ones asked for over both.
    let weights_of = |s: &og_shape::mesh::Solid, from_clip: Option<Vec<f64>>| -> Vec<f64> {
        let Some(m) = &s.morphs else {
            return Vec::new();
        };
        let mut w = from_clip.unwrap_or_else(|| m.weights());
        w.resize(m.targets.len(), 0.0);
        for (name, x) in morph {
            if let Some(k) = m.targets.iter().position(|t| t.name == *name) {
                w[k] = *x;
            }
        }
        w
    };
    if pose.is_none() {
        for (_, s) in &mut placed {
            *s = s.morphed(&weights_of(s, None));
            // A file saved posed: its bones rest away from where
            // they were bound, and the file's own look is the
            // mesh at that rest.
            let posed = s.skin.as_ref().is_some_and(|k| {
                k.bones.iter().any(|b| {
                    let m = og_shape::mesh::skin::mat_mul(
                        &og_shape::mesh::skin::frame_matrix(&b.rest),
                        &b.inverse_bind,
                    );
                    (0..16).any(|i| {
                        let id = if i % 5 == 0 { 1.0 } else { 0.0 };
                        (m[i] - id).abs() > 1e-6 * if i >= 12 { 1000.0 } else { 1.0 }
                    })
                })
            });
            if posed {
                *s = og_shape::skin::pose(s, &Default::default()).map_err(failed)?;
            }
        }
    }
    if let Some((clip, time)) = pose {
        // Each skinned part by the clip of that name among its own.
        let mut any = false;
        for ((_, s), p) in placed.iter_mut().zip(&mesh.imported.parts) {
            let found = match clip {
                "" => p.clips.first(),
                name => p.clips.iter().find(|c| c.name == name),
            };
            let Some(c) = found else {
                *s = s.morphed(&weights_of(s, None));
                continue;
            };
            // The clip's morph weights first, then its bones.
            let driven = c.weights_at(time).filter(|_| s.morphs.is_some());
            any |= driven.is_some();
            *s = s.morphed(&weights_of(s, driven));
            if let Some(m) = c.at(time).filter(|_| s.skin.is_some()) {
                *s = og_shape::skin::pose_by(s, &m).map_err(failed)?;
                any = true;
            }
        }
        if !any {
            return Err(Failure::Failed(format!(
                "no clip {clip:?}; the file's clips: {:?}",
                clip_names(mesh)
            )));
        }
    }
    Ok(placed)
}

pub fn with_scene<T>(
    mesh: &Mesh,
    pose: Option<(&str, f64)>,
    morph: &[(String, f64)],
    run: impl FnOnce(&Scene) -> Result<T, Failure>,
) -> Result<T, Failure> {
    let mut placed = posed_parts(mesh, pose, morph)?;
    // Weld seams before measuring contacts or drawing open edges.
    for (_, s) in &mut placed {
        s.canonicalize().map_err(failed)?;
    }
    let scene = Scene {
        name: mesh.name.clone(),
        parts: placed
            .iter()
            .zip(&mesh.imported.parts)
            .map(|((n, s), p)| Part {
                material: p.material.clone(),
                ..Part::new(n, s)
            })
            .collect(),
    };
    run(&scene)
}

/// `--views` by name: `<dir>/<stem>.png` a view, transparent off the
/// model, lit with edges, or with `unlit` each pixel its material's colour
/// and no edges, as `og inspect model --compare` draws it; the report lists each
/// view, its file and its camera ([`views::camera_json`]).
fn named(
    studio: &mut gpu::Studio,
    source: &Mesh,
    list: &[views::View],
    size: u32,
    dir: &Path,
    unlit: bool,
) -> Result<String, Failure> {
    std::fs::create_dir_all(dir).map_err(|e| Failure::Failed(format!("{}: {e}", dir.display())))?;
    let mut out = Vec::new();
    for (v, stem) in list.iter().zip(views::stems(list)) {
        let (image, cam, _) = with_scene(source, None, &[], |scene| {
            studio.named(scene, v, (size, size), unlit)
        })?;
        let path = dir.join(format!("{stem}.png"));
        let png = og_interop::texture::encode_png(&image);
        Local.write(&path, &png)?;
        out.push(serde_json::json!({
            "view": stem,
            "sha256": og_cook::cook::materials::hash(&png),
            "path": path.display().to_string(),
            "camera": views::camera_json(&cam),
        }));
    }
    Ok(serde_json::json!({ "views": out }).to_string())
}

/// The names of a mesh file's clips, each once, in file order.
/// `NAME=WEIGHT[,NAME=WEIGHT…]` as morph weights.
pub fn morph_weights(text: &str) -> Result<Vec<(String, f64)>, Failure> {
    text.split(',')
        .filter(|p| !p.trim().is_empty())
        .map(|pair| {
            let bad = || Failure::Usage(format!("--morph {pair:?}: write NAME=WEIGHT"));
            let (name, weight) = pair.rsplit_once('=').ok_or_else(bad)?;
            let weight: f64 = weight.trim().parse().map_err(|_| bad())?;
            if !weight.is_finite() {
                return Err(bad());
            }
            Ok((name.trim().to_string(), weight))
        })
        .collect()
}

fn clip_names(mesh: &super::source::Mesh) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for c in mesh.imported.parts.iter().flat_map(|p| &p.clips) {
        if !names.contains(&c.name) {
            names.push(c.name.clone());
        }
    }
    names
}

/// The turntable, its views, or the UV layouts, as PNG bytes; with
/// `frames`, a clip's frames, each as [`render`] draws one pose.
fn render(studio: &mut gpu::Studio, source: &Mesh, d: &PreviewDesc) -> Result<Rendered, Failure> {
    if d.frames == 0 {
        return render_pose(studio, source, d, d.clip.as_deref().map(|c| (c, d.time)));
    }
    if d.frames > MAX_FRAMES {
        return Err(Failure::Usage(format!(
            "--frames {}: at most {MAX_FRAMES}",
            d.frames
        )));
    }
    let mesh = source;
    let name = d.clip.as_deref().unwrap_or("");
    let clip = mesh
        .imported
        .parts
        .iter()
        .flat_map(|p| &p.clips)
        .find(|c| name.is_empty() || c.name == name)
        .ok_or_else(|| {
            Failure::Failed(format!(
                "no clip {name:?}; the file's clips: {:?}",
                clip_names(mesh)
            ))
        })?;
    let (name, duration) = (clip.name.clone(), clip.duration());
    let times: Vec<f64> = (0..d.frames)
        .map(|k| duration * (f64::from(k) / f64::from(d.frames)))
        .collect();
    // One box for all the frames: the camera stands still.
    let mut frame: Option<(og_shape::math::DVec3, og_shape::math::DVec3)> = None;
    for &t in &times {
        with_scene(source, Some((&name, t)), &d.morph, |scene| {
            for p in scene.parts.iter().flat_map(|p| &p.solid.positions) {
                frame = Some(match frame {
                    None => (*p, *p),
                    Some((lo, hi)) => (lo.min(*p), hi.max(*p)),
                });
            }
            Ok(())
        })?;
    }
    let mut one = d.clone();
    one.preview.frame = frame;
    if one.preview.views == 0 {
        one.preview.views = 1;
    }
    // A frame is one image: its views side by side.
    one.each = false;
    let mut out = Rendered::default();
    for (k, &t) in times.iter().enumerate() {
        let r = render_pose(studio, source, &one, Some((&name, t)))?;
        for (png, about) in r.images {
            let about = object(&[
                ("clip", string(&name)),
                ("frame", k.to_string()),
                ("time", num(t)),
                ("shows", about),
            ]);
            out.images.push((png, about));
        }
        out.undrawn = r.undrawn;
    }
    Ok(out)
}

/// [`render`] of one pose: the bind pose, or a clip at a time.
fn render_pose(
    studio: &mut gpu::Studio,
    source: &Mesh,
    d: &PreviewDesc,
    pose: Option<(&str, f64)>,
) -> Result<Rendered, Failure> {
    with_scene(source, pose, &d.morph, |scene| {
        if let Some(uv) = &d.uv {
            let layouts = uv_view(scene, uv, &og_interop::texture::CODEC).map_err(failed)?;
            if layouts.is_empty() {
                return Err(Failure::Failed(
                    "no part has UVs: unwrap the mesh first".into(),
                ));
            }
            let mut undrawn = Vec::new();
            let images = layouts
                .iter()
                .map(|l| {
                    if let Some(e) = &l.map_error {
                        undrawn.push(object(&[("part", string(&l.parts[0])), ("why", string(e))]));
                    }
                    let about = object(&[
                        ("material", string(&l.material)),
                        (
                            "parts",
                            array(&l.parts.iter().map(|p| string(p)).collect::<Vec<_>>()),
                        ),
                        ("size", l.image.width.to_string()),
                        ("uv_min", array(&l.uv_min.map(num))),
                        ("tiles", l.tiles.to_string()),
                        ("under", string(if l.textured { "map" } else { "checker" })),
                    ]);
                    (og_interop::texture::encode_png(&l.image), about)
                })
                .collect();
            return Ok(Rendered {
                images,
                undrawn: array(&undrawn),
            });
        }
        let mut v = studio.draw(scene, &d.preview, d.environment.as_ref())?;
        let cameras: Vec<String> = v.cameras.iter().map(camera).collect();
        let undrawn = array(
            &v.undrawn
                .iter()
                .map(|(part, why)| object(&[("part", string(part)), ("why", string(why))]))
                .collect::<Vec<_>>(),
        );
        if d.axes {
            for (im, c) in v.images.iter_mut().zip(&v.cameras) {
                super::axes::draw(im, c);
            }
        }
        let axes = || {
            if d.axes {
                super::axes::ABOUT.to_string()
            } else {
                "null".into()
            }
        };
        let images = if d.each {
            v.images
                .iter()
                .zip(&cameras)
                .enumerate()
                .map(|(k, (im, c))| {
                    (
                        og_interop::texture::encode_png(im),
                        object(&[
                            ("view", k.to_string()),
                            ("camera", c.clone()),
                            ("axes", axes()),
                        ]),
                    )
                })
                .collect()
        } else {
            let columns = if d.columns == 0 {
                v.images.len() as u32
            } else {
                d.columns
            };
            vec![(
                og_interop::texture::encode_png(&og_shape_tools::sheet(&v.images, columns)),
                object(&[
                    ("columns", columns.to_string()),
                    ("cameras", array(&cameras)),
                    ("axes", axes()),
                ]),
            )]
        };
        Ok(Rendered { images, undrawn })
    })
}

/// Where image `k` of `n` goes: `out` itself when there is one, else
/// `<stem>.<k>.<extension>` beside it, `k` with leading zeros to the
/// width of the last index.
pub fn image_path(out: &Path, k: usize, n: usize) -> PathBuf {
    if n == 1 {
        return out.to_path_buf();
    }
    let stem = out
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("preview");
    let ext = out.extension().and_then(|s| s.to_str()).unwrap_or("png");
    // As many digits as the last index has, so the names sort as the
    // views turn (`turn.000.png` … `turn.119.png`).
    let digits = (n - 1).to_string().len();
    out.with_file_name(format!("{stem}.{k:0digits$}.{ext}"))
}

/// Writes the images and gives the report.
pub fn write(files: &dyn Files, out: &Path, r: &Rendered) -> Result<String, Failure> {
    let n = r.images.len();
    let mut listed = Vec::with_capacity(n);
    for (k, (png, about)) in r.images.iter().enumerate() {
        let path = image_path(out, k, n);
        files.write(&path, png)?;
        listed.push(object(&[
            ("output", written(&path, png.len())),
            ("sha256", string(&og_cook::cook::materials::hash(png))),
            ("shows", about.clone()),
        ]));
    }
    Ok(object(&[
        ("images", array(&listed)),
        ("undrawn", r.undrawn.clone()),
    ]))
}

/// The command line.
pub fn run(ctx: &ProjectCtx, req: &PreviewModelReq) -> Result<String, Failure> {
    let evidence = Evidence::default();
    let input = ctx.resolve_caller_path(&req.input);
    let mut studio = gpu::Studio::default();
    let mut report: serde_json::Value =
        serde_json::from_str(&preview(ctx, req, &input, &evidence, &mut studio)?)
            .map_err(failed)?;
    studio.report(&mut report);
    report["evidence"] = evidence.report(&input);
    report["lighting"] = serde_json::json!(if req.uv {
        "uv"
    } else if req.unlit {
        "unlit"
    } else if req.env.is_some() {
        "environment"
    } else {
        "studio"
    });
    Ok(report.to_string())
}

fn preview(
    ctx: &ProjectCtx,
    req: &PreviewModelReq,
    input: &Path,
    files: &dyn Files,
    studio: &mut gpu::Studio,
) -> Result<String, Failure> {
    let load = || {
        load_mesh(
            files,
            input,
            &super::import(
                req.unit_mm,
                req.z_up,
                req.up.as_deref(),
                req.front.as_deref(),
            )?,
        )
    };
    let out = ctx.resolve_caller_path(&req.out);
    // `--views front,right,…`: one cut-out PNG a named view into the
    // directory `--out`.
    if let Some(list) = req.views.as_deref()
        && list.chars().any(|c| c.is_ascii_alphabetic())
    {
        for (set, flag) in [
            (req.height.is_some(), "--height"),
            (req.columns.is_some(), "--columns"),
            (req.elevation.is_some(), "--elevation"),
            (req.azimuth.is_some(), "--azimuth"),
            (req.no_edges, "--no-edges"),
            (req.no_ground, "--no-ground"),
            (req.fov.is_some(), "--fov"),
            (req.each, "--each"),
            (req.uv, "--uv"),
            (req.uv_size.is_some(), "--uv-size"),
            (req.clip.is_some(), "--clip"),
            (req.morph.is_some(), "--morph"),
            (req.time.is_some(), "--time"),
            (req.frames.is_some(), "--frames"),
            (req.env.is_some(), "--env"),
            (req.axes, "--axes"),
        ] {
            if set {
                return Err(Failure::Usage(format!(
                    "{flag} does not go with named --views, which write one square cut-out per view (--width pixels a side, --unlit) into the directory --out: give --views a count to use {flag}"
                )));
            }
        }
        let source = load()?;
        let size = req.width.unwrap_or(1024);
        return named(studio, &source, &views::parse(list)?, size, &out, req.unlit);
    }
    if req.uv_size.is_some() && !req.uv {
        return Err(Failure::Usage("--uv-size goes with --uv".into()));
    }
    let d = PreviewDesc {
        preview: Preview {
            width: req.width.unwrap_or(0),
            height: req.height.unwrap_or(0),
            views: match req.views.as_deref() {
                Some(v) => v
                    .parse()
                    .map_err(|_| Failure::Usage(format!("--views: not a number: {v:?}")))?,
                None => 0,
            },
            elevation: req.elevation.map(f64::to_radians),
            azimuth: req.azimuth.unwrap_or(0.0).to_radians(),
            no_edges: req.no_edges,
            no_ground: req.no_ground,
            fov: req.fov.map(f64::to_radians),
            unlit: req.unlit,
            frame: None,
            transparent: false,
            aim: None,
        },
        columns: req.columns.unwrap_or(0),
        each: req.each,
        uv: if req.uv {
            Some(UvView {
                size: req.uv_size.unwrap_or(0),
            })
        } else {
            None
        },
        // `--time` or `--frames` alone take the file's first clip.
        clip: match req.clip.as_deref() {
            Some(c) => Some(c.to_string()),
            None if req.time.is_some() || req.frames.is_some() => Some(String::new()),
            None => None,
        },
        morph: morph_weights(req.morph.as_deref().unwrap_or(""))?,
        time: req.time.unwrap_or(0.0),
        frames: req.frames.unwrap_or(0),
        environment: match req.env.as_deref() {
            Some(path) => Some(environment(files, &ctx.resolve_caller_path(path))?),
            None => None,
        },
        axes: req.axes,
    };
    if d.axes && d.uv.is_some() {
        return Err(Failure::Usage(
            "--axes draws over views, not --uv layouts".into(),
        ));
    }
    let source = load()?;
    write(files, &out, &render(studio, &source, &d)?)
}
