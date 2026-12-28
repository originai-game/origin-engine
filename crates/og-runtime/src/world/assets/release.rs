//! Closing a runtime bundle after its placements and groups have gone.

use super::*;
use crate::host::codec::{Kind, RecordKind};
use std::collections::BTreeSet;

/// Single-source manifest of every `pub fn og_load_*` entry in `og-runtime` and
/// its bundle-ownership policy (`"bundle"` for bundle-owned assets torn down by
/// `close_bundle`, or `"static:<reason>"` for bundle lifecycle/query/uncooked
/// functions). Verified for exact bijection by the repo gate.
#[allow(dead_code)]
pub(crate) const ASSET_LOADERS: &[(&str, &str)] = &[
    ("og_load_animation", "bundle"),
    ("og_load_animgraph", "bundle"),
    (
        "og_load_bundle",
        "static:opens a bundle entry released via og_load_release",
    ),
    ("og_load_bundle_info", "static:read-only query on a bundle"),
    (
        "og_load_completions",
        "static:host completion journal query",
    ),
    (
        "og_load_data",
        "static:uncooked catalog data handle released via og_load_release",
    ),
    (
        "og_load_data_bytes",
        "static:read-only query on an uncooked data handle",
    ),
    (
        "og_load_data_json",
        "static:read-only query on an uncooked data handle",
    ),
    (
        "og_load_default_bundle",
        "static:boot bundle is permanent for engine lifetime",
    ),
    ("og_load_effect", "bundle"),
    ("og_load_emitter", "bundle"),
    ("og_load_environment", "bundle"),
    (
        "og_load_environment_data",
        "static:uncooked environment handle released via og_load_release",
    ),
    (
        "og_load_environment_info",
        "static:read-only query on an uncooked environment handle",
    ),
    (
        "og_load_environment_sun",
        "static:read-only query on a loaded environment map",
    ),
    ("og_load_error", "static:read-only load error query"),
    (
        "og_load_field",
        "static:stateless value copy of cooked field data",
    ),
    ("og_load_flipbook", "bundle"),
    ("og_load_font", "bundle"),
    (
        "og_load_font_info",
        "static:read-only query on a loaded font",
    ),
    ("og_load_gltf", "bundle"),
    (
        "og_load_gltf_data",
        "static:uncooked glTF handle released via og_load_release",
    ),
    (
        "og_load_gltf_info",
        "static:read-only query on a glTF asset",
    ),
    (
        "og_load_image_data",
        "static:uncooked image handle released via og_load_release",
    ),
    (
        "og_load_image_info",
        "static:read-only query on an uncooked image handle",
    ),
    (
        "og_load_image_pixels",
        "static:read-only pixel query on an uncooked image handle",
    ),
    ("og_load_look", "bundle"),
    (
        "og_load_look_info",
        "static:read-only query on a loaded look",
    ),
    ("og_load_lut", "bundle"),
    (
        "og_load_pack",
        "static:opens a pinned catalog pack bundle released via og_load_release",
    ),
    ("og_load_palette", "bundle"),
    ("og_load_post", "bundle"),
    ("og_load_prefab", "bundle"),
    ("og_load_progress", "static:read-only load progress query"),
    (
        "og_load_release",
        "static:releases an asset or bundle handle",
    ),
    (
        "og_load_replay_completions",
        "static:replays host load completion journal",
    ),
    ("og_load_rig", "bundle"),
    ("og_load_rig2d", "bundle"),
    ("og_load_scene", "bundle"),
    ("og_load_shader", "bundle"),
    ("og_load_sound", "bundle"),
    (
        "og_load_sound_info",
        "static:read-only query on a loaded sound",
    ),
    ("og_load_sound_variants", "bundle"),
    ("og_load_status", "static:read-only load status query"),
    ("og_load_texture", "bundle"),
    ("og_load_texture_array", "bundle"),
    ("og_load_tilemap", "bundle"),
    ("og_load_timeline", "bundle"),
    ("og_load_ui_material", "bundle"),
    ("og_load_vfx", "bundle"),
    ("og_load_video", "bundle"),
    (
        "og_load_video_info",
        "static:read-only query on a loaded video",
    ),
];

pub(crate) fn release_bundle(eng: &Engine, bundle: usize) -> Result<(), String> {
    {
        let mut a = eng.assets.borrow_mut();
        a.entries[bundle].status = Status::Pending;
        a.pending_releases.insert(bundle);
    }
    if !eng.stepping.get() {
        resolve_releases(eng);
    }
    Ok(())
}

/// Presentation-only completion: no world commands, events or load journal.
pub(crate) fn resolve_releases(eng: &Engine) {
    let pending = std::mem::take(&mut eng.assets.borrow_mut().pending_releases);
    for bundle in pending {
        if let Err(reason) = close_bundle(eng, bundle) {
            eng.assets.borrow_mut().entries[bundle].status =
                Status::Failed(format!("bundle release refused: {reason}"));
        }
    }
    // The released bundles' terrains nothing names any more (none to free
    // in an engine that loaded none: the 3D world's engine module).
    if eng
        .render
        .borrow_detached()
        .terrain
        .loaded
        .iter()
        .next()
        .is_some()
    {
        crate::bind::terrain::free_released(eng);
    }
}

/// A record that names what a release looks for.
pub(crate) enum Naming {
    /// A live component or resource, by its schema.
    Live(String),
    /// A persisted cell's kept component, by its schema.
    Kept(String),
}

/// The first record `names` says names what a release looks for: a
/// component on a live entity, a resource, or a component a live cell
/// keeps for its next load. Decodes every row it reads, so only a release
/// runs it.
pub(crate) fn naming(
    eng: &Engine,
    world: &og_ecs::World,
    names: &dyn Fn(&Layout, &Value) -> bool,
) -> Option<Naming> {
    for layout in eng.state.borrow().layouts.values() {
        let used = match layout.kind {
            RecordKind::Component => {
                let rows = crate::present::extract::column_rows(world, layout);
                rows.iter().any(|(e, _)| {
                    let id = world.id_by_name(&layout.schema).expect("registered layout");
                    world
                        .get_bytes(Entity::from_bits(e), id)
                        .ok()
                        .is_some_and(|b| names(layout, &layout.decode_kept(b)))
                })
            }
            RecordKind::Resource => world
                .id_by_name(&layout.schema)
                .ok()
                .and_then(|id| world.resource_bytes(id).ok())
                .is_some_and(|b| names(layout, &layout.decode_kept(b))),
            RecordKind::Event => false,
        };
        if used {
            return Some(Naming::Live(layout.schema.clone()));
        }
    }
    let store = crate::world::stream::cells::store(eng)?;
    let store = crate::world::stream::cell_store::lock(&store);
    let state = eng.state.borrow();
    for (&cell, rows) in &store.kept {
        if !world.is_alive(Entity::from_bits(cell)) {
            continue;
        }
        for row in rows {
            for (name, _, bytes) in &row.components {
                if let Some(layout) = state.layouts.get(name)
                    && names(layout, &layout.decode_kept(bytes.clone()))
                {
                    return Some(Naming::Kept(name.clone()));
                }
            }
        }
    }
    None
}

/// Refuses `call` while a record names one of `wanted`, handles of one of
/// `columns` (a field holding one, or a list holding one), as
/// og.terrain.destroy refuses; reading the records refuses it inside a
/// system too.
pub(crate) fn refuse_named(
    eng: &Engine,
    call: &str,
    what: &str,
    columns: &[&str],
    wanted: &[u64],
) -> Result<(), String> {
    let world = eng.world_ref().map_err(|e| format!("{call}: {e}"))?;
    let names = |layout: &crate::host::codec::Layout, row: &Value| {
        layout.fields.iter().any(|f| {
            if !columns.contains(&f.column.as_str()) {
                return false;
            }
            let value = &row[&f.name];
            let is = |v: &Value| v.as_u64().is_some_and(|h| wanted.contains(&h));
            value
                .as_array()
                .map_or_else(|| is(value), |vs| vs.iter().any(is))
        })
    };
    match naming(eng, &world, &names) {
        Some(Naming::Live(record)) => Err(format!(
            "{call}: a {record} still names the {what}; despawn or change it first"
        )),
        Some(Naming::Kept(record)) => Err(format!(
            "{call}: a {record} an unloaded cell keeps still names the {what}"
        )),
        None => Ok(()),
    }
}

fn close_bundle(eng: &Engine, bundle: usize) -> Result<(), String> {
    let (indices, geometries, materials) = {
        let a = eng.assets.borrow();
        if a.default_bundle == Some(bundle) {
            return Err("the boot bundle cannot be released".into());
        }
        if let Some((&dependent, _)) = a.required.iter().find(|(i, deps)| {
            **i != bundle
                && matches!(a.entries[**i].payload, Payload::Bundle { .. })
                && deps.contains(&bundle)
        }) {
            return Err(format!(
                "{} still requires this delivery bundle",
                a.entries[dependent].path
            ));
        }
        let mut indices = BTreeSet::from([bundle]);
        let mut geometries = BTreeSet::new();
        let mut materials = BTreeSet::new();
        for (i, e) in a
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.bundle == Some(bundle))
        {
            indices.insert(i);
            match &e.payload {
                Payload::Gltf {
                    geometries: gs,
                    materials: ms,
                    ..
                } => {
                    geometries.extend(gs);
                    materials.extend(ms);
                }
                Payload::Scene(_) | Payload::SceneWaiting { .. } | Payload::None => {}
                _ => {
                    return Err(format!(
                        "{} still owns {}; release its loads first",
                        a.entries[bundle].path, e.path
                    ));
                }
            }
        }
        (indices, geometries, materials)
    };
    crate::world::stream::check_bundle_release(eng, bundle)?;
    let world = eng.world_ref()?;
    let handles: BTreeSet<_> = indices.iter().map(|&i| handle(i)).collect();

    // Compute every bundle-owned asset handle across all loaders so live ECS
    // references block premature release and teardown leaves zero stale cache
    // or GPU entries.
    //
    // CRITICAL TERRAIN HAZARD: `resolve_releases` runs `close_bundle` BEFORE
    // `bind/terrain/release.rs::free_released` (which intentionally defers
    // freeing terrain while an `og.Terrain` or heightfield collider references
    // it). Skip releasing any texture owned by a still-live terrain so live
    // terrain layer textures are never destroyed prematurely.
    struct BundleAssets {
        live_terrain_texture_ids: BTreeSet<String>,
        candidate_meshes: BTreeSet<og_render::MeshHandle>,
        candidate_textures: BTreeSet<og_render::TextureHandle>,
        texture_handles: BTreeSet<u64>,
        texture_arrays: BTreeSet<usize>,
        texture_array_handles: BTreeSet<u64>,
        sounds: BTreeSet<usize>,
        sound_handles: BTreeSet<u64>,
        fonts: BTreeSet<usize>,
        font_handles: BTreeSet<u64>,
        shaders: BTreeSet<usize>,
        shader_handles: BTreeSet<u64>,
        posts: BTreeSet<usize>,
        post_handles: BTreeSet<u64>,
        ui_materials: BTreeSet<usize>,
        ui_material_handles: BTreeSet<u64>,
        palettes: BTreeSet<usize>,
        palette_handles: BTreeSet<u64>,
        looks: BTreeSet<usize>,
        look_handles: BTreeSet<u64>,
        luts: BTreeSet<usize>,
        lut_handles: BTreeSet<u64>,
        envs: BTreeSet<usize>,
        env_handles: BTreeSet<u64>,
        flipbooks: BTreeSet<u64>,
        tilemaps: BTreeSet<u64>,
        rigs2d: BTreeSet<u64>,
        instance_sets: BTreeSet<usize>,
        instance_set_handles: BTreeSet<u64>,
        skeleton_handles: BTreeSet<u64>,
        clip_handles: BTreeSet<u64>,
        graph_handles: BTreeSet<u64>,
        makeup_handles: BTreeSet<u64>,
        rig_handles: BTreeSet<u64>,
        nav_handles: BTreeSet<u64>,
        behaviour_handles: BTreeSet<u64>,
        timeline_handles: BTreeSet<u64>,
        videos: BTreeSet<usize>,
        video_handles: BTreeSet<u64>,
        effects: BTreeSet<usize>,
        effect_handles: BTreeSet<u64>,
        emitters: BTreeSet<usize>,
        emitter_handles: BTreeSet<u64>,
        vfx: BTreeSet<usize>,
        vfx_handles: BTreeSet<u64>,
    }

    let ba = {
        let a = eng.assets.borrow();
        let rs = eng.render.borrow();
        let mut live_terrain_texture_ids = BTreeSet::new();
        let mut live_terrain_textures = BTreeSet::new();
        for (_, t) in rs.terrain.loaded.iter() {
            for (asset_id, _) in &t.owned {
                live_terrain_texture_ids.insert(asset_id.clone());
                if let Some(&k) = a.by_path.get(&format!("texture:{asset_id}"))
                    && let Some(&h) = rs.textures.get(k)
                {
                    live_terrain_textures.insert(h);
                    if let Some(n) = rs.scene.texture_normal(h) {
                        live_terrain_textures.insert(n);
                    }
                    if let Some(s) = rs.feel.sway.get(&h) {
                        live_terrain_textures.insert(s.texture);
                    }
                    if let Some(&idx) = rs.art.index_of.get(&h) {
                        live_terrain_textures.insert(idx);
                    }
                }
            }
        }

        let mut candidate_meshes = BTreeSet::new();
        for &i in &indices {
            let key = handle(i);
            if let Some(parts) = rs.models.get(&key) {
                candidate_meshes.extend(parts.iter().map(|(m, _, _)| *m));
            }
            if let Some(lods) = rs.model_lods.get(&key) {
                candidate_meshes.extend(lods.parts.iter().flatten().map(|(m, _)| *m));
                for (raw, placed, levels) in &lods.scatter_meshes {
                    candidate_meshes.extend([*raw, *placed]);
                    candidate_meshes.extend(levels.iter().flatten().map(|(m, _)| *m));
                }
            }
            if let Some(model) = rs.fx.models.get(&key) {
                candidate_meshes.extend(model.meshes.iter().copied());
            }
        }
        let candidate_textures: BTreeSet<_> = rs
            .decoded
            .bundles
            .iter()
            .filter(|(h, owner)| **owner == bundle && !live_terrain_textures.contains(h))
            .map(|(&h, _)| h)
            .collect();
        let texture_handles: BTreeSet<u64> = rs
            .textures
            .iter()
            .filter(|(_, h)| candidate_textures.contains(h))
            .map(|(i, _)| handle(i))
            .collect();

        let texture_arrays: BTreeSet<usize> = rs
            .texture_arrays
            .iter()
            .enumerate()
            .filter(|(_, arr)| arr.bundle == Some(bundle))
            .map(|(i, _)| i)
            .collect();
        let texture_array_handles: BTreeSet<u64> =
            texture_arrays.iter().map(|&i| handle(i)).collect();

        let sounds: BTreeSet<usize> = a
            .sound_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&i, _)| i)
            .collect();
        let sound_handles: BTreeSet<u64> = sounds
            .iter()
            .filter_map(|&i| a.sound_handles.get(i).copied())
            .filter(|&h| h != 0)
            .collect();

        let fonts: BTreeSet<usize> = a
            .fonts
            .iter()
            .enumerate()
            .filter(|(_, f)| f.bundle == Some(bundle))
            .map(|(i, _)| i)
            .collect();
        let font_handles: BTreeSet<u64> = fonts.iter().map(|&i| handle(i)).collect();

        let shaders: BTreeSet<usize> = rs
            .shader_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&i, _)| i)
            .collect();
        let shader_handles: BTreeSet<u64> = shaders.iter().map(|&i| handle(i)).collect();

        let posts: BTreeSet<usize> = rs
            .views
            .post_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&i, _)| i)
            .collect();
        let post_handles: BTreeSet<u64> = posts.iter().map(|&i| handle(i)).collect();

        let ui_materials = rs.ui_draw.bundle_indices(bundle);
        let ui_material_handles: BTreeSet<u64> = ui_materials.iter().map(|&i| handle(i)).collect();

        let palettes: BTreeSet<usize> = rs
            .fx
            .look
            .palette_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&i, _)| i)
            .collect();
        let palette_handles: BTreeSet<u64> = palettes.iter().map(|&i| handle(i)).collect();

        let looks: BTreeSet<usize> = rs
            .fx
            .look
            .look_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&i, _)| i)
            .collect();
        let look_handles: BTreeSet<u64> = looks.iter().map(|&i| handle(i)).collect();

        let luts: BTreeSet<usize> = rs
            .fx
            .lut_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&i, _)| i)
            .collect();
        let lut_handles: BTreeSet<u64> = luts.iter().map(|&i| handle(i)).collect();

        let envs: BTreeSet<usize> = rs
            .env
            .map_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&i, _)| i)
            .collect();
        let env_handles: BTreeSet<u64> = envs.iter().map(|&i| handle(i)).collect();

        let flipbooks: BTreeSet<u64> = a
            .flipbook_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&h, _)| h)
            .collect();
        let tilemaps: BTreeSet<u64> = a
            .tilemap_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&h, _)| h)
            .collect();
        let rigs2d: BTreeSet<u64> = a
            .rig2d_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&h, _)| h)
            .collect();

        let instance_sets: BTreeSet<usize> = rs
            .terrain
            .instance_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&i, _)| i)
            .collect();
        let instance_set_handles: BTreeSet<u64> =
            instance_sets.iter().map(|&i| handle(i)).collect();

        let (skeleton_handles, clip_handles, graph_handles, rig_handles) =
            eng.state.borrow().anim_assets.bundle_handles(bundle);

        let (nav_handles, behaviour_handles) = {
            let agents = eng.modules.agents.borrow();
            (
                agents
                    .nav_bundles
                    .iter()
                    .filter(|(_, owner)| **owner == bundle)
                    .map(|(&h, _)| h)
                    .collect(),
                agents
                    .behaviour_bundles
                    .iter()
                    .filter(|(_, owner)| **owner == bundle)
                    .map(|(&h, _)| h)
                    .collect(),
            )
        };
        let makeup_handles = (rs.fx.makeups.iter())
            .filter(|(_, m)| m.models().any(|a| handles.contains(&a)))
            .map(|(&h, _)| h)
            .collect();
        let timeline_handles = crate::bind::timeline::bundle_handles(eng.id, bundle);

        let videos: BTreeSet<usize> = rs
            .video_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&i, _)| i)
            .collect();
        let video_handles: BTreeSet<u64> = videos.iter().map(|&i| handle(i)).collect();

        let mut bundle_effects = BTreeSet::new();
        let mut bundle_effect_render = BTreeSet::new();
        for (i, &h) in rs.effects.handles.iter().enumerate() {
            let owned = rs.effects.bundles.get(&i) == Some(&bundle);
            let uses_tex = rs
                .scene
                .effect_material(h)
                .is_some_and(|m| m.textures().any(|t| candidate_textures.contains(&t)));
            if owned || uses_tex {
                bundle_effects.insert(i);
                bundle_effect_render.insert(h);
            }
        }
        let bundle_effect_handles: BTreeSet<u64> =
            bundle_effects.iter().map(|&i| handle(i)).collect();

        let mut bundle_emitters = BTreeSet::new();
        let mut bundle_emitter_render = BTreeSet::new();
        loop {
            let before = bundle_emitters.len();
            for (i, &h) in rs.fx.emitters.iter().enumerate() {
                if bundle_emitters.contains(&i) {
                    continue;
                }
                let owned = rs.fx.emitter_bundles.get(&i) == Some(&bundle);
                let uses_bundle = rs.scene.emitter(h).is_some_and(|e| {
                    e.texture.is_some_and(|t| candidate_textures.contains(&t))
                        || matches!(e.shape, og_render::EmitterShape::Mesh { mesh } if candidate_meshes.contains(&mesh))
                        || matches!(e.render, og_render::ParticleRender::Mesh { mesh } if candidate_meshes.contains(&mesh))
                        || e.effect.is_some_and(|m| bundle_effect_render.contains(&m))
                        || e.sub_emitters
                            .iter()
                            .any(|s| bundle_emitter_render.contains(&s.emitter))
                });
                if owned || uses_bundle {
                    bundle_emitters.insert(i);
                    bundle_emitter_render.insert(h);
                }
            }
            if bundle_emitters.len() == before {
                break;
            }
        }
        let bundle_emitter_handles: BTreeSet<u64> =
            bundle_emitters.iter().map(|&i| handle(i)).collect();

        let mut bundle_vfx = BTreeSet::new();
        if let Some(reg) = &rs.effects.vfx {
            let loaded = crate::bind::vfx::lock(reg);
            for (i, l) in loaded.iter().enumerate() {
                let owned = l.bundle == Some(bundle);
                let uses_bundle = l.links.iter().any(|lk| match lk {
                    crate::bind::vfx::Link::Emitter(_, h) => bundle_emitter_render.contains(h),
                    crate::bind::vfx::Link::Mesh(mesh, mat) => {
                        candidate_meshes.contains(mesh) || bundle_effect_render.contains(mat)
                    }
                    crate::bind::vfx::Link::Effect(Some(mat)) => bundle_effect_render.contains(mat),
                    crate::bind::vfx::Link::Decal { texture, normal } => [texture, normal]
                        .into_iter()
                        .flatten()
                        .any(|t| candidate_textures.contains(t)),
                    crate::bind::vfx::Link::Solid {
                        meshes, textures, ..
                    } => {
                        meshes.iter().any(|(m, _)| candidate_meshes.contains(m))
                            || textures.iter().any(|t| candidate_textures.contains(t))
                    }
                    _ => false,
                });
                if owned || uses_bundle {
                    bundle_vfx.insert(i);
                }
            }
        }
        let bundle_vfx_handles: BTreeSet<u64> = bundle_vfx
            .iter()
            .map(|&i| crate::bind::vfx::handle(i) as u64)
            .collect();

        BundleAssets {
            live_terrain_texture_ids,
            candidate_meshes,
            candidate_textures,
            texture_handles,
            texture_arrays,
            texture_array_handles,
            sounds,
            sound_handles,
            fonts,
            font_handles,
            shaders,
            shader_handles,
            posts,
            post_handles,
            ui_materials,
            ui_material_handles,
            palettes,
            palette_handles,
            looks,
            look_handles,
            luts,
            lut_handles,
            envs,
            env_handles,
            flipbooks,
            tilemaps,
            rigs2d,
            instance_sets,
            instance_set_handles,
            skeleton_handles,
            clip_handles,
            graph_handles,
            makeup_handles,
            rig_handles,
            nav_handles,
            behaviour_handles,
            timeline_handles,
            videos,
            video_handles,
            effects: bundle_effects,
            effect_handles: bundle_effect_handles,
            emitters: bundle_emitters,
            emitter_handles: bundle_emitter_handles,
            vfx: bundle_vfx,
            vfx_handles: bundle_vfx_handles,
        }
    };

    // A custom component or resource can keep a model/scene or any loaded
    // handle from this bundle just as built-in records can.
    let referenced = |layout: &Layout, row: &Value| {
        layout.fields.iter().any(|f| {
            let owned = match f.kind {
                Kind::Asset => {
                    let col = og_api::host::RECORDS
                        .iter()
                        .find(|r| r.schema == layout.schema)
                        .and_then(|r| r.fields.iter().find(|field| field.name == f.name))
                        .map(|field| field.column)
                        .or_else(|| (!f.column.is_empty()).then_some(f.column.as_str()));
                    match col {
                        Some("Texture") => &ba.texture_handles,
                        Some("TextureArray") => &ba.texture_array_handles,
                        Some("Sound") => &ba.sound_handles,
                        Some("Font") => &ba.font_handles,
                        Some("Shader") => &ba.shader_handles,
                        Some("Post") => &ba.post_handles,
                        Some("UiMaterial") => &ba.ui_material_handles,
                        Some("Palette") => &ba.palette_handles,
                        Some("FxLook") => &ba.look_handles,
                        Some("Lut") => &ba.lut_handles,
                        Some("EnvironmentMap") => &ba.env_handles,
                        Some("FlipbookSheet") => &ba.flipbooks,
                        Some("TilemapAsset") => &ba.tilemaps,
                        Some("Rig2D") => &ba.rigs2d,
                        Some("InstanceSet") => &ba.instance_set_handles,
                        Some("SkeletonAsset") => &ba.skeleton_handles,
                        Some("ClipAsset") => &ba.clip_handles,
                        Some("GraphAsset") => &ba.graph_handles,
                        Some("CrowdMakeup") => &ba.makeup_handles,
                        Some("Rig") => &ba.rig_handles,
                        Some("Navigation") => &ba.nav_handles,
                        Some("Behaviour") => &ba.behaviour_handles,
                        Some("TimelineAsset") => &ba.timeline_handles,
                        Some("Video") => &ba.video_handles,
                        Some("ParticleEmitter") => &ba.emitter_handles,
                        Some("EffectMaterial") => &ba.effect_handles,
                        Some("VfxAsset") => &ba.vfx_handles,
                        // TerrainData is intentionally deferred to bind/terrain/release.rs::free_released.
                        Some("TerrainData") => return false,
                        Some(c) if c != "Asset" => return false,
                        _ => &handles,
                    }
                }
                Kind::Sound => &ba.sound_handles,
                Kind::Geometry => &geometries,
                Kind::Material => &materials,
                _ => return false,
            };
            let value = &row[&f.name];
            let contains = |v: &Value| v.as_u64().is_some_and(|h| owned.contains(&h));
            value
                .as_array()
                .map_or_else(|| contains(value), |vs| vs.iter().any(contains))
        })
    };
    match naming(eng, &world, &referenced) {
        Some(Naming::Live(schema)) => {
            return Err(format!(
                "{schema} still references this bundle; despawn its placements and clear its handles before releasing it"
            ));
        }
        Some(Naming::Kept(name)) => {
            return Err(format!(
                "a persisted cell's {name} still references this bundle; discard its kept entities before releasing it"
            ));
        }
        None => {}
    }
    if crate::present::hlod::bundle_in_use(&world, &eng.render.borrow(), bundle) {
        return Err("an HLOD placement still references this bundle; despawn it before releasing the bundle".into());
    }
    {
        let mut rs = eng.render.borrow_mut();
        let prepared = rs.decoded.prepared_ids();
        if !prepared.is_empty() {
            let a = eng.assets.borrow();
            let prepared: Vec<_> = match &a.entries[bundle].payload {
                Payload::Bundle { bundle, .. } => bundle
                    .manifest()
                    .outputs()
                    .filter(|o| {
                        o.ty == "og.Texture"
                            && prepared.contains(&o.id)
                            && !ba.live_terrain_texture_ids.contains(&o.id)
                    })
                    .map(|o| o.id.clone())
                    .collect(),
                _ => Vec::new(),
            };
            let mut closed = Vec::new();
            let mut kept = Vec::new();
            for (owner, entry) in a.entries.iter().enumerate() {
                let Payload::Bundle { bundle: source, .. } = &entry.payload else {
                    continue;
                };
                for output in source
                    .manifest()
                    .outputs()
                    .filter(|o| prepared.contains(&o.id))
                {
                    let Ok(texture) = a.blob_from(&output.id, Some(owner)).and_then(|(b, s)| {
                        s.texture(&output.id, b.bytes()).map_err(|e| e.to_string())
                    }) else {
                        continue;
                    };
                    if owner == bundle {
                        closed.push(texture);
                    } else {
                        kept.push(texture);
                    }
                }
            }
            let formats = rs.backend.as_ref().and_then(|b| b.texture_formats());
            rs.decoded.forget_sources(&closed, &kept, formats.as_ref());
        }
        crate::present::hlod::release_bundle(&world, &mut rs, bundle);
        let mut meshes = BTreeSet::new();
        let mut render_materials = BTreeSet::new();
        for &i in &indices {
            let key = handle(i);
            rs.decoded.hidden_models.remove(&key);
            if let Some(parts) = rs.models.remove(&key) {
                for (mesh, material, _) in parts {
                    meshes.insert(mesh);
                    render_materials.insert(material);
                }
            }
            if let Some(lods) = rs.model_lods.remove(&key) {
                meshes.extend(lods.parts.into_iter().flatten().map(|(m, _)| m));
                render_materials.extend(lods.materials.into_iter().flatten().flatten());
                for (raw, placed, levels) in lods.scatter_meshes {
                    meshes.extend([raw, placed]);
                    meshes.extend(levels.into_iter().flatten().map(|(m, _)| m));
                }
            }
            if let Some(model) = rs.fx.models.remove(&key) {
                meshes.extend(model.meshes);
            }
            if let Some(ms) = rs.fx.model_materials.remove(&key) {
                render_materials.extend(ms);
            }
            rs.sway.models.remove(&key);
            rs.individuals.remove(&key);
        }

        // Scrub unreferenced FX caches that belonged to or pointed into the
        // closing bundle so no dangling mesh or texture handles survive, and
        // reload paths will fetch fresh assets if the bundle is re-opened.
        for &i in &ba.effects {
            if let Some(&h) = rs.effects.handles.get(i)
                && let Some(mut m) = rs.scene.effect_material(h).cloned()
            {
                if m.main
                    .texture
                    .is_some_and(|t| ba.candidate_textures.contains(&t))
                {
                    m.main.texture = None;
                }
                if let Some(mask) = &mut m.mask
                    && mask
                        .texture
                        .is_some_and(|t| ba.candidate_textures.contains(&t))
                {
                    mask.texture = None;
                }
                if let Some(er) = &mut m.erosion
                    && er
                        .noise
                        .texture
                        .is_some_and(|t| ba.candidate_textures.contains(&t))
                {
                    er.noise.texture = None;
                }
                if let Some(fl) = &mut m.flow
                    && fl
                        .map
                        .texture
                        .is_some_and(|t| ba.candidate_textures.contains(&t))
                {
                    fl.map.texture = None;
                }
                for map in &mut m.shader_maps {
                    if map.is_some_and(|t| ba.candidate_textures.contains(&t)) {
                        *map = None;
                    }
                }
                rs.scene.set_effect_material(h, m);
            }
            rs.effects.bundles.remove(&i);
        }
        rs.effects.paths.retain(|_, i| !ba.effects.contains(i));

        for &i in &ba.emitters {
            if let Some(&h) = rs.fx.emitters.get(i)
                && let Some(mut e) = rs.scene.emitter(h).cloned()
            {
                if e.texture
                    .is_some_and(|t| ba.candidate_textures.contains(&t))
                {
                    e.texture = None;
                }
                if matches!(e.shape, og_render::EmitterShape::Mesh { mesh } if ba.candidate_meshes.contains(&mesh))
                {
                    e.shape = og_render::EmitterShape::Point;
                }
                if matches!(e.render, og_render::ParticleRender::Mesh { mesh } if ba.candidate_meshes.contains(&mesh))
                {
                    e.render = og_render::ParticleRender::Billboard;
                }
                rs.scene.set_emitter(h, e);
            }
            rs.fx.emitter_bundles.remove(&i);
            if let Some(host) = &rs.fx.host {
                crate::bind::particles::lock(host).emitters.remove(&i);
            }
        }
        rs.fx
            .by_path
            .retain(|k, i| !(k.starts_with("emitter:") && ba.emitters.contains(i)));

        // The effects' solids' materials, their own (a selection shares them).
        let mut solids = Vec::new();
        if let Some(reg) = &rs.effects.vfx
            && !ba.vfx.is_empty()
        {
            let mut loaded = crate::bind::vfx::lock(reg);
            for &i in &ba.vfx {
                if let Some(slot) = loaded.get_mut(i) {
                    solids.extend(slot.links.iter().filter_map(|link| match link {
                        crate::bind::vfx::Link::Solid { material, .. } => Some(*material),
                        _ => None,
                    }));
                    *slot = std::sync::Arc::new(crate::bind::vfx::Loaded {
                        id: String::new(),
                        bundle: None,
                        vfx: slot.vfx.clone(),
                        links: vec![crate::bind::vfx::Link::None; slot.links.len()],
                        contacts: vec![None; slot.contacts.len()],
                        lives: vec![0.0; slot.lives.len()],
                        has_emitters: false,
                        has_sim_elements: false,
                    });
                }
            }
        }

        for material in solids {
            rs.scene.remove_material(material);
        }

        // Tear down sibling render/GPU caches owned by this bundle.
        for &i in &ba.texture_arrays {
            let removed = rs.texture_arrays.get_mut(i).and_then(|arr| {
                arr.id.clear();
                arr.bundle = None;
                arr.handle.take()
            });
            if let Some(h) = removed {
                rs.scene.remove_texture_array(h);
            }
        }
        rs.decoded
            .arrays_pending
            .retain(|i| !ba.texture_arrays.contains(i));

        rs.atmo.shader_paths.retain(|_, i| !ba.shaders.contains(i));
        for &i in &ba.shaders {
            rs.shader_bundles.remove(&i);
            rs.released_shaders.insert(i);
        }

        rs.views.post_paths.retain(|_, i| !ba.posts.contains(i));
        for &i in &ba.posts {
            rs.views.post_bundles.remove(&i);
        }

        rs.ui_draw.release_bundle(&ba.ui_materials);

        for &i in &ba.palettes {
            let removed = rs
                .fx
                .look
                .palettes
                .get_mut(i)
                .map(|slot| (std::mem::take(&mut slot.0), slot.1.take()));
            if let Some((id, h)) = removed {
                if let Some(h) = h {
                    rs.scene.remove_palette(h);
                }
                rs.fx.look.palette_by_path.remove(&id);
            }
            rs.fx.look.palette_bundles.remove(&i);
        }

        for &i in &ba.looks {
            let removed = rs.fx.look.looks.get_mut(i).map(|slot| {
                slot.values.clear();
                slot.resident = false;
                std::mem::take(&mut slot.id)
            });
            if let Some(id) = removed {
                rs.fx.look.by_path.remove(&id);
            }
            rs.fx.look.look_bundles.remove(&i);
            if rs.fx.look.applied == Some(i) {
                rs.fx.look.applied = None;
            }
        }

        for &i in &ba.luts {
            let removed = rs
                .fx
                .luts
                .get_mut(i)
                .map(|slot| (std::mem::take(&mut slot.id), slot.handle.take()));
            if let Some((id, h)) = removed {
                if let Some(h) = h {
                    rs.scene.remove_lut(h);
                }
                rs.fx.by_path.remove(&format!("lut:{id}"));
            }
            rs.fx.lut_bundles.remove(&i);
        }

        for &i in &ba.envs {
            let removed = rs
                .env
                .maps
                .get_mut(i)
                .map(|slot| (std::mem::take(&mut slot.0), slot.1.take()));
            if let Some((id, h)) = removed {
                if let Some(h) = h {
                    rs.scene.remove_environment_map(h);
                }
                rs.env.by_path.remove(&id);
            }
            rs.env.map_bundles.remove(&i);
        }

        for &i in &ba.instance_sets {
            rs.terrain.instance_bundles.remove(&i);
            if let Some(slot) = rs.terrain.instance_sets.get_mut(i) {
                *slot = None;
            }
        }
        rs.terrain
            .instance_ids
            .retain(|_, i| !ba.instance_sets.contains(i));

        crate::present::fx::release_bakes(&mut rs, &ba.skeleton_handles, &ba.clip_handles);
        rs.fx.makeups.retain(|h, _| !ba.makeup_handles.contains(h));
        let skin_keys: Vec<String> = rs
            .fx
            .skin_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(k, _)| k.clone())
            .collect();
        for key in skin_keys {
            rs.fx.skin_bundles.remove(&key);
            if let Some(skin) = rs.fx.skins.remove(&key) {
                for m in skin.meshes.into_iter().flatten().flatten() {
                    meshes.insert(m);
                }
                for level in skin.levels {
                    meshes.extend(level);
                }
            }
        }

        for &i in &ba.videos {
            crate::bind::video::release_video_entry(eng, &mut rs, i);
        }

        for mesh in meshes {
            crate::present::geometry::forget_mesh(&mut rs, mesh);
            rs.scene.remove_mesh(mesh);
        }
        for material in render_materials {
            rs.scene.remove_material(material);
        }
        {
            let mut a = eng.assets.borrow_mut();
            for &texture in &ba.candidate_textures {
                remove_texture_entry(&mut rs, &mut a, texture);
            }
            a.texture_arrays.retain(|_, info| {
                index_of(info.array as f64).is_none_or(|i| !ba.texture_arrays.contains(&i))
            });
        }
        rs.shared.remove(&bundle);
        rs.kept_models.forget();
    }
    {
        let mut state = eng.state.borrow_mut();
        for geometry in geometries {
            state.physics_meshes.remove(&geometry);
            state.physics_baked.remove(&geometry);
            if let Some(physics) = &state.physics {
                physics.remove_mesh(geometry);
            }
        }
        for &h in &ba.instance_set_handles {
            state.physics_instances.remove(&h);
            if let Some(physics) = &state.physics {
                physics.remove_instances(h);
            }
        }
        let released_graphs = state.anim_assets.release_bundle(bundle);
        state.anim_assets.forget_makeups(&ba.makeup_handles);
        for h in &released_graphs {
            state.feel_assets.graphs.remove(h);
        }
        // The animation systems' copies go too: a record naming one (a
        // world restored to before the release) animates as with 0.
        if let Some(anim) = &state.anim {
            for &h in &ba.skeleton_handles {
                anim.remove_skeleton(h);
            }
            for &h in &ba.clip_handles {
                anim.remove_clip(h);
            }
            for &h in &released_graphs {
                anim.remove_graph(h);
            }
        }
        if let Some(feel) = &state.feel {
            for &h in &released_graphs {
                feel.flipbooks.remove_graph(h);
                feel.skeletons.remove_graph(h);
            }
            for &h in &ba.flipbooks {
                feel.flipbooks.remove_sheet(h);
            }
            for &h in &ba.rigs2d {
                feel.skeletons.remove_rig(h);
            }
        }
        for &h in &ba.flipbooks {
            state.feel_assets.sheets.remove(&h);
        }
        state
            .feel_assets
            .loaded_sheets
            .retain(|_, info| !ba.flipbooks.contains(&info.sheet));
        for &h in &ba.tilemaps {
            state.feel_assets.maps.remove(&h);
        }
        state
            .feel_assets
            .loaded_maps
            .retain(|_, info| !ba.tilemaps.contains(&info.map));
        for &h in &ba.rigs2d {
            state.feel_assets.rigs.remove(&h);
        }
        state
            .feel_assets
            .loaded_rigs
            .retain(|_, info| !ba.rigs2d.contains(&info.rig));
        if let Some(feel) = &state.feel {
            if !ba.flipbooks.is_empty() {
                let mut st = feel
                    .sheet_textures
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                for &h in &ba.flipbooks {
                    st.remove(&h);
                }
            }
            if !ba.tilemaps.is_empty() {
                let mut t = feel.tiles.lock().unwrap_or_else(|e| e.into_inner());
                for &h in &ba.tilemaps {
                    t.maps.remove(&h);
                    t.originals.remove(&h);
                }
            }
            if !ba.rigs2d.is_empty() {
                let mut rt = feel.rig_textures.lock().unwrap_or_else(|e| e.into_inner());
                for &h in &ba.rigs2d {
                    rt.remove(&h);
                }
            }
        }
    }
    {
        let mut agents = eng.modules.agents.borrow_mut();
        // The registries' entries go with their bookkeeping: an agent on a
        // released navmesh moves as with nav 0, a released behaviour runs
        // nothing; their names stay, as a freed one's do.
        for &h in &ba.nav_handles {
            crate::bind::nav::forget_nav_in(&mut agents, h);
        }
        {
            let mut behaviours = og_core::lock(&agents.behaviours);
            for &h in &ba.behaviour_handles {
                behaviours.remove(h);
            }
        }
        agents.nav_assets.retain(|_, h| !ba.nav_handles.contains(h));
        agents
            .behaviour_assets
            .retain(|_, h| !ba.behaviour_handles.contains(h));
        for &h in &ba.behaviour_handles {
            agents.behaviour_bundles.remove(&h);
        }
    }
    crate::bind::timeline::release_bundle(eng.id, bundle);
    crate::world::stream::forget_bundle(eng, bundle);
    let mut a = eng.assets.borrow_mut();
    for &i in &ba.sounds {
        if let Some(s) = a.sounds.get_mut(i) {
            s.id.clear();
            s.qoa.clear();
            s.opus.clear();
        }
        if let Some(h) = a.sound_handles.get_mut(i) {
            *h = 0;
        }
        a.sound_bundles.remove(&i);
    }
    for &i in &ba.fonts {
        if let Some(f) = a.fonts.get_mut(i) {
            f.id.clear();
            f.bundle = None;
            f.bytes = None;
            f.icons.clear();
            f.face = None;
        }
    }
    for &h in &ba.flipbooks {
        a.flipbook_bundles.remove(&h);
    }
    for &h in &ba.tilemaps {
        a.tilemap_bundles.remove(&h);
    }
    for &h in &ba.rigs2d {
        a.rig2d_bundles.remove(&h);
    }
    a.required.remove(&bundle);
    if let Payload::Bundle { dir, .. } = &a.entries[bundle].payload {
        let within = format!("{dir}/");
        a.taken.borrow_mut().retain(|f, _| !f.starts_with(&within));
        a.textures_read
            .borrow_mut()
            .retain(|(b, _), _| *b != bundle);
    }
    let path = a.entries[bundle].path.clone();
    for &i in &indices {
        let e = &mut a.entries[i];
        e.status = Status::Failed(format!("{} was released (og.load.release)", e.path));
        e.payload = Payload::None;
        a.model_shadows.remove(&i);
    }
    a.by_path.retain(|key, _| {
        key != &path
            && !key.starts_with(&format!("gltf:{bundle}:"))
            && !key.starts_with(&format!("scene:{bundle}:"))
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::ASSET_LOADERS;
    use std::collections::BTreeSet;
    use std::path::Path;

    fn collect_og_load_fns(dir: &Path, out: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect_og_load_fns(&path, out);
            } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for line in text.lines() {
                    let trimmed = line.trim_start();
                    if let Some(rest) = trimmed.strip_prefix("pub fn ")
                        && rest.starts_with("og_load_")
                        && let Some(name) = rest.split('(').next()
                    {
                        out.insert(name.trim().to_string());
                    }
                }
            }
        }
    }

    #[test]
    fn asset_loaders_manifest_matches_all_og_load_fns_exactly() {
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut actual = BTreeSet::new();
        collect_og_load_fns(&src_dir, &mut actual);

        let mut manifest = BTreeSet::new();
        for &(name, policy) in ASSET_LOADERS {
            assert!(
                manifest.insert(name.to_string()),
                "duplicate entry '{name}' in ASSET_LOADERS"
            );
            assert!(
                policy == "bundle"
                    || (policy.starts_with("static:") && policy.len() > "static:".len()),
                "invalid ownership policy '{policy}' for '{name}'"
            );
        }

        let missing: Vec<_> = actual.difference(&manifest).collect();
        let extra: Vec<_> = manifest.difference(&actual).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "ASSET_LOADERS bijection mismatch: missing={missing:?}, extra={extra:?}"
        );
    }
}
