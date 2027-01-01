//! Author model edits without flattening the scene. Original node, mesh, skin,
//! material and animation indices stay stable; new levels are off-scene nodes.
use super::{GltfSource, MeshOptions, lod_bake, msft_lod, plain, primitive, skin_report};
use image::ImageEncoder;
use og_bake::transfer::Pages;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub mod face;
mod garment;
pub use garment::GarmentRig;

pub enum Edit<'a> {
    Garment(GarmentRig),
    Skeleton(&'a crate::cook::source_schemas::world::import::Skeleton),
    RelaxSkin,
    Wear {
        pieces: Vec<super::wear::Piece<'a>>,
        /// Leave the skin under them where it is.
        keep_body: bool,
    },
    SmoothNormals,
    Lods {
        ratios: Vec<f32>,
        targets: Vec<usize>,
        max_error: Option<f32>,
    },
}

/// A reduction normally only needs new indices. Split corners, thinned cards
/// and recharted levels also need a map back to the original vertex streams.
#[derive(Default)]
pub(super) struct Level {
    pub indices: Vec<u32>,
    pub sources: Vec<u32>,
    pub vertices: Vec<primitive::FVertex>,
    pub positions: Option<Vec<[f32; 3]>>,
    pub tangents: bool,
    pub pages: Option<Pages>,
    pub error: f32,
}

impl Level {
    /// Corners that would be written alike become one vertex. Two sides of
    /// a UV seam come of two source vertices and stay apart.
    fn weld(&mut self) {
        if self.sources.is_empty() {
            return; // Its indices are the source mesh's own.
        }
        let mut made = std::collections::HashMap::new();
        let mut kept = Vec::new();
        let new: Vec<u32> = (0..self.sources.len())
            .map(|i| {
                let v = self.vertices.get(i);
                let key = (
                    self.sources[i],
                    self.positions.as_ref().map(|p| p[i].map(f32::to_bits)),
                    v.map(|v| v.n.map(f32::to_bits)),
                    v.filter(|_| self.tangents).map(|v| v.t.map(f32::to_bits)),
                    v.filter(|_| self.pages.is_some())
                        .map(|v| v.uv.map(f32::to_bits)),
                );
                *made.entry(key).or_insert_with(|| {
                    kept.push(i);
                    kept.len() as u32 - 1
                })
            })
            .collect();
        for i in &mut self.indices {
            *i = new[*i as usize];
        }
        self.sources = kept.iter().map(|&i| self.sources[i]).collect();
        if !self.vertices.is_empty() {
            self.vertices = kept.iter().map(|&i| self.vertices[i]).collect();
        }
        if let Some(p) = &mut self.positions {
            *p = kept.iter().map(|&i| p[i]).collect();
        }
    }
}

fn append(out: &mut plain::Out, key: &str, item: Value) -> usize {
    let list = out.list(key);
    list.push(item);
    list.len() - 1
}

fn extension(out: &mut plain::Out, name: &str) {
    let used = out.list("extensionsUsed");
    if !used.iter().any(|v| v == name) {
        used.push(json!(name));
    }
}

fn material(out: &mut plain::Out, mut m: Value, pages: &Pages) -> Result<usize, String> {
    let emission = lod_bake::emission(pages);
    let mut texture = |slot| -> Result<Value, String> {
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(
                &lod_bake::rgba(pages, slot, emission),
                pages.width,
                pages.height,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| e.to_string())?;
        let view = out.view(&png);
        let image = append(
            out,
            "images",
            json!({"bufferView":view,"mimeType":"image/png"}),
        );
        Ok(json!({"index":append(out,"textures",json!({"source":image}))}))
    };
    let base = texture(0)?;
    m["normalTexture"] = texture(1)?;
    let orm = texture(2)?;
    m["pbrMetallicRoughness"] = json!({"baseColorTexture":base,"metallicRoughnessTexture":orm});
    m["occlusionTexture"] = orm;
    m.as_object_mut().unwrap().remove("emissiveTexture");
    let factor = emission.min(1.0);
    m["emissiveFactor"] = json!([factor, factor, factor]);
    if emission > 0.0 {
        m["emissiveTexture"] = texture(3)?;
    }
    if emission > 1.0 || !m["extensions"]["KHR_materials_emissive_strength"].is_null() {
        extension(out, "KHR_materials_emissive_strength");
        m["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"] =
            json!(emission.max(1.0));
    }
    Ok(append(out, "materials", m))
}

fn write_level(
    src: &GltfSource,
    out: &mut plain::Out,
    mut p: Value,
    mut level: Level,
    smooth: bool,
) -> Result<Value, String> {
    if !smooth {
        // A frame generated from the UVs is a reader's to generate again.
        level.tangents &= !p["attributes"]["TANGENT"].is_null();
        level.weld();
    }
    let view = out.view(bytemuck::cast_slice(&level.indices));
    p["indices"] = json!(append(
        out,
        "accessors",
        json!({"bufferView":view,"componentType":5125,"type":"SCALAR","count":level.indices.len()})
    ));
    if !smooth && (p["extras"].is_null() || p["extras"].is_object()) {
        p["extras"]["ogLevelError"] = json!(level.error);
    }
    if level.sources.is_empty() {
        return Ok(p);
    }
    let mut remap = |attrs: &mut Value, base: bool| -> Result<(), String> {
        for (name, id) in attrs.as_object_mut().unwrap() {
            if base && matches!(name.as_str(), "NORMAL" | "TANGENT") && !level.vertices.is_empty() {
                continue;
            }
            if base
                && ((level.positions.is_some() && name == "POSITION")
                    || (level.pages.is_some() && matches!(name.as_str(), "TEXCOORD_0" | "COLOR_0")))
            {
                continue;
            }
            let index = id.as_u64().unwrap() as usize;
            let (values, n) = plain::read_accessor(&src.json, &src.buffers, index)?;
            let mut mapped = Vec::with_capacity(n * level.sources.len());
            for &i in &level.sources {
                let at = i as usize * n;
                mapped.extend_from_slice(
                    values
                        .get(at..at + n)
                        .ok_or_else(|| format!("short {name} accessor"))?,
                );
            }
            let like = &src.json["accessors"][index];
            let component = if like["normalized"] == true {
                5126
            } else {
                like["componentType"].as_u64().unwrap()
            };
            *id = json!(out.accessor(like, &mapped, n, component, name == "POSITION", None));
        }
        Ok(())
    };
    remap(&mut p["attributes"], true)?;
    if let Some(targets) = p.get_mut("targets").and_then(Value::as_array_mut) {
        for target in targets {
            remap(target, false)?;
        }
    }
    let mut set = |name: &str, values: &[f32], n| {
        let like = json!({"type":format!("VEC{n}")});
        p["attributes"][name] =
            json!(out.accessor(&like, values, n, 5126, name == "POSITION", None));
    };
    if let Some(positions) = level.positions {
        set("POSITION", positions.as_flattened(), 3);
    }
    if !level.vertices.is_empty() {
        set(
            "NORMAL",
            &level.vertices.iter().flat_map(|v| v.n).collect::<Vec<_>>(),
            3,
        );
        if level.tangents {
            set(
                "TANGENT",
                &level.vertices.iter().flat_map(|v| v.t).collect::<Vec<_>>(),
                4,
            );
        }
        if level.pages.is_some() {
            set(
                "TEXCOORD_0",
                &level.vertices.iter().flat_map(|v| v.uv).collect::<Vec<_>>(),
                2,
            );
        }
        if !level.tangents {
            p["attributes"].as_object_mut().unwrap().remove("TANGENT");
        }
    }
    if let Some(pages) = level.pages {
        p["attributes"].as_object_mut().unwrap().remove("COLOR_0");
        let m = p["material"]
            .as_u64()
            .map(|i| src.json["materials"][i as usize].clone())
            .unwrap_or_default();
        p["material"] = json!(material(out, m, &pages)?);
    }
    Ok(p)
}

fn triangles(p: &gltf::Primitive) -> usize {
    p.indices()
        .or_else(|| p.get(&gltf::Semantic::Positions))
        .map_or(0, |a| a.count() / 3)
}

fn geometry(src: &GltfSource, out: &mut plain::Out, opts: &MeshOptions) -> Result<(), String> {
    let smooth = opts.smooth_normals;
    let mut added = false;
    for mesh in src.doc.meshes() {
        let mi = mesh.index();
        let original = &src.json["meshes"][mi];
        let mut chain = Vec::new();
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let pi = prim.index();
            let mut levels = Vec::new();
            primitive::prepare(
                src,
                std::slice::from_ref(&prim),
                0,
                prim.material().normal_texture().is_some(),
                opts,
                false,
                None,
                None,
                Some(&mut levels),
            )?;
            let mut previous = original["primitives"][pi].clone();
            if smooth {
                if let Some(level) = levels.pop() {
                    out.json["meshes"][mi]["primitives"][pi] =
                        write_level(src, out, previous, level, true)?;
                }
                continue;
            }
            // A small primitive can stall earlier. Keep its last valid drawing
            // in subsequent meshes so the primitive order remains identical.
            while chain.len() < levels.len() {
                chain.push(chain.last().unwrap_or(original).clone());
            }
            let mut iter = levels.into_iter();
            for coarse in &mut chain {
                if let Some(level) = iter.next() {
                    previous =
                        write_level(src, out, original["primitives"][pi].clone(), level, false)?;
                }
                coarse["primitives"][pi] = previous.clone();
            }
        }
        if chain.is_empty() {
            continue;
        }
        let meshes: Vec<_> = chain
            .into_iter()
            .map(|m| append(out, "meshes", m))
            .collect();
        for node in src
            .doc
            .nodes()
            .filter(|n| n.mesh().is_some_and(|m| m.index() == mi))
        {
            let mut ids = Vec::new();
            for (k, &index) in meshes.iter().enumerate() {
                let mut n = src.json["nodes"][node.index()].clone();
                n.as_object_mut().unwrap().remove("children");
                // The name stays the full mesh's alone: `node` finds it by that.
                if let Some(name) = node.name() {
                    n["name"] = json!(format!("{name}-lod{}", k + 1));
                }
                n["mesh"] = json!(index);
                ids.push(append(out, "nodes", n));
            }
            out.json["nodes"][node.index()]["extensions"]["MSFT_lod"] = json!({"ids":ids});
            added = true;
        }
    }
    if !smooth {
        if !added {
            return Err("no primitive could be reduced at the requested error".into());
        }
        extension(out, "MSFT_lod");
    }
    Ok(())
}

/// Takes the images the file names into it.
pub(super) fn embed_images(src: &GltfSource, out: &mut plain::Out) -> Result<(), String> {
    for img in src.doc.images() {
        if let gltf::image::Source::Uri { uri, mime_type } = img.source()
            && !uri.starts_with("data:")
        {
            let data = &src.images[img.index()];
            let mime = mime_type
                .or_else(|| image::guess_format(data).ok().map(|f| f.to_mime_type()))
                .ok_or("unknown image type")?;
            let view = out.view(data);
            let image = &mut out.json["images"][img.index()];
            image.as_object_mut().unwrap().remove("uri");
            image["bufferView"] = json!(view);
            image["mimeType"] = json!(mime);
        }
    }
    Ok(())
}

/// Pack every buffer (including private weight accessors) into the GLB BIN.
pub(super) fn pack(mut json: Value, buffers: Vec<Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut bin = Vec::new();
    let mut offsets = Vec::new();
    for buffer in buffers {
        bin.resize(bin.len().next_multiple_of(4), 0);
        offsets.push(bin.len());
        bin.extend(buffer);
    }
    for view in json["bufferViews"]
        .as_array_mut()
        .ok_or("model has no buffer views")?
    {
        let base = offsets[view["buffer"].as_u64().unwrap() as usize];
        view["byteOffset"] = json!(base + view["byteOffset"].as_u64().unwrap_or(0) as usize);
        view["buffer"] = json!(0);
    }
    json["buffers"] = json!([{"byteLength":bin.len()}]);
    let bytes =
        og_interop::gltf::write::pack(&serde_json::to_vec(&json).map_err(|e| e.to_string())?, &bin);
    gltf::Gltf::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

pub fn process(
    bytes: &[u8],
    read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    edit: Edit,
) -> Result<(Vec<u8>, Vec<String>), String> {
    // Paint against the authored slots, before runtime influence reduction.
    let mut src = if matches!(edit, Edit::Garment(_)) {
        super::load_source(bytes, read)?
    } else {
        super::load_with(bytes, read)?
    };
    let mut opts = MeshOptions {
        lod_levels: 1,
        ..Default::default()
    };
    let mut garment = None;
    let mut skeleton = None;
    let mut worn = Vec::new();
    let mut keep = false;
    match edit {
        Edit::Garment(rig) => garment = Some(rig),
        Edit::Skeleton(d) => skeleton = Some(d),
        Edit::Wear { pieces, keep_body } => {
            keep = keep_body;
            // Bones are told by the names an import gives them.
            let standard = |g: GltfSource, read: &dyn Fn(&str) -> Result<Vec<u8>, String>| {
                let made = super::person::standard(&g, &Default::default(), None)?;
                made.map_or(Ok(g), |(bytes, _)| super::load_with(&bytes, read))
            };
            src = standard(src, read)?;
            for p in pieces {
                let made = super::load_with(&p.bytes, p.read).and_then(|g| standard(g, p.read));
                worn.push((
                    p.name.clone(),
                    made.map_err(|e| format!("{}: {e}", p.name))?,
                ));
            }
        }
        Edit::RelaxSkin => skin_report::repair(&mut src, &Default::default(), None, None)?,
        Edit::SmoothNormals => opts.smooth_normals = true,
        Edit::Lods {
            mut ratios,
            targets,
            max_error,
        } => {
            if src
                .doc
                .nodes()
                .any(|n| n.extension_value("MSFT_lod").is_some())
            {
                return Err(
                    "model already has MSFT_lod; decimate the full-resolution source".into(),
                );
            }
            let count: usize = src
                .doc
                .meshes()
                .flat_map(|m| m.primitives())
                .map(|p| triangles(&p))
                .sum();
            ratios.extend(targets.iter().map(|&n| n as f32 / count as f32));
            if ratios.first() != Some(&1.0) {
                ratios.insert(0, 1.0);
            }
            if !(2..=og_render_data::lod::MAX_LOD_LEVELS).contains(&ratios.len())
                || !ratios.windows(2).all(|w| w[1] > 0.0 && w[1] < w[0])
            {
                return Err(
                    "expected 1 to 7 decreasing LOD shares below 1 (optional leading 1)".into(),
                );
            }
            opts.lods = Some(ratios);
            if let Some(e) = max_error {
                if !(e > 0.0 && e <= 1.0) {
                    return Err("relative LOD error must be in (0,1]".into());
                }
                opts.lod_max_error = e;
            }
        }
    }
    let mut json = src.json.clone();
    let mut buffers: Vec<_> = src.buffers.iter().map(|b| b.0.clone()).collect();
    let mut out = plain::Out {
        json: &mut json,
        buffers: &mut buffers,
        extra: Vec::new(),
    };
    if opts.smooth_normals || opts.lods.is_some() {
        geometry(&src, &mut out, &opts)?;
    }
    if !worn.is_empty() {
        src.skin_notes
            .extend(super::wear::dress(&src, &mut out, &worn, keep)?);
    }
    if let Some(rig) = garment {
        src.skin_notes.extend(garment::bind(&src, &mut out, rig)?);
    }
    if let Some(d) = skeleton {
        src.skin_notes
            .extend(super::skeleton::bind(&src, &mut out, d)?);
    }
    embed_images(&src, &mut out)?;
    out.extra_buffer();
    Ok((pack(json, buffers)?, src.skin_notes))
}

/// Report each mesh once, independent of instancing. The measured error is
/// always against LOD0; a plant's declared selection error is separate.
pub fn inspect(
    bytes: &[u8],
    read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Value, String> {
    let src = super::load_with(bytes, read)?;
    let mut notes = Vec::new();
    let chains = msft_lod(&src.doc, &mut notes);
    let coarse: BTreeSet<_> = chains.values().flatten().copied().collect();
    let mut levels = Vec::new();
    for k in 0..=chains.values().map(Vec::len).max().unwrap_or(0) {
        let mut count = 0;
        let mut worst = 0.0f32;
        let mut parts = Vec::new();
        for mesh in src.doc.meshes().filter(|m| !coarse.contains(&m.index())) {
            let chain = chains.get(&mesh.index()).map_or(&[][..], Vec::as_slice);
            let mi = chain
                .iter()
                .take(k)
                .next_back()
                .copied()
                .unwrap_or(mesh.index());
            let other = src.doc.meshes().nth(mi).unwrap();
            for full in mesh
                .primitives()
                .filter(|p| p.mode() == gltf::mesh::Mode::Triangles)
            {
                let p = other
                    .primitives()
                    .nth(full.index())
                    .ok_or("missing LOD primitive")?;
                let n = triangles(&p);
                let error = if mi == mesh.index() {
                    0.0
                } else {
                    let mut positions = Vec::new();
                    let mut add = |prim: &gltf::Primitive| -> Result<Vec<u32>, String> {
                        let reader = prim.reader(|b| Some(&src.buffers[b.index()].0));
                        let base = positions.len() as u32;
                        positions.extend(reader.read_positions().ok_or("missing POSITION")?);
                        let len = positions.len() as u32 - base;
                        let mut indices: Vec<u32> = reader
                            .read_indices()
                            .map(|i| i.into_u32().collect())
                            .unwrap_or_else(|| (0..len).collect());
                        for i in &mut indices {
                            if *i >= len {
                                return Err("LOD index out of range".into());
                            }
                            *i += base;
                        }
                        Ok(indices)
                    };
                    let a = add(&full)?;
                    let b = add(&p)?;
                    primitive::level_error(&positions, &a, &b, false)
                };
                parts.push(json!({
                    "mesh": mesh.index(), "sourceMesh": mi, "primitive": full.index(), "triangles": n,
                    "error": error, "statedError": primitive::stated_error(&p)
                }));
                count += n;
                worst = worst.max(error);
            }
        }
        levels.push(json!({"level":k,"triangles":count,"error":worst,"parts":parts}));
    }
    let motion = if src.doc.skins().next().is_some() && src.doc.animations().next().is_some() {
        Some(travel(&src, bytes)?)
    } else {
        None
    };
    let mut diagnostics = skin_report::Diagnostics::default();
    let (mut skin, _) = skin_report::inspect(
        &src,
        &Default::default(),
        None,
        None,
        Some(&mut diagnostics),
    )?;
    let skin_report::Diagnostics {
        mut issues,
        mut quantization,
        mut stretch,
    } = diagnostics;
    issues.extend(src.influence_losses);
    for issue in issues
        .iter_mut()
        .chain(&mut quantization)
        .chain(&mut stretch)
    {
        let mesh = issue["mesh"].as_u64().unwrap() as usize;
        issue["lod"] = json!(
            chains
                .values()
                .find_map(|chain| { chain.iter().position(|&i| i == mesh).map(|i| i + 1) })
                .unwrap_or(0)
        );
    }
    skin.extend(src.skin_notes);
    notes.extend(skin.iter().filter(|n| n.starts_with("warning:")).cloned());
    // Keep the original variant indices, including unnamed and unmapped entries.
    let mut variants: Vec<_> = super::ext::variants(&src.json)
        .into_iter()
        .map(|name| json!({"name":name, "mappings":[]}))
        .collect();
    let material_count = src.doc.materials().len();
    for mesh in src.doc.meshes() {
        for p in mesh.primitives() {
            let primitive = &src.json["meshes"][mesh.index()]["primitives"][p.index()];
            for (material, variant) in super::ext::mappings(primitive) {
                if material < material_count
                    && let Some(v) = variants.get_mut(variant)
                {
                    v["mappings"].as_array_mut().unwrap().push(json!({
                        "mesh":mesh.index(), "primitive":p.index(), "material":material
                    }));
                } else {
                    notes.push(format!(
                        "mesh {} primitive {}: invalid variant {variant} or material {material}",
                        mesh.index(),
                        p.index()
                    ));
                }
            }
        }
    }
    // Image headers can survive a damaged payload. Check the original images, not
    // the synthetic packed maps appended by the cooker.
    let texture_errors: Vec<_> = src
        .doc
        .images()
        .filter_map(|image| {
            let i = image.index();
            super::texture::decode(&src.images[i])
                .err()
                .map(|error| json!({"image":i,"name":image.name(),"error":error}))
        })
        .collect();
    let mut report = json!({"lods": levels, "skin": skin, "skinIssues": issues, "skinQuantization": quantization, "skinStretch": stretch, "materialVariants":variants, "textureErrors":texture_errors});
    if let Some((root, clips, note)) = motion {
        report["rootJoint"] = json!(root);
        report["clips"] = json!(clips);
        notes.extend(note);
    }
    report["warnings"] = json!(notes);
    Ok(report)
}

/// The root joint (the first skin's first joint, `og.Skeleton.rootJoint`
/// 0) and what each clip does with it and the feet under it, in the
/// model's units: the root's farthest and final travel along the ground,
/// and how far each planted foot drifts as the clip travels (`slip`) and
/// with the root held in place as `rootMotion: "off"` holds it
/// (`slipInPlace`), by `og_anim::track_move`.
fn travel(src: &GltfSource, bytes: &[u8]) -> Result<(String, Vec<Value>, Option<String>), String> {
    let anim = crate::cook::anim::resampled(src, bytes).map_err(|e| e.0)?;
    let s = &anim.skeleton;
    let Some(root) = s.joint_node(0, 0) else {
        return Ok((String::new(), Vec::new(), None));
    };
    let name = |n: u32| s.nodes[n as usize].name.as_str();
    let map = og_anim::HumanoidMap::detect(s);
    let mut probe = og_anim::MoveProbe::humanoid(&map, og_anim::NONE, root);
    probe.blade = [og_core::glam::Vec3::ZERO; 2];
    // The clip whose planted feet slide farthest once the root is held.
    let mut worst: Option<(f32, f32, &str, &str)> = None;
    let mut sliding = 0;
    let mut clips = Vec::new();
    for clip in &anim.clips {
        let f = og_anim::track_move(s, clip, &probe).facts();
        let mut slides = false;
        let feet: Vec<Value> = (0..2)
            .filter(|&k| probe.feet[k] != og_anim::NONE)
            .map(|k| {
                let foot = f.feet[k];
                // 5 mm, the height a plant is found within.
                if foot.slip_in_place > foot.slip + og_anim::PLANT_HEIGHT {
                    slides = true;
                    if worst.is_none_or(|w| foot.slip_in_place > w.0) {
                        worst = Some((foot.slip_in_place, foot.slip, &clip.name, name(probe.feet[k])));
                    }
                }
                json!({"name": name(probe.feet[k]), "planted": foot.planted, "slip": foot.slip, "slipInPlace": foot.slip_in_place})
            })
            .collect();
        sliding += usize::from(slides);
        clips.push(json!({
            "name": clip.name,
            "ticks": f.ticks,
            "rootTravel": {"peak": f.root_peak, "net": f.root_net},
            "feet": feet,
        }));
    }
    let note = worst.map(|(held, travelling, clip, foot)| {
        format!(
            "warning: root joint '{}' carries the legs: held in place by rootMotion \"off\", planted feet slide in {sliding} of {} clips, farthest '{foot}' in '{clip}' ({:.3} against {:.3} as the clip travels, model units). A root joint above the hips, or rootMotion \"planar\", keeps them planted",
            name(root),
            anim.clips.len(),
            held,
            travelling
        )
    });
    Ok((name(root).to_string(), clips, note))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn embedded(_: &str) -> Result<Vec<u8>, String> {
        panic!("expected a self-contained GLB")
    }

    fn mesh(points: &[[f32; 3]], indices: &[u32]) -> Vec<u8> {
        let mut doc = json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
            "nodes":[{"mesh":0,"name":"panel"}],"materials":[{"alphaMode":"MASK"}]});
        let mut buffers = Vec::new();
        let mut out = plain::Out {
            json: &mut doc,
            buffers: &mut buffers,
            extra: Vec::new(),
        };
        let positions = out.accessor(
            &json!({"type":"VEC3"}),
            points.as_flattened(),
            3,
            5126,
            true,
            None,
        );
        let uv: Vec<_> = (0..points.len()).flat_map(|i| [i as f32, 0.]).collect();
        let tex = out.accessor(&json!({"type":"VEC2"}), &uv, 2, 5126, false, None);
        let view = out.view(bytemuck::cast_slice(indices));
        let faces = append(
            &mut out,
            "accessors",
            json!({"bufferView":view,"componentType":5125,"type":"SCALAR","count":indices.len()}),
        );
        out.extra_buffer();
        doc["meshes"] = json!([{"primitives":[{"material":0,"indices":faces,"attributes":{"POSITION":positions,"TEXCOORD_0":tex}}]}]);
        pack(doc, buffers).unwrap()
    }

    #[test]
    fn smooths_across_a_uv_seam_without_merging_the_two_uvs() {
        let bytes = mesh(
            &[
                [0., 0., 0.],
                [1., 0., 0.],
                [0., 1., 0.],
                [0., 0., 0.],
                [0., 0., 2.],
                [1., 0., 0.],
            ],
            &[0, 1, 2, 3, 4, 5],
        );
        let (bytes, _) = process(&bytes, &embedded, Edit::SmoothNormals).unwrap();
        let src = super::super::load_with(&bytes, &embedded).unwrap();
        let p = src
            .doc
            .meshes()
            .next()
            .unwrap()
            .primitives()
            .next()
            .unwrap();
        let reader = p.reader(|b| Some(&src.buffers[b.index()].0));
        let normals: Vec<_> = reader.read_normals().unwrap().collect();
        let uvs: Vec<_> = reader.read_tex_coords(0).unwrap().into_f32().collect();
        let indices: Vec<_> = reader.read_indices().unwrap().into_u32().collect();
        for i in [0, 3] {
            let v = indices[i] as usize;
            assert_eq!(uvs[v], [i as f32, 0.]);
            assert!((normals[v][1] - 2. / 5f32.sqrt()).abs() < 1e-6);
            assert!((normals[v][2] - 1. / 5f32.sqrt()).abs() < 1e-6);
        }
    }

    #[test]
    fn inspection_detects_damage_after_the_png_header() {
        let bytes = mesh(&[[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]], &[0, 1, 2]);
        let mut src = super::super::load_with(&bytes, &embedded).unwrap();
        src.json["images"] = json!([{"uri":"paint.png"}]);
        let bytes = pack(src.json, vec![src.buffers.pop().unwrap().0]).unwrap();
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(&[0; 4], 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        assert_eq!(
            inspect(&bytes, &|_| Ok(png.clone())).unwrap()["textureErrors"],
            json!([])
        );
        let data = png.windows(4).position(|chunk| chunk == b"IDAT").unwrap() + 4;
        png[data] ^= 1;
        let report = inspect(&bytes, &|_| Ok(png.clone())).unwrap();
        assert_eq!(report["textureErrors"][0]["image"], 0);
    }

    #[test]
    fn inspection_keeps_unmapped_variants_and_checks_material_indices() {
        let bytes = mesh(&[[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]], &[0, 1, 2]);
        let mut src = super::super::load_with(&bytes, &embedded).unwrap();
        src.json["materials"] = json!([{}, {}]);
        src.json["extensions"]["KHR_materials_variants"] =
            json!({"variants":[{"name":"dry"},{"name":"wet"}]});
        src.json["meshes"][0]["primitives"][0]["extensions"]["KHR_materials_variants"] =
            json!({"mappings":[{"material":1,"variants":[1]},{"material":9,"variants":[0]}]});
        let bytes = pack(src.json, vec![src.buffers.pop().unwrap().0]).unwrap();
        let report = inspect(&bytes, &embedded).unwrap();
        assert_eq!(
            report["materialVariants"],
            json!([{"name":"dry","mappings":[]},{"name":"wet","mappings":[{"mesh":0,"primitive":0,"material":1}]}])
        );
        assert!(!report["warnings"].as_array().unwrap().is_empty());
    }

    #[test]
    fn inspection_measures_against_full_even_with_stated_selection_errors() {
        let bytes = mesh(
            &[
                [0., 0., 0.],
                [1., 0., 0.],
                [0., 1., 0.],
                [0., 0., 3.],
                [0., 0., 1.],
            ],
            &[0, 1, 2, 0, 1, 3],
        );
        let mut src = super::super::load_with(&bytes, &embedded).unwrap();
        let original = src.json["meshes"][0].clone();
        src.json["nodes"][0]["extensions"]["MSFT_lod"] = json!({"ids":[1,2]});
        let mut buffers = vec![src.buffers.pop().unwrap().0];
        let mut out = plain::Out {
            json: &mut src.json,
            buffers: &mut buffers,
            extra: Vec::new(),
        };
        for (id, indices) in [(1, [0u32, 1, 2, 0, 1, 4]), (2, [0, 1, 2, 0, 1, 2])] {
            let view = out.view(bytemuck::cast_slice(&indices));
            let index = append(
                &mut out,
                "accessors",
                json!({"bufferView":view,"componentType":5125,"type":"SCALAR","count":6}),
            );
            let mut coarse = original.clone();
            coarse["primitives"][0]["indices"] = json!(index);
            coarse["primitives"][0]["extras"] = json!({"ogLevelError":0.25});
            append(&mut out, "meshes", coarse);
            append(&mut out, "nodes", json!({"mesh":id}));
        }
        out.extra_buffer();
        let report = inspect(&pack(src.json, buffers).unwrap(), &embedded).unwrap();
        assert_eq!(report["lods"][1]["error"], 2.0);
        assert_eq!(report["lods"][2]["error"], 3.0);
        assert_eq!(report["lods"][2]["parts"][0]["statedError"], 0.25);
    }

    #[test]
    fn authored_chain_survives_cooking_without_a_lod_declaration() {
        let points: Vec<_> = (0..81)
            .map(|i| [(i % 9) as f32, (i / 9) as f32, 0.])
            .collect();
        let indices: Vec<_> = (0..72)
            .filter(|i| i % 9 != 8)
            .flat_map(|i| [i, i + 1, i + 9, i + 1, i + 10, i + 9])
            .collect();
        let bytes = mesh(&points, &indices);
        let (bytes, _) = process(
            &bytes,
            &embedded,
            Edit::Lods {
                ratios: vec![0.5, 0.25],
                targets: Vec::new(),
                max_error: None,
            },
        )
        .unwrap();
        let report = inspect(&bytes, &embedded).unwrap();
        let src = super::super::load_with(&bytes, &embedded).unwrap();
        assert_eq!(src.doc.nodes().next().unwrap().name(), Some("panel"));
        assert_eq!(src.doc.scenes().next().unwrap().nodes().count(), 1);
        let chains = msft_lod(&src.doc, &mut Vec::new());
        assert_eq!(chains[&0], [1, 2]);
        // `file.import`'s `node` takes the full mesh by its name, its levels with it.
        let picked = super::super::orient::pick(&bytes, "panel").unwrap();
        let picked = gltf::Gltf::from_slice(&picked).unwrap();
        assert_eq!(msft_lod(&picked, &mut Vec::new())[&0], [1, 2]);
        let levels: Vec<_> = src
            .doc
            .meshes()
            .map(|m| m.primitives().next().unwrap())
            .collect();
        let cooked = primitive::cook_primitive(
            &src,
            &levels,
            0,
            false,
            &MeshOptions {
                lod_levels: 1,
                ..Default::default()
            },
            false,
            None,
            None,
        )
        .unwrap()
        .unwrap();
        assert_eq!(cooked.lods.len(), 3);
        assert_eq!(cooked.lods[0].index_count, 384);
        for (k, lod) in cooked.lods.iter().enumerate() {
            assert_eq!(
                levels[k].material().alpha_mode(),
                gltf::material::AlphaMode::Mask
            );
            assert_eq!(report["lods"][k]["triangles"], lod.index_count / 3);
            // The entire grid is planar; allow one float ULP at its far edge.
            assert!(report["lods"][k]["error"].as_f64().unwrap() < 1e-6);
            if k > 0 {
                assert!(lod.index_count < cooked.lods[k - 1].index_count);
            }
        }
    }
}
