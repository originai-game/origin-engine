//! Cooked models: their lights, meshes and LODs.

use super::*;
use crate::host::wire;

/// A glTF's `KHR_lights_punctual` light as the entity each instance of the
/// model spawns under it: the light component and its fields, at the
/// light's node's transform in the model.
#[derive(Clone, Debug)]
pub(crate) struct ModelLight {
    pub component: &'static str,
    pub fields: Value,
    pub transform: wire::SpawnDesc,
}

/// Where a light of glTF's infinite range (no `range`) reaches zero: the
/// distance its inverse-square radiance falls to 0.01 (the engine's lights
/// always end; 10 m for intensity 1, 100 m for 100).
fn light_reach(intensity: f32) -> f32 {
    (intensity.max(0.0) / 0.01).sqrt().max(0.01)
}

/// The model's lights in the default scene, as [`ModelLight`]s: glTF's
/// point and spot lights as og.PointLight and og.SpotLight (intensity in
/// candela as the radiance at one metre, `range` as distance, the spot's
/// outer cone as its angle and `1 - inner / outer` as its penumbra, as
/// three.js GLTFLoader), a directional one as og.DirectionalLight.
fn model_lights(model: &og_bundle::runtime::CookedModel) -> Vec<ModelLight> {
    use og_bundle::format::light;
    let world = model.node_world();
    let in_scene: std::collections::BTreeSet<usize> = model
        .default_scene
        .map(|s| model.scene_nodes(s).into_iter().collect())
        .unwrap_or_default();
    model
        .lights
        .iter()
        .filter(|l| in_scene.contains(&l.node))
        .map(|l| {
            let color = json!({ "r": l.color[0], "g": l.color[1], "b": l.color[2] });
            let distance = if l.range > 0.0 {
                l.range
            } else {
                light_reach(l.intensity)
            };
            let (component, fields) = match l.kind {
                light::DIRECTIONAL => (
                    "og.DirectionalLight",
                    json!({ "color": color, "intensity": l.intensity }),
                ),
                light::SPOT => {
                    let [inner, outer] = l.cone;
                    let penumbra = if outer > 0.0 {
                        (1.0 - inner / outer).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    (
                        "og.SpotLight",
                        json!({ "color": color, "intensity": l.intensity, "distance": distance,
                                "angle": outer, "penumbra": penumbra }),
                    )
                }
                _ => (
                    "og.PointLight",
                    json!({ "color": color, "intensity": l.intensity, "distance": distance }),
                ),
            };
            let (s, r, t) = world[l.node].to_scale_rotation_translation();
            ModelLight {
                component,
                fields,
                transform: wire::SpawnDesc {
                    position: t,
                    quaternion: r,
                    scale: s,
                    ..Default::default()
                },
            }
        })
        .collect()
}

/// Spawns the lights of glTF asset `index` (its `KHR_lights_punctual`)
/// as children of `root`, the entity drawing the model: each an entity
/// with og.Transform at its node's place in the model, og.Parent and its
/// light component, so the lights move, hide and despawn with the model.
pub(crate) fn spawn_lights(eng: &Engine, index: usize, root: Entity) -> Result<(), String> {
    let lights = match eng.assets.borrow().entries.get(index).map(|e| &e.payload) {
        Some(Payload::Gltf { lights, .. }) => lights.clone(),
        _ => return Ok(()),
    };
    for l in lights {
        let mut desc = l.transform.clone();
        desc.parent = Some(root.to_bits());
        let e = crate::host::api::spawn_entity(eng, "a glTF's light", &desc)?;
        let (layout, id) = crate::host::api::component(eng, l.component)?;
        let bytes = layout.encode(None, Some(&l.fields))?;
        before_structural(eng);
        eng.world()?
            .insert_bytes(e, id, &bytes)
            .map_err(|e| e.reason().to_string())?;
    }
    Ok(())
}

/// The og.Garment of an instance of glTF asset `index`: what its import's
/// `wear` put on and hangs from the hips moves as cloth.
pub(crate) fn hanging_garment(eng: &Engine, index: usize) -> Result<Option<Value>, String> {
    let assets = eng.assets.borrow();
    let Some(entry) = assets.entries.get(index) else {
        return Ok(None);
    };
    let Payload::Gltf { garment, .. } = &entry.payload else {
        return Ok(None);
    };
    if let Some(known) = garment.get() {
        return Ok(known.clone());
    }
    let id = og_bundle::runtime::anim_id(&entry.path);
    let made = if assets.bundle_from(&id, entry.bundle).is_err() {
        None
    } else {
        let (bytes, bundle) = assets.blob_from(&id, entry.bundle)?;
        let blob = bundle
            .blob::<og_bundle::format::Animation>(&id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        let hangs = og_anim::cooked::Hang::read(&blob).map_err(|e| e.to_string())?;
        hangs.first().map(crate::bind::garment::hanging)
    };
    Ok(garment.get_or_init(|| made).clone())
}

/// `og.load.gltf`: the model's meshes, materials and textures join the
/// renderer once per asset id; the answer is the asset index.
pub(crate) fn load_gltf(eng: &Engine, path: &str) -> Result<usize, String> {
    load_gltf_from(eng, path, None)
}

pub(crate) fn load_gltf_from(
    eng: &Engine,
    path: &str,
    owner: Option<usize>,
) -> Result<usize, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let bundle = eng.assets.borrow().source(&id, owner)?;
    if let Some(&i) = eng
        .assets
        .borrow()
        .by_path
        .get(&format!("gltf:{bundle}:{id}"))
    {
        return Ok(i);
    }
    add_gltf(eng, &id, bundle, None, true, None)
}

/// HLOD proxies belong to their placements, not the public model cache.
/// Reserve their asset indices across reloads, but do not share their
/// renderer resources with models whose lifetime is the bundle's.
pub(crate) fn load_hlod_proxy(eng: &Engine, id: &str, owner: usize) -> Result<usize, String> {
    let into = eng
        .assets
        .borrow()
        .by_path
        .get(&format!("gltf:{owner}:{id}"))
        .copied();
    add_gltf(eng, id, owner, into, false, None)
}

/// Adds glTF `id` to the renderer as a new asset, or `into` an existing
/// asset index (a refresh: its handle then names the new meshes).
pub(super) fn add_gltf(
    eng: &Engine,
    id: &str,
    owner: usize,
    into: Option<usize>,
    shared: bool,
    verified: Option<og_bundle::runtime::CookedModel>,
) -> Result<usize, String> {
    let start = crate::author::trace::start();
    let id = id.to_string();
    // A streamed model keeps its proxy for physics, hidden until its maps arrive.
    let group = eng.assets.borrow().group_from(&id, Some(owner));
    let source = match &group {
        Some(_) => format!("{id}#proxy"),
        None => id.clone(),
    };
    let formats = texture_formats(eng);
    let mut pending = std::collections::BTreeSet::new();
    let (model, textures, impostor) = {
        let assets = eng.assets.borrow();
        let model = if let Some(model) = verified {
            debug_assert_eq!(model.id, source);
            model
        } else {
            // An animated model's mesh is read again by what follows its pose (a
            // particle surface, a coat's scalp, a foot rig), which cannot wait
            // for a fetch; an HLOD proxy loads once per placement.
            let animated = assets
                .bundle_from(&id, Some(owner))?
                .0
                .output(&og_bundle::runtime::anim_id(&id))
                .is_ok();
            let (bytes, bundle) = if shared && !animated {
                assets.take_blob_from(&source, owner)?
            } else {
                assets.blob_from(&source, Some(owner))?
            };
            bundle
                .model(&source, bytes.bytes())
                .map_err(|e| e.to_string())?
        };
        let mut texture = |id: &str| {
            let answer = match assets.texture_from(id, Some(owner), formats.as_ref()) {
                Fetch::Ready(tex) => prepare_texture(eng, &tex, formats.as_ref()),
                Fetch::Pending => Fetch::Pending,
                Fetch::Failed(e) => return Err(e),
            };
            match answer {
                Fetch::Ready(d) => Ok(d),
                Fetch::Pending => {
                    assets.texture_facts(id, Some(owner))?;
                    pending.insert(id.to_string());
                    Ok(og_render::TextureSource::Rgba(
                        crate::world::stream::placeholder(),
                    ))
                }
                Fetch::Failed(e) => Err(format!("{id}: {e}")),
            }
        };
        let mut textures = Vec::with_capacity(model.textures.len());
        for t in &model.textures {
            // A texture another unstreamed model loaded (the cook writes one
            // per image and use, under one id) is shared, not decoded again.
            if shared
                && group.is_none()
                && eng
                    .render
                    .borrow()
                    .shared
                    .get(&owner)
                    .is_some_and(|s| s.has_texture(&t.id))
            {
                textures.push(og_render::TextureSource::Rgba(
                    crate::world::stream::placeholder(),
                ));
                continue;
            }
            textures.push(texture(&t.id)?);
        }
        // The impostor's atlases: a model whose atlases are missing draws
        // its meshes at every distance.
        // The material atlas (G5) is optional: a model cooked before it
        // shades its cards by the material's factors.
        let impostor = match &model.impostor {
            Some(i) => Some((
                [texture(&i.albedo)?, texture(&i.normal)?],
                i.material.as_deref().and_then(|m| texture(m).ok()),
            )),
            None => None,
        };
        (model, textures, impostor)
    };
    if !shared && let Some(index) = into {
        crate::present::hlod::release_proxy(&mut eng.render.borrow_mut(), handle(index));
    }
    let prepared: Vec<_> = if group.is_none() {
        model
            .textures
            .iter()
            .map(|t| &t.id)
            .filter(|id| !pending.contains(*id))
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    let (index, handles) = insert_model(
        eng,
        &id,
        group,
        model,
        textures,
        impostor,
        into,
        Some(owner),
        shared,
    )?;
    if !shared {
        eng.render
            .borrow_mut()
            .hlod
            .proxies
            .insert(handle(index), handles.clone());
    }
    {
        let mut rs = eng.render.borrow_mut();
        let awaiting: Vec<_> = rs
            .decoded
            .ids
            .iter()
            .filter(|(_, id)| pending.contains(*id))
            .map(|(&h, id)| (h, id.clone()))
            .collect();
        for item in awaiting {
            if !rs.decoded.pending.contains(&item) {
                rs.decoded.pending.push(item);
            }
        }
        let waiting: Vec<_> = rs
            .decoded
            .pending
            .iter()
            .filter(|(h, _)| handles.contains(h) || pending.contains(&rs.decoded.ids[h]))
            .map(|(h, _)| *h)
            .collect();
        if !waiting.is_empty() {
            rs.decoded
                .hidden_models
                .insert(handle(index), Some(waiting));
        }
    }
    // A prefractured model's chunks (`fracture { }`): og.destruction's.
    let fractured = {
        let assets = eng.assets.borrow();
        let owner = assets.entries[index].bundle;
        assets
            .bundle_from(&id, owner)
            .is_ok_and(|(b, _)| b.output(&format!("{id}#fracture")).is_ok())
    };
    if fractured {
        crate::bind::destruction::load_asset(eng, &id, index)?;
        eng.render.borrow_mut().scene.objects.prepare_debris = true;
    } else {
        eng.modules
            .destruction
            .assets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&handle(index));
    }
    forget_prepared(eng, &prepared);
    crate::author::trace::preparation(&format!("model {id}"), start);
    if shared {
        load_individuals(eng, &id, owner, index)?;
    }
    Ok(index)
}

/// Loads the other plants of model `id`'s set (`plant.variants`) with it,
/// for the covers that grow it.
fn load_individuals(eng: &Engine, id: &str, owner: usize, index: usize) -> Result<(), String> {
    let mut others = Vec::new();
    for at in 1.. {
        let other = og_bundle::runtime::individual_id(id, at);
        let cooked = (eng.assets.borrow())
            .bundle_from(id, Some(owner))
            .is_ok_and(|(b, _)| b.output(&other).is_ok());
        if !cooked {
            break;
        }
        others.push(handle(load_gltf_from(eng, &other, Some(owner))?));
    }
    let rs = &mut *eng.render.borrow_mut();
    if others.is_empty() {
        rs.individuals.remove(&handle(index));
    } else {
        rs.individuals.insert(handle(index), others);
    }
    Ok(())
}

/// Which of a part's coarser `levels` (finest first) a scattered copy of
/// `mesh` draws, by index: all that fit in a scatter
/// (`og_render::scatter_cull::SCATTER_LEVELS`), past that without those
/// that save the fewest triangles over a wood. A level is drawn from its
/// error's distance to the next one's, and the copies in that ring grow
/// with the square of it. `card` is the error of the impostor past them;
/// without one the coarsest is always kept, for all that lies beyond.
pub(crate) fn scatter_picks(
    geo: &crate::present::geometry::GeoState,
    scene: &og_render::RenderScene,
    mesh: og_render::MeshHandle,
    levels: &[(og_render::MeshHandle, f32)],
    card: Option<f32>,
) -> Vec<usize> {
    let mut picks: Vec<usize> = (0..levels.len()).collect();
    let tris = |m: og_render::MeshHandle| geo.level_triangles(scene, m) as f64;
    let ring = |error: f32| f64::from(error) * f64::from(error);
    let from = |k: usize| ring(levels[k].1);
    while picks.len() > og_render::ScatterLevels::default().len() {
        let saved = |at: usize| {
            let k = picks[at];
            let finer = at.checked_sub(1).map_or(mesh, |f| levels[picks[f]].0);
            let end = match (picks.get(at + 1), card) {
                (Some(&next), _) => from(next),
                (None, Some(card)) => ring(card),
                (None, None) => f64::INFINITY,
            };
            (tris(finer) - tris(levels[k].0)) * (end - from(k)).max(0.0)
        };
        let least = (0..picks.len())
            .min_by(|&a, &b| saved(a).total_cmp(&saved(b)))
            .expect("more than one level");
        picks.remove(least);
    }
    picks
}

/// Place each primitive in the same model space used by its impostor bake,
/// and its coarser levels (`levels`: per part, each level's mesh and its
/// error at the part's scale) with it.
fn scatter_meshes(
    geo: &mut crate::present::geometry::GeoState,
    scene: &mut og_render::RenderScene,
    parts: &crate::present::extract::Parts,
    levels: &[Vec<(og_render::MeshHandle, f32)>],
    card: Option<f32>,
) -> Vec<(
    og_render::MeshHandle,
    og_render::MeshHandle,
    og_render::ScatterLevels,
)> {
    let mut out: Vec<(_, _, og_render::ScatterLevels)> = Vec::new();
    for &(mesh, _, _) in parts {
        if out.iter().any(|&(source, ..)| source == mesh) {
            continue;
        }
        let placements: Vec<_> = parts.iter().filter(|p| p.0 == mesh).map(|p| p.2).collect();
        // A level's error where the part is placed largest.
        let mut lods = og_render::ScatterLevels::default();
        let first = parts.iter().zip(levels).find(|(p, _)| p.0 == mesh);
        let picks = first.map_or(Vec::new(), |(_, l)| {
            scatter_picks(geo, scene, mesh, l, card)
        });
        for (&k, to) in picks.iter().zip(lods.iter_mut()) {
            let placed = parts.iter().zip(levels).filter(|(p, _)| p.0 == mesh);
            let level: Option<Vec<_>> = placed.map(|(_, l)| l.get(k).copied()).collect();
            let Some(level) = level.filter(|l| !l.is_empty()) else {
                break;
            };
            let error = level.iter().map(|l| l.1).fold(0.0, f32::max);
            if placements != [glam::Mat4::IDENTITY] {
                geo.make_level(scene, level[0].0);
            }
            *to = Some((placed_mesh(scene, level[0].0, &placements), error));
        }
        out.push((mesh, placed_mesh(scene, mesh, &placements), lods));
    }
    out
}

/// `mesh` once at each of `placements`, as one mesh with its foliage
/// placed alike (itself where it stands once, as made).
fn placed_mesh(
    scene: &mut og_render::RenderScene,
    mesh: og_render::MeshHandle,
    placements: &[glam::Mat4],
) -> og_render::MeshHandle {
    if placements == [glam::Mat4::IDENTITY] {
        return mesh;
    }
    let placed = placed_data(scene.mesh(mesh).expect("loaded model mesh"), placements);
    let foliage = scene.mesh_foliage(mesh).map(|f| f.placed(placements));
    let placed = scene.add_mesh(placed);
    if foliage.is_some() {
        scene.set_mesh_foliage(placed, foliage);
    }
    placed
}

/// `source` once at each of `placements`, as one mesh.
pub(crate) fn placed_data(
    source: &og_render::MeshData,
    placements: &[glam::Mat4],
) -> og_render::MeshData {
    let mut placed = og_render::MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for &transform in placements {
        let normal = glam::Mat3::from_mat4(transform).inverse().transpose();
        let mirrored = transform.determinant() < 0.0;
        let base = placed.vertices.len() as u32;
        placed.vertices.extend(source.vertices.iter().map(|v| {
            let mut v = *v;
            v.position = transform.transform_point3(v.position.into()).to_array();
            v.normal = (normal * glam::Vec3::from(v.normal))
                .normalize_or_zero()
                .to_array();
            let tangent = glam::Vec4::from(v.tangent);
            v.tangent = transform
                .transform_vector3(tangent.truncate())
                .normalize_or_zero()
                .extend(if mirrored { -tangent.w } else { tangent.w })
                .to_array();
            v
        }));
        for &[a, b, c] in source.indices.as_chunks::<3>().0 {
            let triangle = if mirrored { [a, c, b] } else { [a, b, c] };
            placed.indices.extend(triangle.map(|i| i + base));
        }
    }
    placed
}

/// Adds a decoded model and its textures (in [`CookedModel::textures`]
/// order) to the renderer as asset `id`: a new asset, or `into` an existing
/// index. A cooked model (`bundle` is present) is registered under its
/// bundle and path (og.load.gltf answers it, a hot reload refreshes it);
/// an uncooked one (og.load.gltfData) is not. A streamed model is its proxy.
/// `impostor` holds its impostor's atlases (albedo, normal, and the
/// material atlas when it was baked), when it
/// has one. Answers the asset index and the model's textures in the scene.
/// A registered, unstreamed model shares identical textures and meshes with
/// the models loaded before, and its materials, its own, draw in the
/// batches of identical ones (og_bundle's `SharedParts`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_model(
    eng: &Engine,
    id: &str,
    group: Option<String>,
    mut model: og_bundle::runtime::CookedModel,
    textures: Vec<og_render::TextureSource>,
    impostor: Option<(
        [og_render::TextureSource; 2],
        Option<og_render::TextureSource>,
    )>,
    into: Option<usize>,
    bundle: Option<usize>,
    shared: bool,
) -> Result<(usize, Vec<og_render::TextureHandle>), String> {
    let id = id.to_string();
    let source = match &group {
        Some(_) => format!("{id}#proxy"),
        None => id.clone(),
    };
    let mut rs = eng.render.borrow_mut();
    // The meshes the model adds itself start here (the others are shared).
    let base = rs.scene.mesh_count();
    let mut prim_mesh = vec![0u32; model.primitives.len()];
    for (m, mesh) in model.meshes.iter().enumerate() {
        for p in mesh.primitives.clone() {
            if let Some(slot) = prim_mesh.get_mut(p) {
                *slot = m as u32;
            }
        }
    }
    let material_base = rs.scene.material_count();
    // Unstreamed models share identical textures and meshes with those
    // loaded before (a streamed one swaps its own stand-ins in place).
    let (mut parts, prim_meshes) = {
        let rs = &mut *rs;
        let shared = bundle
            .filter(|_| shared)
            .filter(|_| group.is_none())
            .map(|b| rs.shared.entry(b).or_default());
        model.add_to_cached_owned(&mut rs.scene, textures, shared)
    };
    for (h, t) in parts.textures.iter().zip(&model.textures) {
        rs.decoded.ids.insert(*h, t.id.clone());
        if let Some(bundle) = bundle {
            rs.decoded.bundles.insert(*h, bundle);
        }
    }
    let texture_handles = parts.textures.clone();
    // A model's copies (og.GroundCover, a scatter's roads) draw each
    // part where its node places it: a model whose nodes move or scale a
    // part carries that part placed in the model's space, which the
    // copies draw (the parts as made when every node is the identity).
    let scattered = impostor.is_some()
        || parts
            .parts
            .iter()
            .any(|&(_, _, local)| local != glam::Mat4::IDENTITY);
    // Each primitive's raycast BVH, cooked into the blob: loaded with the
    // mesh, so the first og.render.raycast builds nothing (a mesh shared
    // with a model loaded before has its own already).
    for (p, prim) in model.primitives.iter_mut().enumerate() {
        if let Some(&h) = prim_meshes.get(p)
            && h.index() >= base
        {
            crate::present::geometry::adopt_cooked_bvh(&mut rs, h, prim)
                .map_err(|e| format!("{source}: primitive {p}: {e}"))?;
        }
    }
    // The coarser levels of detail join the scene after the full meshes (a
    // shared mesh's are shared too). A streamed model draws its proxy (one
    // level) and then its full meshes without levels.
    let mut lod_sources = Vec::new();
    let lods = match group {
        Some(_) => None,
        None => {
            let mut alone = Default::default();
            let r = &mut *rs;
            let cache = match bundle.filter(|_| shared) {
                Some(bundle) => r.shared.entry(bundle).or_default(),
                None => &mut alone,
            };
            // The clusters hold every level (a skin's are its own copies').
            let skinned = model.skipped_skins > 0;
            let clustered = |scene: &og_render::RenderScene, mesh| {
                !skinned && scene.mesh_clusters(mesh).is_some()
            };
            let levels = model.add_lod_levels_cached(&mut r.scene, &prim_meshes, cache, clustered);
            for ((p, &mesh), own) in model.primitives.iter().zip(&prim_meshes).zip(&levels) {
                let full = (mesh, parts.materials[p.material]);
                for (k, &(level, error)) in own.iter().enumerate() {
                    if r.scene.mesh(level).is_some_and(|m| m.vertices.is_empty()) {
                        let made = crate::present::geometry::Unmade {
                            full,
                            material: p.lods[k + 1]
                                .material
                                .map_or(full.1, |m| parts.materials[m]),
                            level: k + 1,
                            error,
                            foliage: p.foliage.is_some(),
                        };
                        r.geo.unmade.insert(level, made);
                    }
                }
            }
            // A skinned model's levels keep which vertex each of theirs
            // is, for their skinned copies (og.CrowdAnimation's far levels).
            if model.skipped_skins > 0 {
                lod_sources = model
                    .primitives
                    .iter()
                    .zip(&levels)
                    .map(|(p, l)| {
                        l.iter()
                            .enumerate()
                            .map(|(k, &(mesh, _))| (mesh, p.lod_sources(k + 1)))
                            .collect()
                    })
                    .collect();
            }
            let prim_of = |mesh| prim_meshes.iter().position(|&m| m == mesh);
            // Each part's levels with their errors in the model's units: a
            // part's node scale is folded in.
            let model_parts = &parts.parts;
            let lod_materials = model_parts
                .iter()
                .map(|&(mesh, _, _)| {
                    prim_of(mesh)
                        .map(|p| {
                            model.primitives[p]
                                .lods
                                .iter()
                                .skip(1)
                                .map(|l| l.material.map(|m| parts.materials[m]))
                                .collect()
                        })
                        .unwrap_or_default()
                })
                .collect();
            let parts: Vec<Vec<(og_render::MeshHandle, f32)>> = model_parts
                .iter()
                .map(|&(mesh, _, local)| {
                    let s = local.to_scale_rotation_translation().0.abs().max_element();
                    prim_of(mesh)
                        .map(|p| levels[p].iter().map(|&(m, e)| (m, e * s)).collect())
                        .unwrap_or_default()
                })
                .collect();
            // The box about each part where its node places it.
            let model_sphere = (
                (model.min + model.max) * 0.5,
                ((model.max - model.min) * 0.5).length().max(1e-3),
            );
            let places = model_parts
                .iter()
                .map(|&(mesh, _, local)| {
                    prim_of(mesh).map_or([model.min, model.max], |p| {
                        let (lo, hi) = (model.primitives[p].min, model.primitives[p].max);
                        let at = local.transform_point3((lo + hi) * 0.5);
                        let half = (hi - lo) * 0.5;
                        let reach = local.x_axis.truncate().abs() * half.x
                            + local.y_axis.truncate().abs() * half.y
                            + local.z_axis.truncate().abs() * half.z;
                        [at - reach, at + reach]
                    })
                })
                .collect();
            // The impostor: the model's last level, a card drawn from
            // its atlases as a StandardMaterial (`map` the albedo,
            // `normalMap` the normal and depth, `roughnessMap` the
            // material atlas; og-render's `impostor`).
            let impostor = match (impostor, &model.impostor) {
                (Some(([albedo, normal], atlas)), Some(i)) => {
                    let albedo = rs.scene.add_texture_source(albedo);
                    let normal = rs.scene.add_texture_source(normal);
                    let atlas = atlas.map(|a| rs.scene.add_texture_source(a));
                    rs.decoded.ids.insert(albedo, i.albedo.clone());
                    rs.decoded.ids.insert(normal, i.normal.clone());
                    if let (Some(h), Some(id)) = (atlas, &i.material) {
                        rs.decoded.ids.insert(h, id.clone());
                    }
                    if let Some(bundle) = bundle {
                        for h in [Some(albedo), Some(normal), atlas].into_iter().flatten() {
                            rs.decoded.bundles.insert(h, bundle);
                        }
                    }
                    let material = rs.scene.add_standard_material(og_render::StandardMaterial {
                        map: albedo.slot(),
                        normalMap: normal.slot(),
                        roughnessMap: atlas.map_or(0, |a| a.slot()),
                        alphaTest: 0.5,
                        side: 2,
                        roughness: 0.85,
                        ..Default::default()
                    });
                    let grid = i.grid.clamp(2, og_render::MAX_IMPOSTOR_GRID);
                    Some((
                        og_render::Impostor {
                            material,
                            grid,
                            center: i.center,
                            radius: i.radius,
                            material_atlas: atlas.is_some(),
                            front_depth: i.front_depth,
                            below: i.below,
                            trim: i.trim,
                            error: i.error,
                        },
                        i.error,
                    ))
                }
                _ => None,
            };
            let scatter_meshes = match scattered {
                true => {
                    let rs = &mut *rs;
                    let card = impostor.as_ref().map(|i| i.1);
                    scatter_meshes(&mut rs.geo, &mut rs.scene, model_parts, &parts, card)
                }
                false => Vec::new(),
            };
            (parts.iter().any(|l| !l.is_empty())
                || impostor.is_some()
                || !scatter_meshes.is_empty())
            .then(|| {
                crate::present::extract::ModelLods::new(
                    parts,
                    lod_materials,
                    model_sphere,
                    places,
                    scatter_meshes,
                    impostor,
                )
            })
        }
    };
    // Its hair, after the parts with levels and copies: a mesh each, which
    // grows once it is drawn (`present::geometry::grow_coats`).
    let first_coat = parts.parts.len();
    let world = model.node_world();
    for c in std::mem::take(&mut model.coats) {
        let mesh = rs.scene.add_mesh(og_render::MeshData::default());
        let material = parts.materials[c.material];
        parts.parts.push((mesh, material, world[c.node]));
        parts.nodes.push(c.node);
        parts.node_offsets.push(glam::Mat4::IDENTITY);
        parts.shown.push(true);
        for v in &mut parts.variants {
            v.push(material);
        }
        rs.geo.ungrown.insert(mesh, c);
    }
    let stand_in = group.as_ref().map(|_| {
        let meshes: Vec<_> = prim_meshes
            .iter()
            .map(|&h| (h, og_render::MeshData::default()))
            .collect();
        let materials: Vec<_> = rs
            .scene
            .material_handles()
            .skip(material_base)
            .take(model.materials.len())
            .filter_map(|h| Some((h, *rs.scene.standard_material(h)?)))
            .collect();
        (meshes, materials)
    });
    let mut geometries = Vec::new();
    let mut materials = Vec::new();
    let mut material_names = Vec::new();
    // The colliders the cook baked (`collider true`), by Geometry handle.
    let mut baked: Vec<(u64, Vec<u8>)> = Vec::new();
    for &(mesh, material, _) in &parts.parts {
        let g = (rs.geometries.position(&mesh)).unwrap_or_else(|| rs.geometries.put(None, mesh));
        let m =
            (rs.materials.position(&material)).unwrap_or_else(|| rs.materials.put(None, material));
        if !geometries.contains(&handle(g)) {
            geometries.push(handle(g));
            let bake = prim_meshes
                .iter()
                .position(|&m| m == mesh)
                .and_then(|p| model.primitives[p].collider.clone());
            baked.extend(bake.map(|b| (handle(g), b)));
        }
        if !materials.contains(&handle(m)) {
            materials.push(handle(m));
            material_names.push(
                // By its glTF index; the default material has none and no name.
                parts
                    .materials
                    .iter()
                    .position(|h| *h == material)
                    .and_then(|i| model.materials.get(i))
                    .map_or_else(String::new, |m| m.name.clone()),
            );
        }
    }
    let mut assets = eng.assets.borrow_mut();
    let payload = Payload::Gltf {
        scenes: model.scenes.len() as u32,
        surfaces: Default::default(),
        geometries: geometries.clone(),
        materials,
        material_names,
        variants: model.variants.clone(),
        lights: model_lights(&model),
        shape: model.shape.map(Box::new),
        garment: Default::default(),
    };
    let index = match into {
        Some(i) => {
            assets.entries[i].status = Status::Ready;
            assets.entries[i].payload = payload;
            i
        }
        None => assets.push(&id, Status::Ready, payload),
    };
    // A streamed model is drawn first when a cell spawns it, fading in,
    // frames after now: its pipelines start now, so that frame waits for
    // none. A model loaded with the game is drawn in the loading frames.
    if group.is_some() {
        rs.scene.objects.prepare.extend(
            parts.parts[..first_coat]
                .iter()
                .map(|&(mesh, material, _)| (mesh, material)),
        );
    }
    // A model with levels cross-fades between them, each level drawn
    // partly hidden for the fade (`present::extract::frame::models`): the
    // pipelines of every level start now, so no turn of its level waits.
    if let Some(l) = &lods {
        for (k, &(mesh, material, _)) in parts.parts[..first_coat].iter().enumerate() {
            if group.is_none() {
                rs.scene.objects.prepare.push((mesh, material));
            }
            let mut levels = vec![(mesh, material)];
            for (j, &(level, _)) in l.parts.get(k).into_iter().flatten().enumerate() {
                levels.push((level, l.material(k, j + 1, material)));
            }
            // (A level no mesh is made of yet has the full mesh's pipelines.)
            let rs = &mut *rs;
            let (geo, scene) = (&rs.geo, &mut rs.scene);
            let own = levels[1..].iter().map(|&(level, material)| {
                match geo.unmade.contains_key(&level) {
                    true => (mesh, material),
                    false => (level, material),
                }
            });
            scene.objects.prepare.extend(own);
            rs.scene.set_mesh_levels(&levels);
        }
    }
    let part_rooms: Vec<u32> = match model.materials.iter().any(|m| m.surface.window_rooms > 0) {
        true => (parts.parts.iter())
            .map(|(_, m, _)| parts.materials.iter().position(|own| own == m))
            .map(|i| i.and_then(|i| model.materials.get(i)))
            .map(|m| m.map_or(0, |m| m.surface.window_rooms))
            .collect(),
        false => Vec::new(),
    };
    rs.models.insert(handle(index), parts.parts);
    // A merged geometry of its old parts no longer draws it.
    rs.merged_models.remove(&handle(index));
    // The models drawn from the parts it replaces are built again.
    rs.kept_models.forget();
    let sway = crate::present::extract::SwayModel {
        top: model.max.y,
        plant: !model.primitives.is_empty() && model.primitives.iter().all(|p| p.foliage.is_some()),
    };
    rs.sway.models.insert(handle(index), sway);
    match lods {
        Some(l) => rs.model_lods.insert(handle(index), l),
        None => rs.model_lods.remove(&handle(index)),
    };
    rs.fx.models.insert(
        handle(index),
        crate::present::fx::ModelInfo {
            id: id.clone(),
            group: group.clone(),
            meshes: prim_meshes,
            prim_mesh,
            part_nodes: parts.nodes,
            part_offsets: parts.node_offsets,
            part_shown: parts.shown,
            part_variants: parts.variants,
            part_rooms,
            first_coat,
            lod_sources,
        },
    );
    rs.fx.model_materials.insert(handle(index), parts.materials);
    if group.is_some() {
        rs.decoded.hidden_models.insert(handle(index), None);
    }
    assets.entries[index].bundle = bundle;
    if let Some(bundle) = bundle {
        assets.by_path.insert(format!("gltf:{bundle}:{id}"), index);
    }
    // Its geometries are physics meshes under their Geometry handles, for
    // convex and triangle-mesh colliders: built when a collider first names
    // one (modules::geometry_mesh, physics' mesh source), not copied for
    // every geometry here. A streamed model's are registered now, while they
    // are its proxy's, since physics collides with the proxy.
    let meshes: Vec<(u64, og_physics::MeshDesc)> = if group.is_some() {
        geometries
            .iter()
            .filter_map(|&h| {
                let m = *rs.geometries.get(index_of(h as f64)?)?;
                Some((h, crate::bind::modules::mesh_of(rs.scene.mesh(m)?)))
            })
            .collect()
    } else {
        Vec::new()
    };
    drop(assets);
    drop(rs);
    for (h, mesh) in meshes {
        if !eng.state.borrow().physics_meshes.contains_key(&h) {
            let _ = crate::bind::modules::set_mesh(eng, h, mesh);
        }
    }
    // Decoded now, between ticks: the step that first needs one builds
    // nothing.
    for (h, bytes) in baked {
        crate::bind::modules::set_baked_collider(eng, h, bytes)
            .map_err(|e| format!("{id}: geometry {h}: {e}"))?;
    }
    // Physics keeps the proxy's meshes; the renderer's take the full model
    // whenever its group is resident.
    if let (Some(group), Some((meshes, materials))) = (group, stand_in) {
        crate::world::stream::add_model(eng, &group, &id, meshes, materials);
    }
    Ok((index, texture_handles))
}
