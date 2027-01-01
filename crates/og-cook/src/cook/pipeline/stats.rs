//! Diagnostics as data (`og cook --report`, `og doctor --project`):
//! what each cooked asset holds — triangles and
//! vertices per LOD, textures with their sizes and encodings, bones and
//! clips, bytes cooked — read back from `cooked/` through the runtime's own
//! loaders, and the project's budgets (`budgets { }` in `project.ts`)
//! checked against it. The report is JSON, deterministic for the same
//! `cooked/` (no times but the cook's own, kept apart in `cookMs`).
//!
//! ```text
//! budgets {
//!   triangles 1000000    # per model, LOD 0: what a near copy draws
//!   vertices 1000000     # per model, every LOD: what GPU memory holds
//!   textureSize 4096     # the longer side of any texture
//!   bones 512            # joints of a skin
//!   clips 256            # animation clips of a model
//!   assetBytes 67108864  # cooked bytes of one source asset
//!   totalBytes 2147483648 # cooked bytes of the project
//!   soundSeconds 600     # the length of one sound
//!   videoSeconds 300     # the length of one video
//!   navPolygons 65536    # polygons of one navmesh
//!   sceneEntities 100000 # entities one scene spawns
//!   emitterParticles 131072 # max particles of one emitter
//!   bvhShare 30          # percent of a model's blob its raycast BVH may be
//!   gpuBytes 2147483648  # GPU bytes of the project's textures and models loaded at once
//! }
//! ```
//!
//! The defaults are what a desktop GPU and a streamed download carry, far
//! under what the engine itself holds (32-bit indices, 16-bit joint
//! indices, 2^20 particles an emitter). A project for phones writes its own
//! lower `budgets { }`.
//!
//! Every budget but `bvhShare` is a limit: an asset over it is flagged
//! (`flags`, an error for `og doctor --project`). `bvhShare` is a warning
//! (`warnings`): a model whose cooked raycast BVH is over that share of its
//! blob, and at least [`BVH_WARN_BYTES`], pays for a BVH a game that never
//! raycasts against it can drop with `model { raycast false }`. The 30 %
//! default is calibrated from the repository's models: small ones sit at 6 to 25 %,
//! and large ones that cost a download at 26 to 49 % (e.g. dropship 38.6 %, 108,384 B).
//!
//! Every output type has its own figures in the report: a sound its
//! seconds, channels, rate and chunks; a font its glyphs, kerning pairs and
//! atlas pages; a scene its entities and components; a navmesh its tiles,
//! polygons and vertices; a timeline its tracks and seconds; a
//! string table, a behaviour, a tileset, a tilemap, a rig, a flipbook, a
//! shader, a post pass, an emitter, a look, a palette, a LUT, an
//! environment map, a video, a terrain and a stream pack theirs.

use super::Report;
use crate::format::{self, codec, kind};
use crate::runtime::Bundle;
use og_ai::nav::cooked::BundleNav;
use og_anim::cooked::BundleAnim;
use serde_json::{Value, json};
use std::path::Path;

/// The limits a project's assets are held to. Every field has a default
/// (`Budgets::default`); `budgets { }` in project.ts moves any of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Budgets {
    /// LOD 0 triangles of one model.
    pub triangles: u64,
    /// Vertices of one model, every LOD together: all of them are in GPU
    /// memory.
    pub vertices: u64,
    /// The longer side of a texture: 4096, what every WebGPU device draws
    /// (the Compatibility tier's guaranteed size; core guarantees 8192).
    pub texture_size: u64,
    /// Joints of one skin.
    pub bones: u64,
    /// Animation clips of one model.
    pub clips: u64,
    /// Cooked bytes of one source asset.
    pub asset_bytes: u64,
    /// Cooked bytes of the whole project.
    pub total_bytes: u64,
    /// Seconds of one sound (a long track belongs streamed, in chunks).
    pub sound_seconds: u64,
    /// Seconds of one video.
    pub video_seconds: u64,
    /// Polygons of one navmesh.
    pub nav_polygons: u64,
    /// Entities of one scene.
    pub scene_entities: u64,
    /// `max_particles` of one emitter.
    pub emitter_particles: u64,
    /// The percent of a model's blob its raycast BVH may take before the
    /// report warns (a warning, not a flag; the module's documentation).
    pub bvh_share: u64,
    /// The GPU memory the whole project's textures and models would take
    /// loaded at once ([`gpu_bytes`]): 2 GiB by default, a quarter of a
    /// desktop card's 8 GB; streaming groups hold what is resident under
    /// it (og.stream.setBudget). A project for phones writes 256 MiB, what
    /// a phone's browser gives a page's WebGPU beside the page itself (iOS
    /// Safari ends a tab at about 1.5 GB in all). The renderer's own
    /// targets come on top; the running count is ProbeMemory.gpu.
    pub gpu_bytes: u64,
}

/// The smallest BVH the report warns about, whatever its share: below it
/// a model's BVH costs less than a 64×64 RGBA texture.
pub const BVH_WARN_BYTES: u64 = 16 * 1024;

impl Default for Budgets {
    fn default() -> Budgets {
        Budgets {
            triangles: 1_000_000,
            vertices: 1_000_000,
            texture_size: 4096,
            bones: 512,
            clips: 256,
            asset_bytes: 64 << 20,
            total_bytes: 2 << 30,
            sound_seconds: 600,
            video_seconds: 300,
            nav_polygons: 65_536,
            scene_entities: 100_000,
            emitter_particles: 131_072,
            bvh_share: 30,
            gpu_bytes: 2 << 30,
        }
    }
}

impl Budgets {
    pub fn to_json(&self) -> Value {
        json!({
            "triangles": self.triangles,
            "vertices": self.vertices,
            "textureSize": self.texture_size,
            "bones": self.bones,
            "clips": self.clips,
            "assetBytes": self.asset_bytes,
            "totalBytes": self.total_bytes,
            "soundSeconds": self.sound_seconds,
            "videoSeconds": self.video_seconds,
            "navPolygons": self.nav_polygons,
            "sceneEntities": self.scene_entities,
            "emitterParticles": self.emitter_particles,
            "bvhShare": self.bvh_share,
            "gpuBytes": self.gpu_bytes,
        })
    }

    /// The budgets a report recorded (its `budgets`); defaults for a
    /// missing key.
    pub fn from_input(b: Option<&crate::cook::source_schemas::project::Budgets>) -> Budgets {
        let d = Budgets::default();
        let Some(b) = b else {
            return d;
        };
        Budgets {
            triangles: b.triangles.unwrap_or(d.triangles),
            vertices: b.vertices.unwrap_or(d.vertices),
            texture_size: b.texture_size.unwrap_or(d.texture_size),
            bones: b.bones.unwrap_or(d.bones),
            clips: b.clips.unwrap_or(d.clips),
            asset_bytes: b.asset_bytes.unwrap_or(d.asset_bytes),
            total_bytes: b.total_bytes.unwrap_or(d.total_bytes),
            sound_seconds: b.sound_seconds.unwrap_or(d.sound_seconds),
            video_seconds: b.video_seconds.unwrap_or(d.video_seconds),
            nav_polygons: b.nav_polygons.unwrap_or(d.nav_polygons),
            scene_entities: b.scene_entities.unwrap_or(d.scene_entities),
            emitter_particles: b.emitter_particles.unwrap_or(d.emitter_particles),
            bvh_share: b.bvh_share.unwrap_or(d.bvh_share),
            gpu_bytes: b.gpu_bytes.unwrap_or(d.gpu_bytes),
        }
    }
}

fn codec_name(c: u32) -> &'static str {
    match c {
        codec::ETC1S => "etc1s",
        codec::UASTC => "uastc",
        codec::RGBA8 => "rgba8",
        _ => "unknown",
    }
}

fn kind_name(k: u32) -> &'static str {
    match k {
        kind::COLOR => "color",
        kind::NORMAL => "normal",
        kind::LINEAR => "linear",
        kind::SINGLE => "single",
        kind::MSDF => "msdf",
        kind::PIXEL => "pixel",
        _ => "unknown",
    }
}

/// For in-place locomotion the controller must cancel the low toes' velocity.
/// Report signed model-space motion, not a gait classification: even a swim
/// clip has a lowest toe, and a root-motion walk can have stationary feet.
fn low_toe_motion(skeleton: &og_anim::SkeletonAsset, clips: &[og_anim::ClipAsset]) -> Value {
    const BAND: f32 = 0.035;
    let map = og_anim::HumanoidMap::detect(skeleton);
    let (Some(left), Some(right)) = (map.node("leftToes"), map.node("rightToes")) else {
        return Value::Null;
    };
    let mut rows = Vec::new();
    let mut matrices = Vec::new();
    for clip in clips.iter().filter(|c| c.duration > 0.) {
        let binding = og_anim::bind(skeleton, clip);
        let mut pose = og_anim::Pose::rest(skeleton);
        let mut lowest = [f32::MAX; 2];
        let samples: Vec<_> = (0..clip.frames)
            .map(|i| {
                let t = (i as f32 / clip.rate).min(clip.duration);
                og_anim::sample(skeleton, clip, &binding, t, og_anim::NONE, &mut pose);
                skeleton.model_matrices_into(&pose.nodes, &mut matrices);
                let toes = [left, right].map(|node| matrices[node as usize].w_axis.truncate());
                for side in 0..2 {
                    lowest[side] = lowest[side].min(toes[side].y);
                }
                (t, toes)
            })
            .collect();
        let mut speeds = Vec::new();
        for ((t0, a), (t1, b)) in samples.iter().zip(samples.iter().skip(1)) {
            for side in 0..2 {
                if t1 > t0 && a[side].y.max(b[side].y) <= lowest[side] + BAND {
                    speeds.push((b[side].z - a[side].z) / (t1 - t0));
                }
            }
        }
        speeds.sort_unstable_by(f32::total_cmp);
        let quartiles = [1, 2, 3].map(|q| speeds.get(speeds.len() * q / 4).copied());
        rows.push(
            json!({"clip": clip.name, "seconds": clip.duration, "intervals": speeds.len(),
            "velocityZMetresPerSecond": quartiles}),
        );
    }
    json!({"withinMetresOfEachMinimum": BAND, "percentiles": [25,50,75], "clips": rows})
}

/// Count distinct LOD 0 positions within each primitive. A shared point can
/// have many texture coordinates without needing a hard shading edge.
fn shading_stats(model: &crate::runtime::CookedModel) -> Value {
    let (mut positions, mut uv_splits, mut normal_splits, mut both) = (0usize, 0, 0, 0);
    for p in &model.primitives {
        let mut points = std::collections::HashMap::new();
        let lod = p.lods[0];
        for &i in &p.indices[lod.first..lod.first + lod.count] {
            let v = &p.vertices[i as usize];
            let key = v.position.map(|x| (x + 0.0).to_bits());
            let (first, uv, normal) = points.entry(key).or_insert((v, false, false));
            *uv |= first.uv != v.uv;
            *normal |= first.normal != v.normal;
        }
        positions += points.len();
        for (_, uv, normal) in points.into_values() {
            uv_splits += usize::from(uv);
            normal_splits += usize::from(normal);
            both += usize::from(uv && normal);
        }
    }
    json!({"positions": positions, "uvSplits": uv_splits, "normalSplits": normal_splits, "normalSplitsAtUvSeams": both})
}

/// What one source asset's outputs hold, read from `cooked/`.
fn asset_stats(bundle: &Bundle, outputs: &[(String, String, u64)]) -> Value {
    let mut model = Value::Null;
    let mut textures = Vec::new();
    let mut animation = Value::Null;
    let mut lightmap = Value::Null;
    let mut others = serde_json::Map::new();
    let mut unread = Vec::new();
    for (id, ty, bytes) in outputs {
        let read = match ty.as_str() {
            "og.Model" => bundle.load_model(id).map(|m| {
                let lods = m.primitives.iter().map(|p| p.lods.len()).max().unwrap_or(0);
                // The raycast BVHs' sections in the blob, compressed
                // (`model { raycast false }`: a few bytes).
                let bvh = bundle
                    .read(id)
                    .ok()
                    .and_then(|b| {
                        let blob = og_blob::Blob::parse(b.as_slice(), id).ok()?;
                        let n = blob.raw_opt("bvh_nodes")?.len() + blob.raw_opt("bvh_tris")?.len();
                        Some(n as u64)
                    })
                    .unwrap_or(0);
                let per_lod: Vec<u64> = (0..lods)
                    .map(|l| {
                        m.primitives
                            .iter()
                            .map(|p| p.triangle_count(l) as u64)
                            .sum()
                    })
                    .collect();
                // Each level's error: the largest of its primitives', in the
                // model's units (og-render's `lod` draws a level while it
                // projects to less than a pixel).
                let lod_errors: Vec<f32> = (0..lods)
                    .map(|l| {
                        m.primitives
                            .iter()
                            .map(|p| p.lods[l.min(p.lods.len() - 1)].error)
                            .fold(0.0, f32::max)
                    })
                    .collect();
                // What the default scene draws: every placed primitive (a
                // part), and the distinct primitives among them (a draw:
                // the renderer batches a primitive's placements into one
                // instanced draw).
                let mut drawn = std::collections::BTreeSet::new();
                let mut parts = 0usize;
                if let Some(s) = m.default_scene {
                    for n in m.scene_nodes(s) {
                        if let Some(mesh) = m.nodes[n].mesh {
                            for p in m.meshes[mesh].primitives.clone() {
                                parts += 1;
                                drawn.insert(p);
                            }
                        }
                    }
                }
                model = json!({
                    "triangles": per_lod.first().copied().unwrap_or(0),
                    "parts": parts,
                    "draws": drawn.len(),
                    "vertices": m.primitives.iter().map(|p| p.vertices.len() as u64).sum::<u64>(),
                    "lods": per_lod,
                    "lodErrors": lod_errors,
                    "lod0Shading": shading_stats(&m),
                    "meshes": m.meshes.len(),
                    "primitives": m.primitives.len(),
                    "materials": m.materials.len(),
                    "nodes": m.nodes.len(),
                    "bytes": bytes,
                    "bvhBytes": bvh,
                    // Percent of the model's blob, to a tenth.
                    "bvhShare": (bvh as f64 * 1000.0 / (*bytes).max(1) as f64).round() / 10.0,
                });
            }),
            "og.Texture" => bundle.load_texture(id).map(|t| {
                // What it loads as: a block format, or RGBA8 (lossless, or
                // not in whole 4x4 blocks).
                let block = t.meta.codec != codec::RGBA8 && t.whole_blocks();
                textures.push(json!({
                    "id": id,
                    "width": t.meta.width,
                    "height": t.meta.height,
                    "levels": t.meta.levels,
                    "format": codec_name(t.meta.codec),
                    "gpu": if block { "block" } else { "rgba8" },
                    "kind": kind_name(t.meta.kind),
                    "alpha": t.meta.has_alpha != 0,
                }));
            }),
            "og.Animation" => bundle.load_animation(id).map(|a| {
                let bones = a
                    .skeleton
                    .skins
                    .iter()
                    .map(|s| s.joints.len())
                    .max()
                    .unwrap_or(0);
                animation = json!({
                    "bones": bones,
                    "nodes": a.skeleton.nodes.len(),
                    "skins": a.skeleton.skins.len(),
                    "clips": a.clips.iter().map(|c| c.name.clone()).collect::<Vec<_>>(),
                    "lowToeMotion": low_toe_motion(&a.skeleton, &a.clips),
                    "morphTargets": a.morphs.len(),
                });
            }),
            "og.Lightmap" => bundle.load_lightmap(id).map(|l| {
                lightmap = json!({
                    "scene": l.file.scene,
                    "models": l.file.models.len(),
                    "pages": l.pages.len() / 2,
                    "width": l.width,
                    "height": l.height,
                    "format": "rgba16f",
                    "volumes": l.file.volumes.len(),
                    "probes": l.file.volumes.iter().map(|v| v.probes.len()).sum::<usize>(),
                    "samples": l.file.samples,
                    "bakeSeconds": l.file.seconds,
                });
            }),
            _ => {
                match other_stats(bundle, id, ty) {
                    Ok(Some((key, v))) => {
                        others.entry(key).or_insert(v);
                    }
                    Ok(None) => {}
                    Err(e) => unread.push(format!("{id}: {e}")),
                }
                Ok(())
            }
        };
        if let Err(e) = read {
            unread.push(format!("{id}: {e}"));
        }
    }
    let mut out = serde_json::Map::new();
    if !model.is_null() {
        out.insert("model".into(), model);
    }
    if !textures.is_empty() {
        out.insert("textures".into(), Value::Array(textures));
    }
    if !animation.is_null() {
        out.insert("animation".into(), animation);
    }
    if !lightmap.is_null() {
        out.insert("lightmap".into(), lightmap);
    }
    out.extend(others);
    if !unread.is_empty() {
        out.insert("unread".into(), json!(unread));
    }
    Value::Object(out)
}

/// Rounds to a thousandth (seconds, sizes in metres).
fn milli(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// Bins of a generated terrain's height histogram, over its height range.
pub const TERRAIN_HISTOGRAM_BINS: usize = 16;

/// A generated terrain's figures for a reviewer: its heights' histogram
/// (samples per bin of [`TERRAIN_HISTOGRAM_BINS`] over `heightRange`), the
/// share of its samples above the sea, its sea level and its rivers' length.
fn generated_terrain(bundle: &Bundle, id: &str, t: &format::TerrainMeta) -> Result<Value, String> {
    let field = bundle
        .load_terrain(id)
        .and_then(|c| c.field())
        .map_err(|e| e.to_string())?;
    let span = (t.height_max - t.height_min).max(f32::MIN_POSITIVE);
    let mut bins = [0u64; TERRAIN_HISTOGRAM_BINS];
    for h in field.heights.iter() {
        let b = ((h - t.height_min) / span * TERRAIN_HISTOGRAM_BINS as f32) as usize;
        bins[b.min(TERRAIN_HISTOGRAM_BINS - 1)] += 1;
    }
    let sea = (t.sea != 0).then_some(t.sea_level);
    let land = match sea {
        Some(s) => {
            field.heights.iter().filter(|h| **h > s).count() as f64 / field.heights.len() as f64
        }
        None => 1.0,
    };
    Ok(json!({
        "histogram": bins,
        "landFraction": milli(land),
        "seaLevel": sea.map(|s| milli(s as f64)),
        "riverLength": milli(t.river_length as f64),
    }))
}

/// Writes each generated terrain's height map (16-bit grey over its
/// height range) and control map (RGBA, as cooked) as PNGs under `dir`
/// (`terrain-maps/<id>.height.png`, `.control.png`, the id's slashes as
/// `_`), for a reviewer's eyes, and names them in the report's
/// `terrain.generated.maps` (relative to `dir`). Never under the
/// project's `assets/`: the cook would take them for sources.
pub fn write_terrain_maps(report: &mut Value, cooked: &Path, dir: &Path) -> Result<(), String> {
    if let Some(project) = cooked.parent()
        && std::path::absolute(dir)
            .unwrap_or_else(|_| dir.to_path_buf())
            .starts_with(std::path::absolute(project.join("assets")).unwrap_or_default())
    {
        return Err(format!(
            "{}: the terrain maps are for review, not sources: write the report outside assets/",
            dir.display()
        ));
    }
    let Ok(bundle) = Bundle::open(cooked) else {
        return Ok(());
    };
    let Some(assets) = report["assets"].as_array_mut() else {
        return Ok(());
    };
    for a in assets {
        if a["terrain"]["generated"].is_null() {
            continue;
        }
        let Some(id) = a["outputs"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|o| o["type"] == "og.Terrain")
            .and_then(|o| o["id"].as_str())
            .map(str::to_owned)
        else {
            continue;
        };
        let field = bundle
            .load_terrain(&id)
            .and_then(|c| c.field())
            .map_err(|e| format!("{id}: {e}"))?;
        let maps = dir.join("terrain-maps");
        std::fs::create_dir_all(&maps).map_err(|e| format!("{}: {e}", maps.display()))?;
        let stem = id.replace('/', "_");
        let (lo, hi) = field.range();
        let span = (hi - lo).max(f32::MIN_POSITIVE);
        let grey: Vec<u16> = field
            .heights
            .iter()
            .map(|h| ((h - lo) / span * 65535.0).round().clamp(0.0, 65535.0) as u16)
            .collect();
        let height = format!("terrain-maps/{stem}.height.png");
        image::ImageBuffer::<image::Luma<u16>, Vec<u16>>::from_raw(field.columns, field.rows, grey)
            .ok_or("the height map's size")?
            .save(dir.join(&height))
            .map_err(|e| format!("{height}: {e}"))?;
        let mut written = vec![json!(height)];
        if let Some(c) = &field.control {
            // One PNG per page of four layers: `.control.png`, then `.control-1.png`, ...
            for p in 0..c.pages() {
                let control = if p == 0 {
                    format!("terrain-maps/{stem}.control.png")
                } else {
                    format!("terrain-maps/{stem}.control-{p}.png")
                };
                image::RgbaImage::from_raw(c.width, c.height, c.page(p).rgba.to_vec())
                    .ok_or("the control map's size")?
                    .save(dir.join(&control))
                    .map_err(|e| format!("{control}: {e}"))?;
                written.push(json!(control));
            }
        }
        a["terrain"]["generated"]["maps"] = Value::Array(written);
    }
    Ok(())
}

/// The `meta` row of the blob of `id`.
fn meta<K: format::BlobKind, T: og_core::Reflect + bytemuck::Pod>(
    bundle: &Bundle,
    id: &str,
) -> Result<T, String> {
    let bytes = bundle.read(id).map_err(|e| e.to_string())?;
    let blob = bundle.blob::<K>(id, &bytes).map_err(|e| e.to_string())?;
    blob.table::<T>("meta", format::row_hash::<T>())
        .map_err(|e| e.to_string())?
        .first()
        .copied()
        .ok_or_else(|| "the blob has no meta row".to_string())
}

/// What an output of a type other than a model, texture, animation or
/// lightmap holds: the report's key for it and its figures; `None` for an
/// output whose figures its parent reports (a sound's chunks, a texture
/// array's layers are `og.Texture`s).
fn other_stats(bundle: &Bundle, id: &str, ty: &str) -> Result<Option<(String, Value)>, String> {
    let e = |e: crate::runtime::LoadError| e.to_string();
    let bytes = || bundle.read(id).map_err(e);
    let (key, v) = match ty {
        "og.Sound" => {
            let m = bundle.load_sound(id).map_err(e)?.meta;
            let rate = m.sample_rate.max(1) as f64;
            (
                "sound",
                json!({
                    "seconds": milli(m.frames as f64 / rate),
                    "channels": m.channels,
                    "sampleRate": m.sample_rate,
                    "frames": m.frames,
                    "chunks": m.chunk_count,
                }),
            )
        }
        "og.SoundChunk" => return Ok(None),
        "og.Font" => {
            let f = bundle.load_font(id).map_err(e)?;
            (
                "font",
                // A text font's glyphs are its file's; an icon set's, its own.
                json!({
                    "glyphs": f
                        .file
                        .as_deref()
                        .and_then(|b| read_fonts::FontRef::from_index(b, 0).ok())
                        .and_then(|face| read_fonts::TableProvider::maxp(&face).ok())
                        .map_or(f.meta.glyph_count, |m| u32::from(m.num_glyphs())),
                    "fileBytes": f.file.as_ref().map_or(0, |b| b.len()),
                    "icons": f.names.len(),
                }),
            )
        }
        "og.Scene" => {
            let s = bundle.load_scene(id).map_err(e)?;
            (
                "scene",
                json!({
                    "entities": s.entities.len(),
                    "instances": s.entities.iter().filter(|x| x.instance.is_some()).count(),
                    "componentTypes": s.components.len(),
                    "components": s.components.iter().map(|c| c.len()).sum::<usize>(),
                    "resources": s.resources.len(),
                    "paths": s.paths.len(),
                }),
            )
        }
        "og.NavMesh" => {
            let (meta, tiles) = bundle.navmesh(id, &bytes()?).map_err(e)?;
            (
                "navmesh",
                json!({
                    "tiles": tiles.len(),
                    "polygons": tiles.iter().map(|t| t.polys.len()).sum::<usize>(),
                    "vertices": tiles.iter().map(|t| t.verts.len()).sum::<usize>(),
                    "detailTris": tiles.iter().map(|t| t.detail_tris.len()).sum::<usize>(),
                    "cells": [meta.width, meta.depth],
                    "layerBytes": tiles.iter().map(|t| t.layer_lz4.len()).sum::<usize>(),
                    "cellSize": milli(meta.params.cell_size as f64),
                    "agentRadius": milli(meta.params.agent_radius as f64),
                    "agentHeight": milli(meta.params.agent_height as f64),
                }),
            )
        }
        "og.TimelineAsset" => {
            let t = bundle.timeline(id, &bytes()?).map_err(e)?;
            (
                "timeline",
                json!({
                    "tracks": t.tracks.len(),
                    "seconds": milli(t.duration as f64),
                    "paths": t.paths.len(),
                }),
            )
        }
        "og.Strings" => {
            use og_i18n::BundleStrings;
            let t = bundle.strings(id, &bytes()?).map_err(e)?;
            (
                "strings",
                json!({
                    "locale": t.locale,
                    "keys": t.entries.len(),
                    "base": t.base,
                    "fonts": t.fonts.len(),
                }),
            )
        }
        "og.Behaviour" => {
            let data = bundle.behaviour_data(id, &bytes()?).map_err(e)?;
            let b = og_ai::Behaviour::from_bytes(&data)?;
            (
                "behaviour",
                json!({
                    "nodes": b.nodes.len(),
                    "keys": b.keys.len(),
                    "routes": b.routes.len(),
                    "subtrees": b.subtrees,
                }),
            )
        }
        "og.Tileset" => {
            let t = bundle.load_tileset(id).map_err(e)?;
            (
                "tileset",
                json!({
                    "tiles": t.columns * t.rows,
                    "tileWidth": t.tile_width,
                    "tileHeight": t.tile_height,
                    "definedTiles": t.tiles.len(),
                    "terrains": t.terrains.len(),
                }),
            )
        }
        "og.Tilemap" => {
            let m = bundle.load_tilemap(id).map_err(e)?;
            (
                "tilemap",
                json!({
                    "width": m.width,
                    "height": m.height,
                    "cells": m.width as u64 * m.height as u64,
                    "layers": m.layers.len(),
                    "objects": m.objects.len(),
                    "tilesets": m.tilesets.len(),
                }),
            )
        }
        "og.TextureArray" => {
            let a = bundle.load_texture_array(id).map_err(e)?.meta;
            (
                "textureArray",
                json!({
                    "width": a.width,
                    "height": a.height,
                    "layers": a.layers,
                    "levels": a.levels,
                    "kind": kind_name(a.kind),
                }),
            )
        }
        "og.Video" => {
            let v = meta::<format::Video, format::VideoMeta>(bundle, id)?;
            (
                "video",
                json!({
                    "seconds": milli(v.seconds as f64),
                    "frames": v.frames,
                    "fps": v.fps,
                    "width": v.width,
                    "height": v.height,
                    "audio": v.audio != 0,
                }),
            )
        }
        "og.Terrain" => {
            let t = meta::<format::Terrain, format::TerrainMeta>(bundle, id)?;
            let mut v = json!({
                "size": [milli(t.size_x as f64), milli(t.size_z as f64)],
                "columns": t.columns,
                "rows": t.rows,
                "tile": t.tile,
                "levels": t.levels,
                "layers": t.layers,
                "heightRange": [milli(t.height_min as f64), milli(t.height_max as f64)],
            });
            if t.generated != 0 {
                v["generated"] = generated_terrain(bundle, id, &t)?;
            }
            ("terrain", v)
        }
        "og.EnvironmentMap" => {
            let m = meta::<format::EnvironmentMap, format::EnvironmentMeta>(bundle, id)?;
            let bytes = bytes()?;
            let blob = bundle
                .blob::<format::EnvironmentMap>(id, &bytes)
                .map_err(e)?;
            let facts: Value = blob
                .raw("diagnostics")
                .ok()
                .and_then(|data| serde_json::from_slice(data).ok())
                .unwrap_or(Value::Null);
            (
                "environment",
                json!({
                    "size": m.size,
                    "levels": m.levels,
                    "sourceWidth": m.source_width,
                    "sourceHeight": m.source_height,
                    "samples": m.samples,
                    "authoredBackground": m.background_size != 0,
                    "facts": facts,
                    "sun": { "direction": [m.sun_x,m.sun_y,m.sun_z], "color": [m.sun_r,m.sun_g,m.sun_b], "intensity": m.sun_intensity, "angularSize": m.sun_angular_size, "estimated": m.background_size != 0, "missing": facts.get("sunMissing").cloned().unwrap_or(Value::Null) },
                }),
            )
        }
        "og.Lut" => {
            let m = meta::<format::Lut, format::LutMeta>(bundle, id)?;
            ("lut", json!({ "size": m.size }))
        }
        "og.Palette" => {
            let p = bundle.palette(id, &bytes()?).map_err(e)?;
            ("palette", json!({ "colours": p.len() }))
        }
        "og.Look" => {
            let l = bundle.look(id, &bytes()?).map_err(e)?;
            (
                "look",
                json!({
                    "blocks": l.blocks.len(),
                    "extends": l.extends,
                }),
            )
        }
        "og.Rig2D" => {
            let r = bundle.load_rig2d(id).map_err(e)?;
            (
                "rig2d",
                json!({
                    "bones": r.bones.len(),
                    "slots": r.slots.len(),
                    "attachments": r.attachments.len(),
                    "iks": r.iks.len(),
                    "clips": r.clips.len(),
                }),
            )
        }
        "og.Flipbook" => {
            let f = bundle.load_flipbook(id).map_err(e)?;
            (
                "flipbook",
                json!({
                    "frames": f.frames.len(),
                    "clips": f.clips.len(),
                    "size": f.size,
                    "array": f.array,
                }),
            )
        }
        "og.MaterialShader" => {
            let s = bundle.shader(id, &bytes()?).map_err(e)?;
            (
                "shader",
                json!({
                    "params": s.params.len(),
                    "mode": format!("{:?}", s.mode).to_lowercase(),
                    "codeBytes": s.code.len(),
                }),
            )
        }
        "og.PostPass" => {
            let s = bundle.post(id, &bytes()?).map_err(e)?;
            (
                "post",
                json!({ "params": s.params.len(), "codeBytes": s.code.len() }),
            )
        }
        "og.UiMaterial" => {
            let s = bundle.ui_material(id, &bytes()?).map_err(e)?;
            (
                "ui-material",
                json!({ "params": s.params.len(), "codeBytes": s.code.len() }),
            )
        }
        "og.ParticleEmitter" => {
            let p = bundle.emitter(id, &bytes()?).map_err(e)?.data;
            (
                "emitter",
                json!({
                    "maxParticles": p.max_particles,
                    "rate": milli(p.rate as f64),
                    "bursts": p.bursts.len(),
                    "seconds": milli(p.duration as f64),
                    "looping": p.looping,
                }),
            )
        }
        "og.StreamPack" => {
            let m = meta::<format::StreamPack, format::StreamPackMeta>(bundle, id)?;
            ("streamPack", json!({ "files": m.files }))
        }
        _ => return Ok(None),
    };
    Ok(Some((key.to_string(), v)))
}

fn flag(budget: &str, limit: u64, value: u64, what: String) -> Value {
    json!({
        "budget": budget,
        "limit": limit,
        "value": value,
        "message": format!("{what}: {value} is over the {budget} budget of {limit}"),
    })
}

/// The budget flags of one asset entry of a report (its `cookedBytes`,
/// `model`, `textures`, `animation`, `sound`, `video`, `font`, `navmesh`,
/// `scene`, `emitter`).
pub fn asset_flags(asset: &Value, b: &Budgets) -> Vec<Value> {
    let source = asset["source"].as_str().unwrap_or("");
    let mut out = Vec::new();
    let bytes = asset["cookedBytes"].as_u64().unwrap_or(0);
    if bytes > b.asset_bytes {
        out.push(flag(
            "assetBytes",
            b.asset_bytes,
            bytes,
            format!("{source} cooks to bytes"),
        ));
    }
    let m = &asset["model"];
    if let Some(t) = m["triangles"].as_u64().filter(|t| *t > b.triangles) {
        out.push(flag(
            "triangles",
            b.triangles,
            t,
            format!("{source} LOD 0 triangles"),
        ));
    }
    if let Some(v) = m["vertices"].as_u64().filter(|v| *v > b.vertices) {
        out.push(flag(
            "vertices",
            b.vertices,
            v,
            format!("{source} vertices"),
        ));
    }
    for t in asset["textures"].as_array().into_iter().flatten() {
        let side = t["width"]
            .as_u64()
            .unwrap_or(0)
            .max(t["height"].as_u64().unwrap_or(0));
        if side > b.texture_size {
            out.push(flag(
                "textureSize",
                b.texture_size,
                side,
                format!("{} longer side", t["id"].as_str().unwrap_or(source)),
            ));
        }
    }
    let a = &asset["animation"];
    if let Some(n) = a["bones"].as_u64().filter(|n| *n > b.bones) {
        out.push(flag("bones", b.bones, n, format!("{source} skin joints")));
    }
    if let Some(n) = a["clips"]
        .as_array()
        .map(|c| c.len() as u64)
        .filter(|n| *n > b.clips)
    {
        out.push(flag("clips", b.clips, n, format!("{source} clips")));
    }
    // Lengths in seconds are flagged when over the whole-second budget
    // (the value reported rounded up).
    for (key, budget, limit, what) in [
        ("sound", "soundSeconds", b.sound_seconds, "seconds of sound"),
        ("video", "videoSeconds", b.video_seconds, "seconds of video"),
    ] {
        if let Some(s) = asset[key]["seconds"].as_f64().filter(|s| *s > limit as f64) {
            out.push(flag(
                budget,
                limit,
                s.ceil() as u64,
                format!("{source} {what}"),
            ));
        }
    }
    for (key, field, budget, limit, what) in [
        (
            "navmesh",
            "polygons",
            "navPolygons",
            b.nav_polygons,
            "navmesh polygons",
        ),
        (
            "scene",
            "entities",
            "sceneEntities",
            b.scene_entities,
            "scene entities",
        ),
        (
            "emitter",
            "maxParticles",
            "emitterParticles",
            b.emitter_particles,
            "emitter max particles",
        ),
    ] {
        if let Some(n) = asset[key][field].as_u64().filter(|n| *n > limit) {
            out.push(flag(budget, limit, n, format!("{source} {what}")));
        }
    }
    out
}

/// The warnings of one asset entry of a report: a model whose raycast BVH
/// is over `bvhShare` percent of its blob and at least [`BVH_WARN_BYTES`];
/// a compressed texture not in whole 4x4 blocks, which loads as RGBA8.
pub fn asset_warnings(asset: &Value, b: &Budgets) -> Vec<Value> {
    let mut out = block_warnings(asset);
    out.extend(bvh_warnings(asset, b));
    out
}

/// A Basis texture whose sides are not whole 4x4 blocks loads as RGBA8
/// (og-bundle's `CookedTexture::whole_blocks`): what that costs. The cook
/// resamples a mesh's textures to whole blocks; these are the others (a
/// sprite, a UI image, a `.ktx2` taken as it is, an asset with `conform
/// off`).
fn block_warnings(asset: &Value) -> Vec<Value> {
    asset["textures"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["gpu"] == "rgba8" && t["format"] != "rgba8")
        .map(|t| {
            let (w, h) = (
                t["width"].as_u64().unwrap_or(0),
                t["height"].as_u64().unwrap_or(0),
            );
            let id = t["id"].as_str().unwrap_or("");
            json!({
                "kind": "textureBlocks",
                "message": format!(
                    "{id}: {w}x{h} is not in whole 4x4 blocks, so it loads uncompressed (RGBA8): {} B on the GPU with its mips, against {} B block-compressed; sides that are multiples of 4 compress",
                    w * h * 4 * 4 / 3,
                    w.next_multiple_of(4) * h.next_multiple_of(4) * 4 / 3
                ),
            })
        })
        .collect()
}

fn bvh_warnings(asset: &Value, b: &Budgets) -> Vec<Value> {
    let source = asset["source"].as_str().unwrap_or("");
    let m = &asset["model"];
    let (Some(bvh), Some(share)) = (m["bvhBytes"].as_u64(), m["bvhShare"].as_f64()) else {
        return Vec::new();
    };
    if bvh < BVH_WARN_BYTES || share <= b.bvh_share as f64 {
        return Vec::new();
    }
    vec![json!({
        "budget": "bvhShare",
        "limit": b.bvh_share,
        "value": share,
        "message": format!(
            "{source}: its raycast BVH is {bvh} B, {share} % of the model's {} B (warned past {} %); `model {{ raycast false }}` in its .ogt drops it if nothing raycasts against the model",
            m["bytes"].as_u64().unwrap_or(0),
            b.bvh_share
        ),
    })]
}

/// The project-wide flags of a report (its `totals`).
pub fn total_flags(report: &Value, b: &Budgets) -> Vec<Value> {
    let mut out = Vec::new();
    let bytes = report["totals"]["cookedBytes"].as_u64().unwrap_or(0);
    if bytes > b.total_bytes {
        out.push(flag(
            "totalBytes",
            b.total_bytes,
            bytes,
            "the project cooks to bytes".into(),
        ));
    }
    let gpu = report["totals"]["gpuBytes"].as_u64().unwrap_or(0);
    if gpu > b.gpu_bytes {
        out.push(flag(
            "gpuBytes",
            b.gpu_bytes,
            gpu,
            "the project's textures and models take GPU bytes loaded at once".into(),
        ));
    }
    out
}

/// The bytes one vertex takes on the GPU (og-render's `Vertex`: position,
/// normal, uv, colour and tangent as f32).
const GPU_VERTEX_BYTES: u64 = 64;

/// The GPU memory an asset of the report takes loaded (its `textures` and
/// `model` as `asset_stats` reads them): a Basis texture in whole 4x4
/// blocks transcodes to a block format of one byte a texel (BC7, ASTC 4x4,
/// ETC2: a device without any takes four), an RGBA8 one or one not in whole
/// blocks four (its `gpu`), each with its mip chain (a third more); a
/// model's vertices and its triangles' 32-bit indices. An estimate for
/// budgets: the renderer counts what it holds (ProbeMemory.gpu).
pub fn gpu_bytes(asset: &Value) -> u64 {
    let textures: u64 = asset["textures"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let texels = t["width"].as_u64().unwrap_or(0) * t["height"].as_u64().unwrap_or(0);
            let per = if t["gpu"] == "rgba8" { 4 } else { 1 };
            texels * per * 4 / 3
        })
        .sum();
    let m = &asset["model"];
    let model = m["vertices"].as_u64().unwrap_or(0) * GPU_VERTEX_BYTES
        + m["triangles"].as_u64().unwrap_or(0) * 12;
    textures + model
}

/// `cook-report.json`: every source asset of `report` with what its
/// outputs hold (read from `cooked`) and its budget flags, the totals, the
/// budgets used and the project's flags.
pub fn cook_report_json(report: &Report, cooked: &Path, budgets: &Budgets) -> Value {
    let bundle = Bundle::open(cooked).ok();
    let mut assets = Vec::new();
    let (mut cooked_bytes, mut source_bytes, mut triangles, mut gpu) = (0u64, 0u64, 0u64, 0u64);
    for a in &report.assets {
        let outputs: Vec<(String, String, u64)> = a
            .outputs
            .iter()
            .map(|o| (o.id.clone(), o.ty.clone(), o.bytes))
            .collect();
        let bytes: u64 = outputs.iter().map(|o| o.2).sum();
        cooked_bytes += bytes;
        source_bytes += a.source_bytes;
        let mut entry = json!({
            "source": a.source,
            "kind": a.kind,
            "sourceBytes": a.source_bytes,
            "cookedBytes": bytes,
            "cookMs": (a.cook_ms * 1000.0).round() / 1000.0,
            "outputs": outputs.iter().map(|(id, ty, b)| json!({ "id": id, "type": ty, "bytes": b })).collect::<Vec<_>>(),
        });
        if let Some(e) = &a.error {
            entry["error"] = json!(e);
        }
        if let (Some(bundle), None) = (&bundle, &a.error)
            && let Value::Object(stats) = asset_stats(bundle, &outputs)
        {
            for (k, v) in stats {
                entry[k] = v;
            }
        }
        triangles += entry["model"]["triangles"].as_u64().unwrap_or(0);
        gpu += gpu_bytes(&entry);
        entry["flags"] = Value::Array(asset_flags(&entry, budgets));
        let mut warnings = asset_warnings(&entry, budgets);
        let skin: Vec<_> = a
            .notes
            .iter()
            .filter(|n| {
                n.starts_with("skin diagnostics:")
                    || n.starts_with("skin relax:")
                    || n.starts_with("warning: skin ")
            })
            .collect();
        if !skin.is_empty() {
            entry["skinDiagnostics"] = json!(skin);
        }
        let wear: Vec<_> = (a.notes.iter())
            .filter_map(|n| n.strip_prefix("wear: "))
            .collect();
        if !wear.is_empty() {
            entry["wear"] = json!(wear);
        }
        // A scene's HLOD (`systems/hlod.rs`): its tree, each proxy, the
        // models left to themselves by reason.
        let hlod: Vec<_> = a
            .notes
            .iter()
            .filter(|n| n.starts_with("hlod:") || n.contains("#hlod-"))
            .collect();
        if !hlod.is_empty() {
            entry["hlod"] = json!(hlod);
        }
        warnings.extend(a.notes.iter().filter_map(|n| {
            let kind = if n.starts_with("warning: emissive texture:") {
                "emissiveTexture"
            } else if n.starts_with("warning: skin stretch:") {
                "skinStretch"
            } else if n.starts_with("warning: skin influences:") {
                "skinInfluences"
            } else if n.starts_with("warning: wear:") {
                "wear"
            } else if n.starts_with("warning: mesh:") {
                "meshIssues"
            } else if n.starts_with("warning: morph targets:") {
                "morphTargets"
            } else if n.starts_with("warning: move ") {
                "moveReach"
            } else if n.starts_with("model diagnostics unavailable:") {
                "modelDiagnosticsUnavailable"
            } else {
                return None;
            };
            Some(json!({"kind": kind, "message": n}))
        }));
        entry["warnings"] = Value::Array(warnings);
        assets.push(entry);
    }
    let mut out = json!({
        "cooker": report.cooker,
        "budgets": budgets.to_json(),
        "totals": {
            "assets": report.assets.len(),
            "sourceBytes": source_bytes,
            "cookedBytes": cooked_bytes,
            "triangles": triangles,
            "gpuBytes": gpu,
            "flagged": assets.iter().filter(|a| a["flags"].as_array().is_some_and(|f| !f.is_empty())).count(),
            "warned": assets.iter().filter(|a| a["warnings"].as_array().is_some_and(|w| !w.is_empty())).count(),
        },
        "assets": assets,
    });
    out["flags"] = Value::Array(total_flags(&out, budgets));
    // What the art contract changed and what opted out.
    if !report.conform.is_empty() {
        out["conform"] = report
            .conform
            .iter()
            .map(|e| json!({ "source": e.source, "action": e.action.name(), "what": e.what }))
            .collect();
    }
    out
}
