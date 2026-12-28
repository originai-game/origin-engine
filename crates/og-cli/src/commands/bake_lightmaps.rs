//! `og bake lightmaps [project]`: the baked lighting
//! of every scene that has static models or irradiance regions.
//!
//! The project is cooked first; then, per such scene, its cooked entities
//! are placed in world space (Transform and parent), every model entity's
//! parts (the runtime's own `CookedModel::add_to_with`, so the parts and
//! their vertices are the ones it draws) become og-bake meshes, those of
//! entities with `static true` lightmapped; the scene's directional, point,
//! spot and rect lights that are not movable (`og_render_data::light`, as
//! the frame draws them) become the tracer's. xatlas charts the lightmapped
//! meshes in world space (one texel density across the scene), og-bake
//! traces the light arriving at each texel (bounces, sky, emissive and the
//! static lights' direct light; not a stationary light's direct term,
//! which the renderer draws) and at each IrradianceRegion's
//! probes, and writes a checked file.lightmap TS declaration under content/
//! with binary KTX2 pages under assets/ in the scene's module. The project is
//! cooked again so its manifest explicitly associates the scene and lighting.
//!
//! The bake names the scene source's hash and each static model's geometry
//! hash (`og_cook::lightmap::geometry_hash`); a scene or a model's geometry
//! changed since reads as stale at run time (`og.render.bakedLighting`) and
//! in `og check` ([`status`]). A re-cook that leaves them alone
//! (a cooker revision, the raycast BVH, a texture option) keeps the bake.

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use glam::{Mat4, Quat, Vec2, Vec3};
use og_bake::{
    BakeProfile, LightmapPage, Material, Mesh, PREVIEW_MARKER, PackSettings, Scene, SkyModel,
    UnwrapMesh, VolumeDesc,
};
use og_cook::lightmap::{BakedModel, BakedPart, BakedVolume, LightmapFile};
use og_cook::runtime::{Bundle, ComponentTable, SceneDesc};
use og_core::reflect::source::schemars::{self, JsonSchema};
use og_render_data::light::{DirectionalLight, LightDesc, LightKind, LightMobility};
use og_render_data::{ColorSpace, MaterialHandle, MeshHandle, TextureHandle, UvTransform};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

const USAGE: &str = "usage: og bake lightmaps [project] [--samples N] [--bounces N] [--texels-per-metre N] [--max-size N] [--sky R,G,B] [--preview [--seconds S]] [--threads N] [--scene <id>]";

struct Options {
    project: String,
    samples: u32,
    bounces: u32,
    texels: f32,
    max_size: u32,
    sky: Vec3,
    preview: bool,
    seconds: f32,
    threads: usize,
    scene: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BakeLightmapsReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Scene content ID filter.
    #[serde(default)]
    pub scene: Option<String>,
    /// Samples per texel (default 256).
    #[serde(default)]
    pub samples: Option<u32>,
    /// Maximum light bounces (default 3).
    #[serde(default)]
    pub bounces: Option<u32>,
    /// Texels per metre (default 16.0).
    #[serde(default)]
    pub texels_per_metre: Option<f32>,
    /// Maximum lightmap page dimension (default 1024).
    #[serde(default)]
    pub max_size: Option<u32>,
    /// Preview bake duration in seconds.
    #[serde(default)]
    pub seconds: Option<f32>,
    /// Worker thread count (0 = auto).
    #[serde(default)]
    pub threads: Option<usize>,
    /// Constant sky RGB triplet (`R,G,B`).
    #[serde(default)]
    pub sky: Option<String>,
    /// Fast GPU preview bake profile (not allowed in release builds).
    #[serde(default)]
    pub preview: bool,
}

pub struct BakeLightmapsAction;

impl Action for BakeLightmapsAction {
    type Req = BakeLightmapsReq;
    type Resp = Value;

    const NAME: &'static str = "bake.lightmaps";
    const CLI_PATH: &'static str = "bake lightmaps";
    const SUMMARY: &'static str = "Bake authored static lighting";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: BakeLightmapsReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let project = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let sky = match req.sky.as_deref() {
            None => Vec3::new(0.25, 0.3, 0.38),
            Some(v) => {
                let c: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                match c.as_slice() {
                    [r, g, b] => Vec3::new(*r, *g, *b),
                    _ => {
                        return Err(OgCliError::new(
                            "CLI_INVALID_ARGS",
                            format!("bad value `{v}` for --sky. {USAGE}"),
                        ));
                    }
                }
            }
        };
        let o = Options {
            project: project.display().to_string(),
            samples: req.samples.map(|n| n.max(1)).unwrap_or(256),
            bounces: req.bounces.unwrap_or(3),
            texels: req.texels_per_metre.unwrap_or(16.0),
            max_size: req.max_size.unwrap_or(1024),
            sky,
            preview: req.preview,
            seconds: req.seconds.unwrap_or(0.0),
            threads: req.threads.unwrap_or(0),
            scene: req.scene,
        };
        bake(&o).map_err(|e| OgCliError::new("CLI_BAKE_ERROR", e))?;
        let payload = serde_json::json!({
            "target": "lightmaps",
            "project": o.project,
            "scene": o.scene,
            "samples": o.samples,
            "bounces": o.bounces,
        });
        let human = payload.to_string();
        Ok(ActionOutput::new(stamp_ok(payload, true)).with_human(human))
    }
}

/// The scenes of a cooked bundle that have static models or irradiance
/// regions.
fn bakeable_scenes(
    bundle: &Bundle,
    requested: Option<&str>,
) -> Result<Vec<(String, SceneDesc)>, String> {
    let mut scenes = Vec::new();
    for output in bundle.manifest().outputs().filter(|o| o.ty == "og.Scene") {
        let id = &output.id;
        let scene = bundle.load_scene(id).map_err(|e| format!("{id}: {e}"))?;
        if !statics(&scene).is_empty() || table(&scene, "IrradianceRegion").is_some() {
            scenes.push((id.clone(), scene));
        }
    }
    if let Some(id) = requested {
        let Some(i) = scenes.iter().position(|(name, _)| name == id) else {
            let ids = scenes
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!(
                "cannot bake --scene {id}: choose a scene with a static model or an IrradianceRegion. Bakeable scenes: {}",
                if ids.is_empty() { "(none)" } else { &ids }
            ));
        };
        return Ok(vec![scenes.swap_remove(i)]);
    }
    Ok(scenes)
}

fn table<'a>(s: &'a SceneDesc, name: &str) -> Option<&'a ComponentTable> {
    s.components
        .iter()
        .find(|t| t.name.trim_start_matches("og.") == name)
}

/// A field of `entity`'s row as numbers (`None`: no row or no such field).
fn field(t: &ComponentTable, entity: usize, name: &str) -> Option<Vec<f32>> {
    use og_core::FieldType as F;
    let i = t.schema.fields.iter().position(|f| f.name == name)?;
    let ty = t.schema.fields[i].ty;
    let bytes = t.get(entity)?;
    let r = og_core::reflect::Layout::of(&t.schema).range(i);
    let b = bytes.get(r)?;
    let words = || b.as_chunks::<4>().0.iter().copied();
    Some(match ty {
        F::Bool => vec![b[0] as f32],
        F::U32 | F::Enum => words().map(|w| u32::from_le_bytes(w) as f32).collect(),
        F::I32 => words().map(|w| i32::from_le_bytes(w) as f32).collect(),
        F::F32 | F::Vec2 | F::Vec3 | F::Vec4 | F::Quat | F::Mat4 => {
            words().map(f32::from_le_bytes).collect()
        }
        F::F64 => b
            .as_chunks::<8>()
            .0
            .iter()
            .map(|w| f64::from_le_bytes(*w) as f32)
            .collect(),
        _ => return None,
    })
}

fn num(t: &ComponentTable, entity: usize, name: &str, default: f32) -> f32 {
    field(t, entity, name)
        .and_then(|v| v.first().copied())
        .unwrap_or(default)
}

fn vec3(t: &ComponentTable, entity: usize, name: &str, default: Vec3) -> Vec3 {
    match field(t, entity, name).as_deref() {
        Some([x, y, z, ..]) => Vec3::new(*x, *y, *z),
        _ => default,
    }
}

/// Entities whose model is marked `static true`.
fn statics(s: &SceneDesc) -> Vec<usize> {
    let Some(t) = table(s, "Model") else {
        return Vec::new();
    };
    (0..s.entities.len())
        .filter(|&e| s.entities[e].instance.is_some() && num(t, e, "static", 0.0) != 0.0)
        .collect()
}

/// Every entity's world transform (parents precede children).
fn world_transforms(s: &SceneDesc) -> Vec<Mat4> {
    let t = table(s, "Transform");
    let mut out: Vec<Mat4> = Vec::with_capacity(s.entities.len());
    for (i, e) in s.entities.iter().enumerate() {
        let local = match t {
            Some(t) if t.get(i).is_some() => {
                let q = field(t, i, "quaternion").unwrap_or(vec![0.0, 0.0, 0.0, 1.0]);
                let q = Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize();
                Mat4::from_scale_rotation_translation(
                    vec3(t, i, "scale", Vec3::ONE),
                    if q.is_finite() { q } else { Quat::IDENTITY },
                    vec3(t, i, "position", Vec3::ZERO),
                )
            }
            _ => Mat4::IDENTITY,
        };
        let parent = e.parent.and_then(|p| out.get(p).copied());
        out.push(parent.map_or(local, |p| p * local));
    }
    out
}

/// A light row's mobility (`og.LightMobility`, the cooked variant index).
fn mobility(t: &ComponentTable, e: usize) -> LightMobility {
    match num(t, e, "mobility", 1.0) as u32 {
        0 => LightMobility::Movable,
        2 => LightMobility::Static,
        _ => LightMobility::Stationary,
    }
}

/// Whether the scene runs og.DayNight (`resource DayNight { enabled true }`):
/// the cycle moves the directional light, so none is baked.
fn day_night(s: &SceneDesc) -> bool {
    s.resources.iter().any(|r| {
        r.name.trim_start_matches("og.") == "DayNight"
            && r.schema
                .fields
                .iter()
                .position(|f| f.name == "enabled")
                .is_some_and(|i| {
                    let range = og_core::reflect::Layout::of(&r.schema).range(i);
                    r.bytes.get(range).is_some_and(|b| b.first() == Some(&1))
                })
    })
}

/// The scene's lights as the renderer's (`og_render_data::light`, read
/// from the cooked rows with the record's defaults), those whose light is
/// baked: no movable one. The directional lights are keyed as a frame
/// draws them (`og_render::key_light`: the brightest, two handing over);
/// under og.DayNight none is.
fn lights(s: &SceneDesc, world: &[Mat4]) -> (Vec<LightDesc>, Option<DirectionalLight>) {
    let mut out = Vec::new();
    let mut directional = Vec::new();
    let forward = |m: &Mat4| m.transform_vector3(Vec3::NEG_Z).normalize_or(Vec3::NEG_Y);
    let color = |t: &ComponentTable, e: usize| vec3(t, e, "color", Vec3::ONE);
    let defaults = LightDesc::default();
    for (e, m) in world.iter().enumerate() {
        let at = m.transform_point3(Vec3::ZERO);
        if let Some(t) = table(s, "DirectionalLight").filter(|t| t.get(e).is_some()) {
            // The sky's sun as the frame draws it: its colour tinting the
            // sun's light, its intensity in suns, through the air.
            let toward = -forward(m);
            let sun = og_render::Sky::default().sunlight(
                toward,
                color(t, e),
                num(t, e, "intensity", 1.0),
                0.0,
            );
            directional.push(DirectionalLight {
                direction_to_light: toward,
                color: sun.color,
                intensity: sun.intensity,
                mobility: mobility(t, e),
                ..Default::default()
            });
        }
        for (name, spot) in [("PointLight", false), ("SpotLight", true)] {
            let Some(t) = table(s, name).filter(|t| t.get(e).is_some()) else {
                continue;
            };
            let kind = if spot {
                LightKind::Spot {
                    direction: forward(m),
                    angle_degrees: num(t, e, "angle", std::f32::consts::FRAC_PI_6).to_degrees(),
                    penumbra: num(t, e, "penumbra", 0.0),
                }
            } else {
                LightKind::Point
            };
            out.push(LightDesc {
                kind,
                position: at,
                color: color(t, e),
                intensity: num(t, e, "intensity", defaults.intensity),
                range: num(t, e, "distance", defaults.range),
                radius: num(t, e, "radius", 0.0),
                cast_shadows: num(t, e, "castShadow", 0.0) != 0.0,
                sheltered: false,
                exposure_weight: 1.0,
                mobility: mobility(t, e),
            });
        }
        if let Some(t) = table(s, "RectLight").filter(|t| t.get(e).is_some()) {
            out.push(LightDesc::rect(
                at,
                m.transform_vector3(Vec3::X) * num(t, e, "width", 10.0).max(0.0) * 0.5,
                m.transform_vector3(Vec3::Y) * num(t, e, "height", 10.0).max(0.0) * 0.5,
                num(t, e, "twoSided", 0.0) != 0.0,
                color(t, e),
                num(t, e, "intensity", 1.0),
                num(t, e, "castShadow", 0.0) != 0.0,
                mobility(t, e),
            ));
        }
    }
    out.retain(|l| l.mobility.baked());
    let sun = og_render::key_light(&directional)
        .map(|k| k.light)
        .filter(|l| l.mobility.baked() && !day_night(s));
    (out, sun)
}

/// A model's parts as the runtime makes them, and their meshes.
fn model_parts(
    bundle: &Bundle,
    asset: &str,
) -> Result<(og_render::RenderScene, og_cook::runtime::ModelParts), String> {
    let (model, textures) = bundle
        .load_model_with_textures(asset)
        .map_err(|e| format!("{asset}: {e}"))?;
    let mut scene = og_render::RenderScene::new();
    let sources: Vec<og_render::TextureSource> = textures
        .into_iter()
        .map(og_render::TextureSource::Rgba)
        .collect();
    let parts = model.add_to_with(&mut scene, &sources);
    Ok((scene, parts))
}

/// The hash the bake keys the scene on: its source's (the text the author
/// edits), so a re-cook alone never stales it.
fn scene_hash(bundle: &Bundle, id: &str) -> u64 {
    bundle.asset(id).map(|a| a.source_hash).unwrap_or(0)
}

fn bake(o: &Options) -> Result<(), String> {
    let project =
        crate::project::Project::open(Path::new(&o.project)).map_err(|e| e.to_string())?;
    let root = project.root.clone();
    crate::cook::cook(&root, o.threads, false)?;
    let bundle = Bundle::open(&root.join("cooked")).map_err(|e| e.to_string())?;
    let scenes = bakeable_scenes(&bundle, o.scene.as_deref())?;
    if scenes.is_empty() {
        println!(
            "og bake lightmaps: no scene of {} has a static model or an IrradianceRegion",
            root.display()
        );
        return Ok(());
    }
    let started = Instant::now();
    let sources = BakeSources::open(&root)?;
    for (id, s) in &scenes {
        bake_scene(o, &root, &bundle, id, s, &sources)?;
    }
    crate::cook::cook(&root, o.threads, false)?;
    println!(
        "og bake lightmaps: {} scene(s) in {:.1} s",
        scenes.len(),
        started.elapsed().as_secs_f32()
    );
    Ok(())
}

/// A static model entity: its index, its asset, the asset's geometry hash
/// and per part its og-bake mesh and its vertex count.
type StaticModel = (usize, String, u64, Vec<(usize, usize)>);

fn add_part(
    scene: &mut Scene,
    render: &og_render::RenderScene,
    images: &mut BTreeMap<u32, usize>,
    (mesh, material, local): (MeshHandle, MaterialHandle, Mat4),
    world: Mat4,
    lightmapped: bool,
) -> Result<(usize, usize), String> {
    let data = render.mesh(mesh).ok_or("a model part without its mesh")?;
    let sm = render
        .standard_material(material)
        .copied()
        .unwrap_or_default();
    let mut image = |slot| -> Result<Option<usize>, String> {
        let Some(handle) = TextureHandle::from_slot(slot) else {
            return Ok(None);
        };
        if let Some(&index) = images.get(&slot) {
            return Ok(Some(index));
        }
        let texture = render
            .texture(handle)
            .ok_or_else(|| format!("missing RGBA texture in slot {slot}"))?;
        let rgb: [f32; 256] = std::array::from_fn(|i| match texture.color_space {
            ColorSpace::Srgb => og_core::color::srgb8_to_linear(i as u8),
            ColorSpace::Linear => i as f32 / 255.0,
        });
        let index = scene.images.len();
        scene.images.push(og_bake::Image {
            width: texture.width,
            height: texture.height,
            texels: texture
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&[r, g, b, a]| {
                    [
                        rgb[r as usize],
                        rgb[g as usize],
                        rgb[b as usize],
                        a as f32 / 255.0,
                    ]
                })
                .collect(),
        });
        images.insert(slot, index);
        Ok(Some(index))
    };
    let transforms = sm.uv_transforms();
    let emission = transforms[UvTransform::EMISSIVE];
    let uv = if sm.map == 0 {
        emission
    } else {
        transforms[UvTransform::MAP]
    };
    let uvs = |transform: UvTransform| {
        data.vertices
            .iter()
            .map(|v| Vec2::from(transform.apply(v.uv)))
            .collect()
    };
    scene.materials.push(Material {
        base_color: sm.color,
        base_map: image(sm.map)?,
        metallic: sm.metalness,
        emissive: sm.emissive * sm.emissiveIntensity,
        emissive_map: image(sm.emissiveMap)?,
        double_sided: sm.side == 2,
        alpha_cutoff: sm.alphaTest,
    });
    let m = world * local;
    let normal = m.inverse().transpose();
    scene.meshes.push(Mesh {
        positions: data
            .vertices
            .iter()
            .map(|v| m.transform_point3(Vec3::from(v.position)))
            .collect(),
        normals: data
            .vertices
            .iter()
            .map(|v| {
                normal
                    .transform_vector3(Vec3::from(v.normal))
                    .normalize_or(Vec3::Y)
            })
            .collect(),
        uvs: uvs(uv),
        emissive_uvs: if sm.emissiveMap != 0 && uv != emission {
            uvs(emission)
        } else {
            Vec::new()
        },
        colors: data
            .vertices
            .iter()
            .map(|v| Vec3::new(v.color[0], v.color[1], v.color[2]))
            .collect(),
        opacity: if sm.alphaTest > 0.0 {
            data.vertices
                .iter()
                .map(|v| v.color[3] * sm.opacity)
                .collect()
        } else {
            Vec::new()
        },
        indices: data.indices.clone(),
        material: scene.materials.len() - 1,
        lightmapped,
        ..Default::default()
    });
    Ok((scene.meshes.len() - 1, data.vertices.len()))
}

fn bake_scene(
    o: &Options,
    root: &Path,
    bundle: &Bundle,
    id: &str,
    s: &SceneDesc,
    sources: &BakeSources,
) -> Result<(), String> {
    let started = Instant::now();
    let world = world_transforms(s);
    let statics = statics(s);
    let (lights, sun) = lights(s, &world);
    let mut scene = Scene {
        lights,
        sun,
        sky: SkyModel::Constant(o.sky),
        ..Default::default()
    };
    // Per static entity: (entity, asset, per part: scene mesh index, vertex count).
    let mut baked_models: Vec<StaticModel> = Vec::new();
    // Each model has its own render scene and slot numbering, shared by its instances.
    let mut model_images = BTreeMap::new();
    for (e, ent) in s.entities.iter().enumerate() {
        let Some(asset) = &ent.instance else { continue };
        let (rscene, parts) = model_parts(bundle, asset)?;
        let geometry = og_cook::lightmap::geometry_hash(
            parts.parts.iter().filter_map(|&(m, _, _)| rscene.mesh(m)),
        );
        let lightmapped = statics.contains(&e);
        let mut entry = Vec::new();
        let images = model_images.entry(asset).or_default();
        for &part in &parts.parts {
            entry.push(
                add_part(&mut scene, &rscene, images, part, world[e], lightmapped)
                    .map_err(|err| format!("{asset}: {err}"))?,
            );
        }
        if lightmapped {
            baked_models.push((e, asset.clone(), geometry, entry));
        }
    }
    let lit: Vec<usize> = baked_models
        .iter()
        .flat_map(|(_, _, _, p)| p.iter().map(|(m, _)| *m))
        .collect();
    let mut file = LightmapFile {
        scene: id.to_string(),
        scene_hash: scene_hash(bundle, id),
        ..Default::default()
    };
    let mut pages_out: Vec<Vec<u16>> = Vec::new();
    let (mut width, mut height) = (1, 1);
    if !lit.is_empty() {
        let unwrap: Vec<UnwrapMesh> = lit
            .iter()
            .map(|&m| UnwrapMesh {
                positions: scene.meshes[m]
                    .positions
                    .iter()
                    .map(|p| p.to_array())
                    .collect(),
                normals: scene.meshes[m]
                    .normals
                    .iter()
                    .map(|n| n.to_array())
                    .collect(),
                indices: scene.meshes[m].indices.clone(),
            })
            .collect();
        let atlas = og_bake::unwrap(
            &unwrap,
            &PackSettings {
                texels_per_unit: o.texels,
                max_size: o.max_size,
                ..Default::default()
            },
        )?;
        let profile = if o.preview {
            BakeProfile::PreviewGpu {
                target_samples: o.samples,
                max_seconds: o.seconds,
                bounces: o.bounces,
                seed: 1,
            }
        } else {
            BakeProfile::CanonicalCpu {
                samples: o.samples,
                pass: 32,
                bounces: o.bounces,
                denoise: true,
                threads: o.threads,
                seed: 1,
            }
        };
        let lightmap =
            og_bake::lightmap::bake(&scene, &atlas, &lit, &profile, &mut |done, total, secs| {
                eprint!("\r{id}: {done}/{total} samples, {secs:.1} s   ");
            });
        eprintln!();
        file.samples = lightmap.samples;
        // The scene's HLOD proxies, lit by what was just baked.
        let mut groups = vec![(atlas.width, atlas.height, lightmap.pages.clone())];
        let proxies = light_proxies(bundle, id, &scene, &lit, &atlas, &lightmap.pages)?;
        groups.extend(proxies.iter().map(|g| (g.width, g.height, g.pages.clone())));
        // Every page at one size: the largest group's, each padded.
        width = groups.iter().map(|g| g.0).max().unwrap_or(1);
        height = groups.iter().map(|g| g.1).max().unwrap_or(1);
        let scale = |w: u32, h: u32| [w as f32 / width as f32, h as f32 / height as f32];
        // Each page's two layers (og_cook::lightmap::page_layers): its
        // irradiance, then its light's direction.
        pages_out = groups
            .iter()
            .flat_map(|(w, h, pages)| {
                pages.iter().flat_map(move |p| {
                    [&p.irradiance, &p.direction].map(|l| padded(l, *w, *h, width, height))
                })
            })
            .map(|p| {
                p.iter()
                    .flat_map(|t| t.map(og_cook::lightmap::f32_to_f16))
                    .collect()
            })
            .collect();
        let model_scale = scale(atlas.width, atlas.height);
        let mut k = 0;
        for (e, asset, geometry, parts) in &baked_models {
            let mut m = BakedModel {
                entity: s.entities[*e].name.clone(),
                asset: asset.clone(),
                hash: *geometry,
                parts: Vec::new(),
            };
            if m.entity.is_empty() {
                return Err(format!(
                    "{id}: a static model entity needs a name (entity \"<name>\" {{ ... }}) so its lightmap finds it"
                ));
            }
            for &(_, vertices) in parts {
                let a = &atlas.meshes[k];
                k += 1;
                m.parts.push(BakedPart {
                    vertices: vertices as u32,
                    xref: a.vertices.iter().map(|v| v.xref).collect(),
                    indices: a.indices.clone(),
                    uv: a
                        .vertices
                        .iter()
                        .map(|v| {
                            [
                                v.uv[0] / atlas.width as f32 * model_scale[0],
                                v.uv[1] / atlas.height as f32 * model_scale[1],
                                v.page as f32,
                            ]
                        })
                        .collect(),
                });
            }
            file.models.push(m);
        }
        let mut first = lightmap.pages.len() as f32;
        for g in proxies {
            let [su, sv] = scale(g.width, g.height);
            for mut m in g.models {
                for part in &mut m.parts {
                    for uv in &mut part.uv {
                        *uv = [uv[0] * su, uv[1] * sv, uv[2] + first];
                    }
                }
                file.models.push(m);
            }
            first += g.pages.len() as f32;
        }
    }
    if let Some(t) = table(s, "IrradianceRegion") {
        let shapes = table(s, "Volume");
        for (e, m) in world.iter().enumerate() {
            if t.get(e).is_none() {
                continue;
            }
            // Its box is the og.Volume on its entity, as the world's axes
            // bound it (the runtime's `present::probes`).
            let Some(shapes) = shapes.filter(|v| v.get(e).is_some()) else {
                eprintln!(
                    "og bake lightmaps: {id}: the IrradianceRegion on '{}' has no og.Volume, so no box: nothing baked for it",
                    s.entities[e].name
                );
                continue;
            };
            let shape = og_env::volume::Volume {
                size: vec3(shapes, e, "size", Vec3::ONE),
                radius: num(shapes, e, "radius", 0.0),
                fade: num(shapes, e, "fade", 0.0),
            };
            let (scale, quaternion, position) = m.to_scale_rotation_translation();
            let (min, max) = shape.bounds(&og_env::volume::Placement {
                position,
                quaternion,
                scale,
            });
            let desc = VolumeDesc {
                min,
                max,
                spacing: num(t, e, "spacing", 1.0).max(0.1),
            };
            let vol_profile = if o.preview {
                BakeProfile::PreviewGpu {
                    target_samples: o.samples.max(64),
                    max_seconds: o.seconds,
                    bounces: o.bounces,
                    seed: 1,
                }
            } else {
                BakeProfile::CanonicalCpu {
                    samples: o.samples.max(64),
                    pass: 32,
                    bounces: o.bounces,
                    denoise: true,
                    threads: o.threads,
                    seed: 1,
                }
            };
            let v = og_bake::volume::bake(&scene, &desc, &vol_profile);
            file.volumes.push(BakedVolume {
                entity: s.entities[e].name.clone(),
                min: v.min.to_array(),
                max: v.max.to_array(),
                counts: v.counts,
                probes: v.probes,
            });
        }
    }
    file.seconds = (started.elapsed().as_secs_f32() * 10.0).round() / 10.0;
    if pages_out.is_empty() {
        pages_out = vec![vec![0; 4]; 2];
    }
    let ktx2 = og_cook::lightmap::pages_to_ktx2(width, height, &pages_out);
    let text_path = write_source(root, bundle, &file, &ktx2, sources, o.preview)?;
    println!(
        "{id}: {} static model(s), {} page(s) of {width}x{height}, {} volume(s), {} samples, {:.1} s -> {}",
        file.models.len(),
        if lit.is_empty() {
            0
        } else {
            pages_out.len() / 2
        },
        file.volumes.len(),
        file.samples,
        file.seconds,
        text_path.display()
    );
    Ok(())
}

/// Capture bindings once for the whole bake, not once per scene in a world.
struct BakeSources {
    project: og_cook::cook::source_project::Project,
    index: og_cook::cook::source_index::Index,
    ids: std::collections::BTreeMap<String, String>,
}

impl BakeSources {
    fn open(root: &Path) -> Result<Self, String> {
        use og_cook::cook::{source_index::Index, source_project::Project};
        let project = Project::open(root).map_err(|e| e.to_string())?;
        let index = Index::open(root, &project).map_err(|e| e.to_string())?;
        let mut ids: std::collections::BTreeMap<_, _> =
            og_cook::cook::project_assets(root, &project)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|(id, output)| (output.asset, id))
                .collect();
        ids.extend(index.entries.keys().map(|id| (id.clone(), id.clone())));
        Ok(Self {
            project,
            index,
            ids,
        })
    }
}

/// Resolve physical scanned IDs through the same catalogue as cook; authored
/// IDs are already canonical. Never infer source IDs from filename extensions.
fn write_source(
    root: &Path,
    bundle: &Bundle,
    file: &LightmapFile,
    pages: &[u8],
    sources: &BakeSources,
    is_preview: bool,
) -> Result<std::path::PathBuf, String> {
    use serde_json::json;
    let BakeSources {
        project,
        index,
        ids,
    } = sources;
    let canonical = |id: &str| {
        ids.get(id)
            .cloned()
            .ok_or_else(|| format!("{id}: no canonical source binding"))
    };
    let scene = canonical(&file.scene)?;
    let (scene_module, stem) = scene.split_once('/').ok_or("scene has no source module")?;
    let existing = bundle
        .manifest()
        .lightmaps
        .get(&file.scene)
        .map(|id| {
            index
                .entries
                .get(id)
                .ok_or("lightmap source absent from index")
        })
        .transpose()?;
    let module = existing.map_or(scene_module, |e| e.module.as_str());
    let module_root = root.join(&project.modules[module].root);
    let pages_stem = if module == scene_module { stem } else { &scene };
    let pages_path = format!("assets/lightmaps/{pages_stem}.pages.ktx2");
    let data_path = format!("assets/lightmaps/{pages_stem}.bindings.bin");
    let path = if let Some(existing) = existing {
        root.join(&existing.file)
    } else {
        let path = module_root.join(format!("content/lightmaps/{stem}.ts"));
        if path.exists()
            || module_root.join(&pages_path).exists()
            || module_root.join(&data_path).exists()
        {
            return Err(format!(
                "{}: bake output already exists without a scene association",
                path.display()
            ));
        }
        path
    };
    let tree_id = og_cook::hlod::hlod_id(&file.scene);
    let proxies: std::collections::BTreeMap<_, _> = bundle
        .read(&tree_id)
        .ok()
        .and_then(|bytes| bundle.hlod(&tree_id, &bytes).ok())
        .map(|t| {
            (0..t.nodes.len())
                .map(|n| (og_cook::hlod::node_id(&file.scene, n), n))
                .collect()
        })
        .unwrap_or_default();
    file.validate(og_cook::lightmap::page_count(
        og_cook::lightmap::pages_from_ktx2(pages)?.2.len(),
    )?)?;
    // Dense buffers must not consume the TS source/node budgets of a large
    // region. Explicit little-endian reads keep the generated source portable.
    let mut data = Vec::new();
    let mut buffer = |kind: &str, bytes: Vec<u8>| {
        let offset = data.len();
        let count = bytes.len() / 4;
        data.extend(bytes);
        format!("{kind}({offset}, {count})")
    };
    let mut models = Vec::new();
    for model in &file.models {
        let asset = if model.entity.is_empty() {
            let node = proxies
                .get(&model.asset)
                .ok_or_else(|| format!("{}: not a generated scene proxy", model.asset))?;
            json!({"hlodProxy":node})
        } else {
            json!({"$ogRef":canonical(&model.asset)?})
        };
        let parts: Vec<_> = model
            .parts
            .iter()
            .map(|p| {
                let xref = buffer("u32", p.xref.iter().flat_map(|v| v.to_le_bytes()).collect());
                let indices = buffer(
                    "u32",
                    p.indices.iter().flat_map(|v| v.to_le_bytes()).collect(),
                );
                let uv = buffer(
                    "f32",
                    p.uv.iter()
                        .flatten()
                        .flat_map(|v| v.to_le_bytes())
                        .collect(),
                );
                format!(
                    "{{vertices:{},xref:{xref},indices:{indices},uv:{uv}}}",
                    p.vertices
                )
            })
            .collect();
        models.push(format!(
            "{{entity:{},asset:{asset},hash:\"{:016x}\",parts:[{}]}}",
            json!(model.entity),
            model.hash,
            parts.join(",\n")
        ));
    }
    let volumes: Vec<_> = file
        .volumes
        .iter()
        .map(|v| {
            let probes = buffer(
                "f32",
                v.probes
                    .iter()
                    .flatten()
                    .flatten()
                    .flat_map(|v| v.to_le_bytes())
                    .collect(),
            );
            format!(
                "{{entity:{},min:{},max:{},counts:{},probes:{probes}}}",
                json!(v.entity),
                json!(v.min),
                json!(v.max),
                json!(v.counts)
            )
        })
        .collect();
    let header = if is_preview {
        format!(
            "// {PREVIEW_MARKER} (PREVIEW ONLY — rejected by `og build`; re-bake without --preview)\n"
        )
    } else {
        String::new()
    };
    let text = format!(
        "{header}// Written by og bake lightmaps; bake again after scene or geometry edits.
import {{file, input}} from '@origingame/engine/author';
const bytes = input.bytes({});
const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
const u32 = (offset: number, count: number) => Uint32Array.from({{length:count}}, (_, i) => view.getUint32(offset + i * 4, true));
const f32 = (offset: number, count: number) => Float32Array.from({{length:count}}, (_, i) => view.getFloat32(offset + i * 4, true));
export default file.lightmap({{
  scene: {}, sceneHash: \"{:016x}\", pages: {}, samples: {}, seconds: {},
  models: [{}],
  volumes: [{}]
}});
",
        json!(data_path), json!({"$ogRef":scene}), file.scene_hash, json!(pages_path),
        file.samples, file.seconds, models.join(",\n"), volumes.join(",\n")
    );
    let binary = module_root.join(&pages_path);
    std::fs::create_dir_all(binary.parent().ok_or("pages have no directory")?)
        .map_err(|e| e.to_string())?;
    std::fs::create_dir_all(path.parent().ok_or("lightmap has no directory")?)
        .map_err(|e| e.to_string())?;
    std::fs::write(module_root.join(data_path), data).map_err(|e| e.to_string())?;
    std::fs::write(binary, pages).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

/// A lightmap's texel on a proxy covers this many times its node's error:
/// indirect light changes slowly, and a proxy is drawn where its error is
/// under a pixel, so a texel is a few pixels across.
const PROXY_TEXEL_ERRORS: f32 = 4.0;

/// A proxy in the scene's space, with what its entry names.
struct ProxyMesh {
    id: String,
    hash: u64,
    vertices: usize,
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    indices: Vec<u32>,
}

/// One level's proxies lit: their pages and their entries (uvs on their
/// own pages, 0..1 of `width` × `height`, page from 0).
struct LitProxies {
    width: u32,
    height: u32,
    pages: Vec<LightmapPage>,
    models: Vec<BakedModel>,
}

/// Scene `id`'s HLOD proxies lit by its static
/// models' bake: per level of the tree its proxies are charted at
/// [`PROXY_TEXEL_ERRORS`] of the level's error a texel, and each texel
/// takes the irradiance the models' lightmap holds where the proxy stands
/// for them (og-bake's `transfer`, reading the pages as a base colour map
/// through the models' lightmap uvs) and the direction it arrives from (the
/// direction layers, read as an emissive map: signed, linear). Each proxy
/// is an entry keyed by its
/// asset (`<scene>#hlod-<n>`, no entity), with its geometry hash, which
/// og-runtime's HLOD reads.
fn light_proxies(
    bundle: &Bundle,
    id: &str,
    scene: &Scene,
    lit: &[usize],
    atlas: &og_bake::Atlas,
    pages: &[LightmapPage],
) -> Result<Vec<LitProxies>, String> {
    use og_bake::transfer::{Mips, Source, Surface, Target, TransferSettings, transfer};
    let tree_id = og_cook::hlod::hlod_id(id);
    let Ok(bytes) = bundle.read(&tree_id) else {
        return Ok(Vec::new());
    };
    let tree = bundle
        .hlod(&tree_id, &bytes)
        .map_err(|e| format!("{tree_id}: {e}"))?;
    // The models as the transfer reads them: per lit mesh and page, its
    // triangles with their lightmap uvs, a surface per page: the
    // irradiance its base colour, the direction its emission.
    let image = |layer: &[[f32; 4]]| {
        Mips::new(og_bake::Image {
            width: atlas.width,
            height: atlas.height,
            texels: layer.iter().map(|t| [t[0], t[1], t[2], 1.0]).collect(),
        })
    };
    let images: Vec<Mips> = pages
        .iter()
        .map(|p| image(&p.irradiance))
        .chain(pages.iter().map(|p| image(&p.direction)))
        .collect();
    let surfaces: Vec<Surface> = (0..pages.len())
        .map(|p| Surface {
            base_map: Some(p),
            emissive: Vec3::ONE,
            emissive_map: Some(pages.len() + p),
            ..Default::default()
        })
        .collect();
    let mut sources: Vec<Mesh> = Vec::new();
    for (k, &m) in lit.iter().enumerate() {
        let (mesh, charted) = (&scene.meshes[m], &atlas.meshes[k]);
        for page in 0..pages.len() as u32 {
            let indices: Vec<u32> = charted
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|t| charted.vertices[t[0] as usize].page == page)
                .flatten()
                .copied()
                .collect();
            if indices.is_empty() {
                continue;
            }
            let v = &charted.vertices;
            sources.push(Mesh {
                positions: v.iter().map(|v| mesh.positions[v.xref as usize]).collect(),
                normals: v.iter().map(|v| mesh.normals[v.xref as usize]).collect(),
                uvs: v
                    .iter()
                    .map(|v| Vec2::new(v.uv[0] / atlas.width as f32, v.uv[1] / atlas.height as f32))
                    .collect(),
                indices,
                material: page as usize,
                ..Default::default()
            });
        }
    }
    let refs: Vec<&Mips> = images.iter().collect();
    let source = Source {
        meshes: &sources,
        surfaces: &surfaces,
        images: &refs,
    };
    let mut out = Vec::new();
    let levels = tree
        .nodes
        .iter()
        .map(|n| n.level)
        .max()
        .map_or(0, |l| l + 1);
    for level in 0..levels {
        // A node over cells stands for other scenes' models, which this
        // bake did not light: it draws unbaked.
        let nodes: Vec<usize> = (0..tree.nodes.len())
            .filter(|&n| tree.nodes[n].level == level && tree.cells_under(n).next().is_none())
            .collect();
        if nodes.is_empty() {
            continue;
        }
        // Each node's proxy in the scene's space, and what its entry needs.
        let mut meshes: Vec<ProxyMesh> = Vec::new();
        for &n in &nodes {
            let pid = og_cook::hlod::node_id(id, n);
            let (rscene, parts) = model_parts(bundle, &pid)?;
            let hash = og_cook::lightmap::geometry_hash(
                parts.parts.iter().filter_map(|&(m, _, _)| rscene.mesh(m)),
            );
            let &[(mesh, _, local)] = parts.parts.as_slice() else {
                return Err(format!("{pid}: a proxy has one part"));
            };
            let data = rscene.mesh(mesh).ok_or("a proxy without its mesh")?;
            let normal = local.inverse().transpose();
            meshes.push(ProxyMesh {
                id: pid,
                hash,
                vertices: data.vertices.len(),
                positions: data
                    .vertices
                    .iter()
                    .map(|v| local.transform_point3(Vec3::from(v.position)))
                    .collect(),
                normals: data
                    .vertices
                    .iter()
                    .map(|v| {
                        normal
                            .transform_vector3(Vec3::from(v.normal))
                            .normalize_or(Vec3::Y)
                    })
                    .collect(),
                indices: data.indices.clone(),
            });
        }
        let error = nodes
            .iter()
            .map(|&n| tree.nodes[n].error)
            .fold(0.0f32, f32::max)
            .max(tree.error * (1u32 << level.min(20)) as f32);
        let texel = error * PROXY_TEXEL_ERRORS;
        let charted = og_bake::unwrap(
            &meshes
                .iter()
                .map(|m| UnwrapMesh {
                    positions: m.positions.iter().map(|p| p.to_array()).collect(),
                    normals: m.normals.iter().map(|n| n.to_array()).collect(),
                    indices: m.indices.clone(),
                })
                .collect::<Vec<_>>(),
            &PackSettings {
                texels_per_unit: 1.0 / texel,
                max_size: 1024,
                ..Default::default()
            },
        )?;
        let mut lit_pages = Vec::new();
        for page in 0..charted.pages {
            // Every proxy's triangles on this page, as one target.
            let (mut positions, mut normals, mut uvs, mut indices) =
                (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for (m, a) in meshes.iter().zip(&charted.meshes) {
                let base = positions.len() as u32;
                for v in &a.vertices {
                    positions.push(m.positions[v.xref as usize]);
                    normals.push(m.normals[v.xref as usize]);
                    uvs.push(Vec2::from(v.uv));
                }
                indices.extend(
                    a.indices
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .filter(|t| a.vertices[t[0] as usize].page == page)
                        .flatten()
                        .map(|&i| i + base),
                );
            }
            let drawn = transfer(
                source,
                Target {
                    positions: &positions,
                    normals: &normals,
                    tangents: &[],
                    uvs: &uvs,
                    indices: &indices,
                },
                &TransferSettings {
                    width: charted.width,
                    height: charted.height,
                    reach: error * 1.25 + texel * 0.5,
                    samples: 2,
                    texel,
                },
            );
            lit_pages.push(LightmapPage {
                irradiance: drawn.base,
                direction: drawn.emissive,
            });
        }
        let models = meshes
            .iter()
            .zip(&charted.meshes)
            .map(|(m, a)| BakedModel {
                entity: String::new(),
                asset: m.id.clone(),
                hash: m.hash,
                parts: vec![BakedPart {
                    vertices: m.vertices as u32,
                    xref: a.vertices.iter().map(|v| v.xref).collect(),
                    indices: a.indices.clone(),
                    uv: a
                        .vertices
                        .iter()
                        .map(|v| {
                            [
                                v.uv[0] / charted.width as f32,
                                v.uv[1] / charted.height as f32,
                                v.page as f32,
                            ]
                        })
                        .collect(),
                }],
            })
            .collect();
        out.push(LitProxies {
            width: charted.width,
            height: charted.height,
            pages: lit_pages,
            models,
        });
    }
    Ok(out)
}

/// `page`, `w` × `h` texels, at the top left of a `width` × `height` page
/// (the rest black).
fn padded(page: &[[f32; 4]], w: u32, h: u32, width: u32, height: u32) -> Vec<[f32; 4]> {
    let mut out = vec![[0.0; 4]; (width * height) as usize];
    for y in 0..h as usize {
        let row = &page[y * w as usize..(y + 1) * w as usize];
        out[y * width as usize..y * width as usize + w as usize].copy_from_slice(row);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_bake::trace::Tracer;
    use og_render_data::{MeshData, StandardMaterial, TextureData, Vertex};

    fn triangle(render: &mut og_render::RenderScene) -> MeshHandle {
        render.add_mesh(MeshData {
            vertices: [[0.0, 0.0], [2.0, 0.0], [0.0, 2.0]]
                .into_iter()
                .map(|[x, y]| Vertex {
                    position: [x, y, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    uv: [x * 0.5, y],
                    color: [1.0, 0.5, 1.0, 0.5],
                    ..Default::default()
                })
                .collect(),
            indices: vec![0, 1, 2],
        })
    }

    #[test]
    fn transformed_texels_drive_cpu_bounce_and_cutout_shadows() {
        let mut render = og_render::RenderScene::new();
        let mesh = triangle(&mut render);
        let map = render.add_texture(TextureData {
            width: 2,
            height: 2,
            rgba: vec![255, 255, 255, 127, 128, 255, 0, 128, 0, 0, 0, 0, 0, 0, 0, 0],
            color_space: ColorSpace::Srgb,
            ..Default::default()
        });
        let emission = render.add_texture(TextureData {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 0, 255, 255],
            color_space: ColorSpace::Linear,
            ..Default::default()
        });
        let material = render.add_standard_material(StandardMaterial {
            color: Vec3::new(0.5, 1.0, 1.0),
            map: map.slot(),
            mapOffset: Vec2::new(0.5, 0.0),
            mapRepeat: Vec2::new(2.0, 1.0),
            emissive: Vec3::ONE,
            emissiveMap: emission.slot(),
            emissiveMapOffset: Vec2::new(0.125, 0.0),
            opacity: 0.5,
            alphaTest: 0.125,
            ..Default::default()
        });
        let mut scene = Scene::default();
        add_part(
            &mut scene,
            &render,
            &mut BTreeMap::new(),
            (mesh, material, Mat4::IDENTITY),
            Mat4::IDENTITY,
            true,
        )
        .unwrap();
        let tracer = Tracer::new(&scene, 1);
        // UV (.75,.25) just passes: 128/255 × vertex .5 × material .5.
        let solid = Vec3::new(0.25, 0.25, 1.0);
        let (_, hit) = tracer.hit(solid, Vec3::NEG_Z).unwrap();
        assert!(
            hit.albedo
                .abs_diff_eq(Vec3::new(0.10793025, 0.5, 0.0), 1e-6)
        );
        // Emission samples u = .25 here, and 1/3 + 1/8 at the MIS centroid.
        assert_eq!(hit.emissive, Vec3::X);
        let light = tracer.emissive.sample(0.0, Vec2::ZERO).unwrap();
        assert!(
            light
                .emissive
                .abs_diff_eq(Vec3::new(7.0, 0.0, 5.0) / 12.0, 1e-6)
        );
        assert!(tracer.occluded(solid, Vec3::NEG_Z, 2.0));
        // UV (1.25,.25) wraps to the adjacent 127/255 texel, just below cutoff.
        let hole = Vec3::new(0.75, 0.25, 1.0);
        assert!(tracer.hit(hole, Vec3::NEG_Z).is_none());
        assert!(!tracer.occluded(hole, Vec3::NEG_Z, 2.0));
    }

    #[test]
    fn emission_uses_its_own_uv_without_a_base_map_and_shares_linear_texels() {
        let mut render = og_render::RenderScene::new();
        let mesh = triangle(&mut render);
        let map = render.add_texture(TextureData {
            width: 2,
            height: 1,
            rgba: vec![0, 0, 0, 255, 128, 0, 0, 0],
            color_space: ColorSpace::Linear,
            ..Default::default()
        });
        let material = render.add_standard_material(StandardMaterial {
            emissive: Vec3::ONE,
            emissiveIntensity: 2.0,
            emissiveMap: map.slot(),
            emissiveMapOffset: Vec2::new(0.5, 0.0),
            ..Default::default()
        });
        let mut scene = Scene::default();
        let mut images = BTreeMap::new();
        for offset in [Vec3::ZERO, Vec3::X * 3.0] {
            add_part(
                &mut scene,
                &render,
                &mut images,
                (mesh, material, Mat4::IDENTITY),
                Mat4::from_translation(offset),
                true,
            )
            .unwrap();
        }
        assert_eq!(scene.images.len(), 1);
        let tracer = Tracer::new(&scene, 1);
        let (_, hit) = tracer.hit(Vec3::new(3.5, 0.25, 1.0), Vec3::NEG_Z).unwrap();
        assert_eq!(hit.emissive, Vec3::new(256.0 / 255.0, 0.0, 0.0));
    }
}
