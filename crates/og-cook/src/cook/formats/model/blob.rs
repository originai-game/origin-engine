use super::*;

/// The cooked texture kind of what a glTF material's texture holds.
pub(super) fn texture_kind(k: og_render_data::gltf::TextureKind) -> u32 {
    match k {
        og_render_data::gltf::TextureKind::Color => kind::COLOR,
        og_render_data::gltf::TextureKind::Normal => kind::NORMAL,
        og_render_data::gltf::TextureKind::Linear => kind::LINEAR,
    }
}

/// A material row with a leaf's season, everything else its default.
fn season_row(s: og_render_data::foliage::LeafSeason) -> MaterialRow {
    let [autumn_r, autumn_g, autumn_b] = s.autumn_color;
    let [autumn2_r, autumn2_g, autumn2_b] = s.autumn_color2;
    MaterialRow {
        season: s.season,
        autumn_r,
        autumn_g,
        autumn_b,
        autumn2_r,
        autumn2_g,
        autumn2_b,
        season_shift: s.shift,
        bloom: s.bloom,
        after_flowers: s.after_flowers.into(),
        litter: s.litter.amount,
        litter_length: s.litter.size[0],
        litter_width: s.litter.size[1],
        litter_lobes: s.litter.outline[0],
        litter_lobe_depth: s.litter.outline[1],
        litter_lobe_round: s.litter.outline[2],
        litter_vein_angle: s.litter.outline[3],
        litter_teeth: s.litter.outline[4],
        litter_tooth_depth: s.litter.outline[5],
        litter_widest: s.litter.outline[6],
        litter_tip: s.litter.outline[7],
        litter_stem: s.litter.outline[8],
        litter_r: s.litter.color[0],
        litter_g: s.litter.color[1],
        litter_b: s.litter.color[2],
        ..Default::default()
    }
}

/// A material row's `KHR_texture_transform` fields, per og-render slot.
fn set_uv(row: &mut MaterialRow, t: &[og_render_data::UvTransform; 5]) {
    let f = |t: &og_render_data::UvTransform| {
        (t.offset.x, t.offset.y, t.scale.x, t.scale.y, t.rotation)
    };
    (
        row.map_offset_x,
        row.map_offset_y,
        row.map_scale_x,
        row.map_scale_y,
        row.map_rotation,
    ) = f(&t[0]);
    (
        row.mr_offset_x,
        row.mr_offset_y,
        row.mr_scale_x,
        row.mr_scale_y,
        row.mr_rotation,
    ) = f(&t[1]);
    (
        row.normal_offset_x,
        row.normal_offset_y,
        row.normal_scale_x,
        row.normal_scale_y,
        row.normal_rotation,
    ) = f(&t[2]);
    (
        row.emissive_offset_x,
        row.emissive_offset_y,
        row.emissive_scale_x,
        row.emissive_scale_y,
        row.emissive_rotation,
    ) = f(&t[3]);
    (
        row.occlusion_offset_x,
        row.occlusion_offset_y,
        row.occlusion_scale_x,
        row.occlusion_scale_y,
        row.occlusion_rotation,
    ) = f(&t[4]);
}

/// Per material, whether a primitive that draws with it is an open surface
/// (`og_bundle`'s `open_surface`): where its `doubleSided` shows a back. A
/// primitive that is no triangle list counts as open.
fn open_materials(src: &GltfSource) -> Vec<bool> {
    let mut open = vec![false; src.doc.materials().len()];
    for prim in src.doc.meshes().flat_map(|m| m.primitives()) {
        let Some(i) = prim.material().index().filter(|&i| !open[i]) else {
            continue;
        };
        if prim.mode() != gltf::mesh::Mode::Triangles {
            open[i] = true;
            continue;
        }
        let reader = prim.reader(|b| Some(&src.buffers[b.index()].0[..]));
        let Some(positions) = reader.read_positions() else {
            continue;
        };
        let positions: Vec<[f32; 3]> = positions.collect();
        let indices: Vec<u32> = match reader.read_indices() {
            Some(i) => i.into_u32().collect(),
            None => (0..positions.len() as u32).collect(),
        };
        open[i] = og_bundle::runtime::open_surface(&positions, &indices);
    }
    open
}

/// What a model cook reports besides the blob.
pub struct ModelNotes {
    pub notes: Vec<String>,
    pub(super) fallback_card: bool,
    /// LOD 0 triangles and vertices of every primitive, summed.
    pub triangles: usize,
    pub vertices: usize,
    pub sources: Vec<PrimitiveSource>,
}

pub struct PrimitiveSource {
    /// Full mesh followed by its authored levels, in cook_primitive order.
    pub meshes: Vec<usize>,
    pub primitive: usize,
    /// Each cooked vertex indexes the concatenated source levels.
    pub vertices: Vec<u32>,
}

pub struct LodTexture {
    pub id: String,
    pub kind: u32,
    pub image: texture::Image,
    pub cutout: Option<u8>,
}

/// Read the same terminal cuts from freshly cooked and cached tables.
pub(super) fn stalled_levels(
    opts: &MeshOptions,
    prims: &[PrimitiveRow],
    lods: &[LodRow],
    clusters: &[ClusterRow],
) -> Vec<String> {
    let fractions = opts.fractions();
    let mut notes = Vec::new();
    let [_, .., share] = fractions.as_slice() else {
        return notes;
    };
    for (i, p) in prims.iter().enumerate() {
        let first = p.lod_first as usize;
        let Some(rows) = lods.get(first..first + p.lod_count as usize) else {
            continue;
        };
        let (Some(full), Some(last)) = (rows.first(), rows.last()) else {
            continue;
        };
        let target = ((full.index_count / 3) as f32 * share).ceil() as u32;
        // A DAG row owns a round, not a cut. Include roots that stopped
        // in earlier rounds too.
        let left = if p.attributes & attr::CLUSTER_DAG != 0 {
            let end = last.cluster_first as usize + last.cluster_count as usize;
            let Some(cut) = clusters.get(full.cluster_first as usize..end) else {
                continue;
            };
            cut.iter()
                .filter(|r| r.parent_error == f32::MAX)
                .map(|r| r.triangle_count)
                .sum()
        } else {
            last.index_count / 3
        };
        if left >= og_render_data::lod::LEVEL_MIN_TRIANGLES as u32 && left > target {
            notes.push(format!("warning: mesh: primitive {i}: LOD reduction stopped at {left} triangles (target {target}): no further cut met the boundary and error constraints"));
        }
    }
    notes
}

/// Cooks a parsed glTF into a model blob. `texture_ids` are the asset ids
/// of [`GltfSource::textures`], in order. A `proxy` (a streaming group's
/// stand-in, `#proxy`) keeps each primitive's coarsest LOD and no textures.
/// `id` is the model's asset id: with `opts.impostor`, its impostor's
/// atlases are `<id>#impostor` and `<id>#impostor-normal` ([`impostor_ids`]).
/// `derived` receives the recharted LOD surfaces; the caller must cook
/// these images as ordinary texture assets alongside the model blob.
pub fn cook(
    src: &GltfSource,
    texture_ids: &[String],
    opts: &MeshOptions,
    stamp: u64,
    proxy: bool,
    id: &str,
    derived: &mut Vec<LodTexture>,
) -> Result<(Vec<u8>, ModelNotes), CookError> {
    let doc = &src.doc;
    let mut notes = src.warnings.clone();
    let mut strings = Strings(Vec::new());
    let plan = super::ext::uv_plan(src);
    notes.extend(plan.notes.iter().cloned());
    // A use of image `image`: its kind, cut-out and normal map spread.
    let use_of =
        |image: Option<usize>, k: u32, cutout: Option<u8>, spread: Option<NormalSpread>| {
            image
                .filter(|_| !proxy)
                .and_then(|image| {
                    src.textures.iter().position(|u| {
                        u.image == image && u.kind == k && u.cutout == cutout && u.spread == spread
                    })
                })
                .map_or(NONE, |i| i as u32)
        };
    let tex_of = |t: Option<gltf::texture::Texture>, k: u32, cutout: Option<u8>| -> u32 {
        use_of(t.map(|t| t.source().index()), k, cutout, None)
    };
    // An untextured style's colours are baked into the vertices
    // (`conform::mesh`): its materials draw white without a base texture.
    let baked = opts
        .conform
        .as_ref()
        .is_some_and(|c| c.bakes() && c.applies(src));
    let open = open_materials(src);
    let mut materials = Vec::new();
    let mut unlit = 0;
    for m in doc.materials() {
        let pbr = m.pbr_metallic_roughness();
        let e = m.emissive_factor();
        let strength = m.emissive_strength().unwrap_or(1.0);
        let (name_offset, name_len) = strings.add(m.name().unwrap_or(""));
        let mut b = pbr.base_color_factor();
        if baked {
            b = [1.0, 1.0, 1.0, b[3]];
        }
        let mut p = og_render_data::gltf::physical_extensions(doc, &m, |t, k| {
            tex_of(Some(t), texture_kind(k), None)
        });
        let surface = og_bundle::runtime::SurfaceExtras::read(
            &src.json["materials"][m.index().unwrap_or(0)]["extras"]["ogMaterial"],
        );
        surface.fold_thickness(&mut p);
        let detail = og_bundle::runtime::DetailNormal::read(
            &src.json["materials"][m.index().unwrap_or(0)]["extras"]["ogMaterial"],
        );
        let t = |x: Option<u32>| x.unwrap_or(NONE);
        let variation = &src.json["materials"][m.index().unwrap_or(0)]["extras"]["ogVariation"];
        let number = |k: &str| variation[k].as_f64().unwrap_or(0.0) as f32;
        let colour = |i: usize| variation["grimeColor"][i].as_f64().unwrap_or(0.0) as f32;
        let at = |v: &[Option<usize>]| m.index().and_then(|i| v.get(i).copied().flatten());
        // Its roughness map folds its normal map's spread in, and carries
        // its roughness factor ([`NormalSpread`]).
        let spread = m
            .index()
            .and_then(|i| src.spreads.get(i).copied().flatten());
        let orm_tex = at(&src.orm_overrides)
            .map(|img| use_of(Some(img), kind::LINEAR, None, spread))
            .filter(|&t| t != NONE);
        let mr_tex = orm_tex.unwrap_or_else(|| {
            let image = pbr
                .metallic_roughness_texture()
                .map(|t| t.texture().source().index())
                .or(at(&src.flat_roughness));
            use_of(image, kind::LINEAR, None, spread)
        });
        let occ_tex = orm_tex.unwrap_or_else(|| {
            let occ = m.occlusion_texture().map(|t| t.texture());
            let single = tex_of(occ.clone(), kind::SINGLE, None);
            let image = occ.as_ref().map(|t| t.source().index());
            // The roughness map's own image: its use.
            let shared = use_of(image, kind::LINEAR, None, spread);
            if single != NONE {
                single
            } else if shared != NONE {
                shared
            } else {
                tex_of(occ, kind::LINEAR, None)
            }
        });
        let roughness = if spread.is_some() && mr_tex != NONE {
            1.0
        } else {
            pbr.roughness_factor()
        };
        materials.push(MaterialRow {
            snow: number("snow").clamp(0.0, 1.0),
            grime: number("grime").clamp(0.0, 1.0),
            grime_r: colour(0),
            grime_g: colour(1),
            grime_b: colour(2),
            grime_height: number("grimeHeight").max(0.0),
            stains: number("stains").clamp(0.0, 1.0),
            scuffs: number("scuffs").clamp(0.0, 1.0),
            stochastic: number("stochastic").clamp(0.0, 1.0),
            subsurface: surface.subsurface,
            subsurface_r: surface.subsurface_radius[0],
            subsurface_g: surface.subsurface_radius[1],
            subsurface_b: surface.subsurface_radius[2],
            hair: surface.hair,
            iris_radius: surface.iris_radius,
            iris_depth: surface.iris_depth,
            min_width: surface.min_width,
            paint_detail: surface.paint_detail,
            car_paint: surface.car_paint,
            leaf_depth: surface.leaf_depth.into(),
            window_rooms: surface.window_rooms,
            detail_normal_texture: detail.map_or(NONE, |d| {
                tex_of(doc.textures().nth(d.texture), kind::NORMAL, None)
            }),
            detail_normal_scale: detail.map_or(1.0, |d| d.scale),
            detail_repeat: detail.map_or(8.0, |d| d.repeat),
            physical: p.present,
            clearcoat: p.clearcoat,
            clearcoat_roughness: p.clearcoat_roughness,
            clearcoat_normal_scale: p.clearcoat_normal_scale,
            sheen_r: p.sheen_color[0],
            sheen_g: p.sheen_color[1],
            sheen_b: p.sheen_color[2],
            sheen_roughness: p.sheen_roughness,
            transmission: p.transmission,
            thickness: p.thickness,
            attenuation_distance: p.attenuation_distance,
            attenuation_r: p.attenuation_color[0],
            attenuation_g: p.attenuation_color[1],
            attenuation_b: p.attenuation_color[2],
            ior: p.ior,
            specular: p.specular,
            specular_r: p.specular_color[0],
            specular_g: p.specular_color[1],
            specular_b: p.specular_color[2],
            iridescence: p.iridescence,
            iridescence_ior: p.iridescence_ior,
            iridescence_min: p.iridescence_thickness[0],
            iridescence_max: p.iridescence_thickness[1],
            anisotropy: p.anisotropy,
            anisotropy_rotation: p.anisotropy_rotation,
            clearcoat_texture: t(p.clearcoat_texture),
            clearcoat_roughness_texture: t(p.clearcoat_roughness_texture),
            clearcoat_normal_texture: t(p.clearcoat_normal_texture),
            sheen_color_texture: t(p.sheen_color_texture),
            sheen_roughness_texture: t(p.sheen_roughness_texture),
            transmission_texture: t(p.transmission_texture),
            thickness_texture: t(p.thickness_texture),
            iridescence_texture: t(p.iridescence_texture),
            iridescence_thickness_texture: t(p.iridescence_thickness_texture),
            anisotropy_texture: t(p.anisotropy_texture),
            base_r: b[0],
            base_g: b[1],
            base_b: b[2],
            base_a: b[3],
            emissive_r: e[0] * strength,
            emissive_g: e[1] * strength,
            emissive_b: e[2] * strength,
            metallic: pbr.metallic_factor(),
            roughness,
            normal_scale: m.normal_texture().map_or(1.0, |t| t.scale()),
            occlusion_strength: m.occlusion_texture().map_or(1.0, |t| t.strength()),
            alpha_mode: match m.alpha_mode() {
                gltf::material::AlphaMode::Opaque => alpha::OPAQUE,
                gltf::material::AlphaMode::Mask => alpha::MASK,
                gltf::material::AlphaMode::Blend => alpha::BLEND,
            },
            alpha_cutoff: m.alpha_cutoff().unwrap_or(0.5),
            double_sided: og_bundle::runtime::both_faces(
                m.double_sided(),
                m.alpha_mode() == gltf::material::AlphaMode::Opaque,
                m.index().is_some_and(|i| open[i]),
            ) as u32,
            base_color_texture: tex_of(
                pbr.base_color_texture()
                    .map(|t| t.texture())
                    .filter(|_| !baked),
                kind::COLOR,
                m.index()
                    .and_then(|i| src.cutouts.get(i).copied().flatten()),
            ),
            metallic_roughness_texture: mr_tex,
            normal_texture: tex_of(m.normal_texture().map(|t| t.texture()), kind::NORMAL, None),
            emissive_texture: tex_of(m.emissive_texture().map(|t| t.texture()), kind::COLOR, None),
            occlusion_texture: occ_tex,
            name_offset,
            name_len,
            unlit: super::ext::unlit(&src.json, m.index().unwrap_or(usize::MAX)) as u32,
            translucency: super::impostor::diffuse_transmission(&m).unwrap_or(0.0),
            ..season_row(super::ext::leaf_season(&m))
        });
        let row = materials.last_mut().expect("pushed");
        unlit += row.unlit as usize;
        set_uv(row, &plan.materials[m.index().unwrap_or(0)]);
    }
    if unlit > 0 {
        notes.push(format!("KHR_materials_unlit: {unlit} unlit material(s)"));
    }
    // The default material (glTF's, matching og-render's gltf bridge).
    let default_material = materials.len() as u32;
    let (name_offset, name_len) = strings.add("default");
    let grey = if baked { 1.0 } else { 0.8 };
    materials.push(MaterialRow {
        base_r: grey,
        base_g: grey,
        base_b: grey,
        base_a: 1.0,
        roughness: 0.6,
        normal_scale: 1.0,
        occlusion_strength: 1.0,
        alpha_cutoff: 0.5,
        base_color_texture: NONE,
        metallic_roughness_texture: NONE,
        normal_texture: NONE,
        detail_normal_texture: NONE,
        emissive_texture: NONE,
        occlusion_texture: NONE,
        clearcoat_texture: NONE,
        clearcoat_roughness_texture: NONE,
        clearcoat_normal_texture: NONE,
        sheen_color_texture: NONE,
        sheen_roughness_texture: NONE,
        transmission_texture: NONE,
        thickness_texture: NONE,
        iridescence_texture: NONE,
        iridescence_thickness_texture: NONE,
        anisotropy_texture: NONE,
        name_offset,
        name_len,
        ..season_row(og_render_data::foliage::LeafSeason::EVERGREEN)
    });
    set_uv(
        materials.last_mut().expect("pushed"),
        &[og_render_data::UvTransform::IDENTITY; 5],
    );

    let mut prims: Vec<PrimitiveRow> = Vec::new();
    let mut collider_meshes: Vec<Option<og_physics_data::MeshDesc>> = Vec::new();
    let mut capsules = std::collections::BTreeMap::new();
    let mut mappings: Vec<VariantMappingRow> = Vec::new();
    let mut lods: Vec<LodRow> = Vec::new();
    let mut clusters: Vec<ClusterRow> = Vec::new();
    let mut meshes: Vec<MeshRow> = Vec::new();
    let mut vertices: Vec<u8> = Vec::new();
    let mut indices: Vec<u8> = Vec::new();
    let mut cluster_indices: Vec<u8> = Vec::new();
    let mut foliage_rows: Vec<FoliageRow> = Vec::new();
    let mut foliage: Vec<u8> = Vec::new();
    let mut bvh_nodes: Vec<BvhNodeRow> = Vec::new();
    let mut bvh_tris: Vec<u32> = Vec::new();
    let lod_meshes = msft_lod(doc, &mut notes);
    // The nodes MSFT_lod names are levels, not nodes of the model.
    let level_nodes = lod_nodes(doc);
    // The meshes only MSFT_lod names: cooked as their full mesh's levels,
    // so none of them a mesh of its own as well (no node draws one).
    let level_only: std::collections::BTreeSet<usize> = {
        let levels: std::collections::BTreeSet<usize> =
            lod_meshes.values().flatten().copied().collect();
        let drawn: std::collections::BTreeSet<usize> = doc
            .nodes()
            .filter(|n| !level_nodes.contains(&n.index()))
            .filter_map(|n| n.mesh().map(|m| m.index()))
            .collect();
        levels.difference(&drawn).copied().collect()
    };
    let mut changes = Vec::new();
    let mut hulls: Vec<u8> = Vec::new();
    // Triangle primitives that cooked to no geometry (every triangle
    // degenerate, or none left by the art contract).
    let mut emptied: Vec<String> = Vec::new();
    let mut sources = Vec::new();
    let mut source_triangles = 0;
    // Each glTF mesh's cooked index (NONE for a level-only one).
    let mut mesh_index = vec![NONE; doc.meshes().count()];
    for mesh in doc.meshes() {
        if level_only.contains(&mesh.index()) {
            continue;
        }
        mesh_index[mesh.index()] = meshes.len() as u32;
        let first = prims.len() as u32;
        for (pi, prim) in mesh.primitives().enumerate() {
            let what = format!("mesh '{}' primitive {pi}", mesh.name().unwrap_or(""));
            if prim.mode() != gltf::mesh::Mode::Triangles {
                notes.push(format!(
                    "{what}: mode {:?} is not cooked (triangles only)",
                    prim.mode()
                ));
                continue;
            }
            source_triangles += prim
                .indices()
                .or_else(|| prim.get(&gltf::Semantic::Positions))
                .map_or(0, |a| a.count() / 3);
            let material = prim
                .material()
                .index()
                .map_or(default_material, |i| i as u32);
            let normal_mapped = !proxy && prim.material().normal_texture().is_some();
            // MSFT_lod: the same primitive of each coarser mesh is a level.
            let mut levels = vec![prim.clone()];
            let mut level_meshes = vec![mesh.index()];
            for &m in lod_meshes.get(&mesh.index()).into_iter().flatten() {
                match doc.meshes().nth(m).and_then(|lm| lm.primitives().nth(pi)) {
                    Some(lp) if lp.mode() == gltf::mesh::Mode::Triangles => {
                        levels.push(lp);
                        level_meshes.push(m);
                    }
                    _ => {
                        notes.push(format!(
                            "{what}: MSFT_lod mesh {m} has no triangle primitive {pi}; its levels stop there"
                        ));
                        break;
                    }
                }
            }
            let bake = plan.bake.get(&(mesh.index(), pi)).copied();
            let json_prim = &src.json["meshes"][mesh.index()]["primitives"][pi];
            // A large cutout aggregate is a primitive per block
            // (`pieces::blocks`), each with the source primitive's material,
            // variants and name; one with capsules of its own stays whole.
            let blocks = json_prim["extras"]
                .get("ogCapsules")
                .is_none()
                .then(|| super::primitive::blocks(src, &levels, opts))
                .flatten();
            let blocks: Vec<Option<&[u32]>> = match &blocks {
                Some(b) => b.iter().map(|b| Some(&b[..])).collect(),
                None => vec![None],
            };
            if blocks.len() > 1 {
                notes.push(format!("{what}: cooked in {} blocks", blocks.len()));
            }
            for (bi, block) in blocks.into_iter().enumerate() {
                match cook_primitive(
                    src,
                    &levels,
                    material,
                    normal_mapped,
                    opts,
                    proxy,
                    bake,
                    block,
                )
                .map_err(|e| CookError(format!("{what}: {e}")))?
                {
                    Some(mut c) => {
                        // An authored level drawn with a material of its own (a
                        // grown plant's leaf-cluster cards read their atlas):
                        // its row names it; a streaming proxy keeps the coarsest
                        // level alone, with that level's.
                        let own: Vec<u32> = levels
                            .iter()
                            .map(|l| l.material().index().map_or(default_material, |i| i as u32))
                            .collect();
                        let given: Vec<(usize, u32)> = if proxy {
                            own.last().map(|&m| (0, m)).into_iter().collect()
                        } else {
                            own.iter().copied().enumerate().skip(1).collect()
                        };
                        for (k, m) in given {
                            if m != material
                                && let Some(row) = c.lods.get_mut(k)
                                && row.material == NONE
                            {
                                row.material = m;
                            }
                        }
                        for (level, pages) in c.baked_levels.drain(..) {
                            let first_texture = src.textures.len() as u32 + derived.len() as u32;
                            let mut row = materials[material as usize];
                            row.base_r = 1.0;
                            row.base_g = 1.0;
                            row.base_b = 1.0;
                            row.base_a = 1.0;
                            row.metallic = 1.0;
                            row.roughness = 1.0;
                            row.normal_scale = 1.0;
                            row.occlusion_strength = 1.0;
                            row.base_color_texture = first_texture;
                            row.normal_texture = first_texture + 1;
                            row.detail_normal_texture = NONE;
                            row.metallic_roughness_texture = first_texture + 2;
                            row.occlusion_texture = first_texture + 2;
                            let emission = lod_bake::emission(&pages);
                            row.emissive_r = emission;
                            row.emissive_g = emission;
                            row.emissive_b = emission;
                            row.emissive_texture = if emission > 0.0 {
                                first_texture + 3
                            } else {
                                NONE
                            };
                            set_uv(&mut row, &[og_render_data::UvTransform::IDENTITY; 5]);
                            c.lods[level].material = materials.len() as u32;
                            materials.push(row);
                            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                            for (slot, kind) in
                                [kind::COLOR, kind::NORMAL, kind::LINEAR, kind::COLOR]
                                    .into_iter()
                                    .enumerate()
                                    .take(if emission > 0.0 { 4 } else { 3 })
                            {
                                let rgba = lod_bake::rgba(&pages, slot, emission);
                                derived.push(LodTexture {
                                    id: match block {
                                        Some(_) => {
                                            format!(
                                                "{id}#lod{}-{pi}.{bi}-{level}-{slot}",
                                                mesh.index()
                                            )
                                        }
                                        None => {
                                            format!("{id}#lod{}-{pi}-{level}-{slot}", mesh.index())
                                        }
                                    },
                                    kind,
                                    image: texture::Image {
                                        width: pages.width,
                                        height: pages.height,
                                        rgba,
                                    },
                                    cutout: (slot == 0 && row.alpha_mode == alpha::MASK)
                                        .then(|| byte(row.alpha_cutoff).max(1)),
                                });
                            }
                            notes.push(format!("{what}: LOD {level} recharted and transferred from LOD 0: {}x{}, {} covered texels", pages.width, pages.height, pages.covered));
                        }
                        while !vertices.len().is_multiple_of(4) {
                            vertices.push(0);
                        }
                        while !indices.len().is_multiple_of(4) {
                            indices.push(0);
                        }
                        c.row.vertex_offset = vertices.len() as u32;
                        c.row.vertex_size = c.vertices.len() as u32;
                        c.row.index_offset = indices.len() as u32;
                        c.row.index_size = c.indices.len() as u32;
                        c.row.cluster_index_offset = cluster_indices.len() as u32;
                        c.row.cluster_index_size = c.cluster_indices.len() as u32;
                        c.row.lod_first = lods.len() as u32;
                        c.row.bvh_node_first = bvh_nodes.len() as u32;
                        c.row.bvh_node_count = c.bvh_nodes.len() as u32;
                        c.row.bvh_tri_first = bvh_tris.len() as u32;
                        c.row.bvh_tri_count = c.bvh_tris.len() as u32;
                        bvh_nodes.extend_from_slice(&c.bvh_nodes);
                        bvh_tris.extend_from_slice(&c.bvh_tris);
                        vertices.extend_from_slice(&c.vertices);
                        indices.extend_from_slice(&c.indices);
                        cluster_indices.extend_from_slice(&c.cluster_indices);
                        let cluster_base = clusters.len() as u32;
                        lods.extend(c.lods.iter().map(|l| LodRow {
                            cluster_first: l.cluster_first + cluster_base,
                            ..*l
                        }));
                        clusters.extend_from_slice(&c.clusters);
                        if let Some((f, leaves)) = c.foliage.take() {
                            let stream = super::primitive::encode_vertices(
                                bytemuck::cast_slice(&f),
                                f.len(),
                                32,
                            )
                            .map_err(|e| CookError(format!("{what}: foliage: {e}")))?;
                            while !foliage.len().is_multiple_of(4) {
                                foliage.push(0);
                            }
                            let (coverage, [albedo_r, albedo_g, albedo_b]) = if leaves {
                                super::leaf_surface::leaf_surface(src, &prim)
                            } else {
                                (1.0, [0.0; 3])
                            };
                            let [moss_r, moss_g, moss_b] = super::primitive::wood_moss(&prim);
                            foliage_rows.push(FoliageRow {
                                primitive: prims.len() as u32,
                                stream_offset: foliage.len() as u32,
                                stream_size: stream.len() as u32,
                                flags: leaves as u32,
                                coverage,
                                albedo_r,
                                albedo_g,
                                albedo_b,
                                moss_r,
                                moss_g,
                                moss_b,
                            });
                            foliage.extend_from_slice(&stream);
                        }
                        changes.extend(c.conformed.take());
                        hulls.extend((c.hull.len() as u32).to_le_bytes());
                        hulls.extend(c.hull.iter().flatten().flat_map(|x| x.to_le_bytes()));
                        if let Some(rows) = json_prim["extras"].get("ogCapsules") {
                            let rows: Vec<[f32; 7]> = serde_json::from_value(rows.clone())
                                .map_err(|e| CookError(format!("{what}: ogCapsules: {e}")))?;
                            let bytes = og_physics_data::trimesh::bake_capsules(&rows)
                                .map_err(|e| CookError(format!("{what}: {}", e.reason())))?;
                            capsules.insert(prims.len(), bytes);
                        }
                        for (material, variant) in super::ext::mappings(json_prim) {
                            mappings.push(VariantMappingRow {
                                primitive: prims.len() as u32,
                                variant: variant as u32,
                                material: material as u32,
                            });
                        }
                        notes.extend(
                            c.face_notes.into_iter().map(|note| {
                                format!("mesh {} primitive {pi}: {note}", mesh.index())
                            }),
                        );
                        sources.push(PrimitiveSource {
                            meshes: level_meshes.clone(),
                            primitive: pi,
                            vertices: std::mem::take(&mut c.sources),
                        });
                        collider_meshes.push(c.collider_mesh.take());
                        prims.push(c.row);
                    }
                    None => {
                        notes.push(format!("{what}: no geometry"));
                        emptied.push(what.clone());
                    }
                }
            }
        }
        let (name_offset, name_len) = strings.add(mesh.name().unwrap_or(""));
        meshes.push(MeshRow {
            primitive_first: first,
            primitive_count: prims.len() as u32 - first,
            name_offset,
            name_len,
        });
    }

    let NodeOrder { new_index, rows } = node_order(doc, &mut |s| strings.add(s))?;
    // A level's node draws nothing of its own; the others' meshes by
    // their cooked index.
    let mut nodes = rows;
    for (old, &new) in new_index.iter().enumerate() {
        if new == NONE {
            continue;
        }
        let row = &mut nodes[new as usize];
        if level_nodes.contains(&old) || row.mesh == NONE {
            row.mesh = NONE;
        } else {
            row.mesh = mesh_index[row.mesh as usize];
        }
    }
    // Skinned mesh nodes' bind poses, by cooked node (format's NodeBindRow).
    let skin_binds: Vec<NodeBindRow> = super::skin_binds(src)
        .into_iter()
        .filter(|&(n, _)| new_index[n] != NONE)
        .map(|(n, m)| {
            let (s, r, t) = m.to_scale_rotation_translation();
            NodeBindRow {
                node: new_index[n],
                tx: t.x,
                ty: t.y,
                tz: t.z,
                rx: r.x,
                ry: r.y,
                rz: r.z,
                rw: r.w,
                sx: s.x,
                sy: s.y,
                sz: s.z,
            }
        })
        .collect();
    // EXT_mesh_gpu_instancing: each instanced node's instances, in cooked node order.
    let instanced = super::ext::instances(src).map_err(CookError)?;
    let mut instances: Vec<InstanceRow> = Vec::new();
    let mut by_new: Vec<(u32, &Vec<Mat4>)> = instanced
        .iter()
        .map(|(&n, m)| (new_index[n], m))
        .filter(|&(n, _)| n != NONE)
        .collect();
    by_new.sort_by_key(|(n, _)| *n);
    for (node, mats) in by_new {
        for m in mats {
            let (s, r, t) = m.to_scale_rotation_translation();
            instances.push(InstanceRow {
                node,
                tx: t.x,
                ty: t.y,
                tz: t.z,
                rx: r.x,
                ry: r.y,
                rz: r.z,
                rw: r.w,
                sx: s.x,
                sy: s.y,
                sz: s.z,
            });
        }
    }
    if !instances.is_empty() {
        notes.push(format!(
            "EXT_mesh_gpu_instancing: {} instance(s) of {} node(s), drawn as instances of one mesh",
            instances.len(),
            instanced.len()
        ));
    }
    // KHR_lights_punctual.
    let lights: Vec<LightRow> = super::ext::lights(&src.json, &mut notes)
        .into_iter()
        .filter(|l| new_index[l.node] != NONE)
        .map(|l| {
            let (name_offset, name_len) = strings.add(&l.name);
            LightRow {
                node: new_index[l.node],
                kind: l.kind,
                r: l.color[0],
                g: l.color[1],
                b: l.color[2],
                intensity: l.intensity,
                range: l.range,
                inner_cone: l.cone[0],
                outer_cone: l.cone[1],
                name_offset,
                name_len,
            }
        })
        .collect();
    if !lights.is_empty() {
        notes.push(format!(
            "KHR_lights_punctual: {} light(s), spawned with the model",
            lights.len()
        ));
    }
    let (coats, coat_data) = super::coats::read(src, &new_index)?;
    // KHR_materials_variants.
    let variants: Vec<VariantRow> = super::ext::variants(&src.json)
        .iter()
        .map(|n| {
            let (name_offset, name_len) = strings.add(n);
            VariantRow {
                name_offset,
                name_len,
            }
        })
        .collect();
    mappings.retain(|m| {
        (m.variant as usize) < variants.len() && (m.material as usize) < default_material as usize
    });
    if !variants.is_empty() {
        notes.push(format!(
            "KHR_materials_variants: {} variant(s), {} primitive mapping(s)",
            variants.len(),
            mappings.len()
        ));
    }
    let mut scenes = Vec::new();
    let mut roots: Vec<u32> = Vec::new();
    for sc in doc.scenes() {
        let first = roots.len() as u32;
        roots.extend(sc.nodes().map(|n| new_index[n.index()]));
        let (name_offset, name_len) = strings.add(sc.name().unwrap_or(""));
        scenes.push(SceneRow {
            root_first: first,
            root_count: roots.len() as u32 - first,
            name_offset,
            name_len,
        });
    }
    let default_scene = doc
        .default_scene()
        .map(|s| s.index() as u32)
        .unwrap_or(if scenes.is_empty() { NONE } else { 0 });

    let (lo, hi) = scene_bounds(src, &instanced);
    // The shape facts a game stands things on (format's ShapeRow).
    let shape = super::shape::shape(&super::shape::triangles(src, &instanced));
    let skipped_animations = doc.animations().count() as u32;
    let skipped_skins = doc.skins().count() as u32;
    if skipped_animations + skipped_skins > 0 {
        notes.push(format!(
            "{skipped_animations} animation(s) and {skipped_skins} skin(s): in the #anim blob; this blob holds the bind pose"
        ));
    }
    let mut texture_refs = Vec::new();
    // `ArtTexels.filter nearest` cooks colour textures as pixel art
    // (`conform::mesh::texture`): the loader samples them nearest.
    let nearest = opts
        .conform
        .as_ref()
        .is_some_and(|c| c.filter == super::conform::mesh::Filter::Nearest);
    for (i, u) in src.textures.iter().enumerate().filter(|_| !proxy) {
        let (id_offset, id_len) = strings.add(&texture_ids[i]);
        texture_refs.push(TextureRefRow {
            id_offset,
            id_len,
            kind: if nearest && u.kind == kind::COLOR {
                kind::PIXEL
            } else {
                u.kind
            },
        });
    }
    for output in derived.iter() {
        let (id_offset, id_len) = strings.add(&output.id);
        texture_refs.push(TextureRefRow {
            id_offset,
            id_len,
            kind: output.kind,
        });
    }
    // The impostor: its atlases' ids and the sphere they cover (the
    // bounds', as og-runtime's levels use), its error two atlas texels.
    let mut impostors = Vec::new();
    let mut impostor_materials = Vec::new();
    let mut front_depth = false;
    // Never replace a changing silhouette or a selectable material with
    // the default scene's baked appearance.
    let stalled = !proxy
        && lod_meshes.is_empty()
        && !src
            .lod_warnings
            .get_or_init(|| stalled_levels(opts, &prims, &lods, &clusters))
            .is_empty();
    let fallback_card = stalled
        && opts.fallback_card
        && foliage.is_empty()
        && doc.skins().len() == 0
        && doc.animations().len() == 0
        && mappings.is_empty()
        && doc
            .meshes()
            .flat_map(|m| m.primitives())
            .all(|p| p.morph_targets().len() == 0);
    if let Some(b) = opts
        .impostor
        .or(fallback_card.then_some(super::FAR_CARD))
        .filter(|_| !proxy)
        .map(|b| super::impostor::resolved(b, src))
    {
        let [albedo, normal, material] = impostor_ids(id);
        let (material_offset, material_len) = strings.add(&material);
        impostor_materials.push(ImpostorMaterialRow {
            material_offset,
            material_len,
        });
        let (albedo_offset, albedo_len) = strings.add(&albedo);
        let (normal_offset, normal_len) = strings.add(&normal);
        let center = (lo + hi) * 0.5;
        let radius = ((hi - lo) * 0.5).length().max(1e-3);
        // The card's outline is the bake's: what its frames cover.
        let baked = src
            .impostor(b)
            .map_err(|e| CookError(format!("impostor: {e}")))?;
        let trim = baked.trim;
        front_depth = baked.front_depth;
        impostors.push(ImpostorRow {
            albedo_offset,
            albedo_len,
            normal_offset,
            normal_len,
            grid: b.grid,
            frame: b.frame,
            center_x: center.x,
            center_y: center.y,
            center_z: center.z,
            radius,
            error: 4.0 * radius / b.frame as f32,
            below: u32::from(b.below),
            trim_w0: trim.widths[0],
            trim_w1: trim.widths[1],
            trim_w2: trim.widths[2],
            trim_w3: trim.widths[3],
            trim_w4: trim.widths[4],
            trim_y0: trim.y[0],
            trim_y1: trim.y[1],
        });
        notes.push(format!(
            "impostor: {c}×{g} frames of {f} px ({w}×{s} atlas{below}), one texel {e:.3} units, its card {card:.0}% of the square",
            c = b.columns(),
            g = b.grid,
            f = b.frame,
            w = b.columns() * b.frame,
            s = b.grid * b.frame,
            below = if b.below {
                ", the right half from below"
            } else {
                ""
            },
            e = 2.0 * radius / b.frame as f32,
            card = 100.0 * trim.area() / 4.0,
        ));
    }
    let meta = ModelMeta {
        primitive_count: prims.len() as u32,
        mesh_count: meshes.len() as u32,
        material_count: materials.len() as u32,
        texture_count: texture_refs.len() as u32,
        node_count: nodes.len() as u32,
        scene_count: scenes.len() as u32,
        default_scene,
        skipped_animations,
        skipped_skins,
        min_x: lo.x,
        min_y: lo.y,
        min_z: lo.z,
        max_x: hi.x,
        max_y: hi.y,
        max_z: hi.z,
    };
    let mut w = BlobWriter::new(format::Model::type_hash(), stamp);
    w.table("meta", &[meta], row_hash::<ModelMeta>())
        .table("primitives", &prims, row_hash::<PrimitiveRow>())
        .table("lods", &lods, row_hash::<LodRow>())
        .table("clusters", &clusters, row_hash::<ClusterRow>())
        .table("meshes", &meshes, row_hash::<MeshRow>())
        .table("materials", &materials, row_hash::<MaterialRow>())
        .table("textures", &texture_refs, row_hash::<TextureRefRow>())
        .table("nodes", &nodes, row_hash::<NodeRow>())
        .table("scenes", &scenes, row_hash::<SceneRow>())
        .table("roots", &roots, 0)
        .raw("strings", strings.0, 1)
        .raw("vertices", vertices, 16)
        .raw("indices", indices, 16)
        .raw("cluster_indices", cluster_indices, 16)
        .raw(
            "bvh_nodes",
            compress_bvh(bytemuck::cast_slice(&bvh_nodes)),
            4,
        )
        .raw("bvh_tris", compress_bvh(bytemuck::cast_slice(&bvh_tris)), 4)
        .table("lights", &lights, row_hash::<LightRow>())
        .table("instances", &instances, row_hash::<InstanceRow>())
        .table("variants", &variants, row_hash::<VariantRow>())
        .table(
            "variant_mappings",
            &mappings,
            row_hash::<VariantMappingRow>(),
        )
        .table("impostors", &impostors, row_hash::<ImpostorRow>());
    // Only a model baked with the material atlas (G5) has the table.
    if !impostor_materials.is_empty() {
        w.table(
            "impostor_materials",
            &impostor_materials,
            row_hash::<ImpostorMaterialRow>(),
        );
    }
    if front_depth {
        w.raw("impostor_front", vec![1], 1);
    }
    if !skin_binds.is_empty() {
        w.table("skin_binds", &skin_binds, row_hash::<NodeBindRow>());
    }
    if let Some(shape) = &shape {
        w.table("shape", std::slice::from_ref(shape), row_hash::<ShapeRow>());
    }
    if !coats.is_empty() {
        w.table("coats", &coats, row_hash::<CoatRow>())
            .table("coat_data", &coat_data, 0);
    }
    if !foliage_rows.is_empty() {
        w.table("foliage_rows", &foliage_rows, row_hash::<FoliageRow>())
            .raw("foliage", foliage, 16);
    }
    // The art contract's outline hull (`conform::mesh` gives the layout).
    if let Some(c) = &opts.conform
        && let Some(l) = &c.line
        && !changes.is_empty()
    {
        let mut section = super::conform::mesh::hull_header(l, prims.len());
        section.extend(hulls);
        w.raw("outline", section, 4);
    }
    // A model whose triangles all cooked away would load as one with no
    // mesh: refused here, where its cause is known, not at load.
    if prims.is_empty() && !emptied.is_empty() {
        return Err(CookError(format!(
            "nothing left to draw: {} cooked to no triangles (every triangle has no area{})",
            emptied.join(", "),
            if opts.conform.is_some() {
                ", or none is left by the art contract"
            } else {
                ""
            }
        )));
    }
    if let Some(c) = &opts.conform {
        notes.extend(super::conform::mesh::notes(c, src, &changes));
    }
    let bvh_bytes = w_len_of_bvh(&bvh_nodes, &bvh_tris);
    let tris: usize = prims
        .iter()
        .map(|p| lods[p.lod_first as usize].index_count as usize / 3)
        .sum();
    let tris_lod: Vec<usize> = (0..prims.iter().map(|p| p.lod_count).max().unwrap_or(1) as usize)
        .map(|l| {
            prims
                .iter()
                .map(|p| {
                    let k = (l as u32).min(p.lod_count - 1);
                    lods[(p.lod_first + k) as usize].index_count as usize / 3
                })
                .sum()
        })
        .collect();
    notes.push(format!(
        "{} primitives, {tris} triangles; {source_triangles} source triangles; LOD triangles {:?}; {} materials, {} textures, {} nodes",
        prims.len(),
        tris_lod,
        materials.len(),
        texture_refs.len(),
        nodes.len()
    ));
    notes.push(if opts.raycast {
        format!(
            "raycast BVH: {} nodes, {bvh_bytes} bytes (`model {{ raycast false }}` leaves it out)",
            bvh_nodes.len()
        )
    } else {
        "raycast false: no BVH cooked; the first og.render.raycast that reaches it builds one"
            .into()
    });
    let bytes = if opts.collider || !capsules.is_empty() {
        let (section, baked) =
            colliders_from_memory(&collider_meshes, opts.collider_kind, capsules)?;
        notes.push(format!(
            "collider: {baked} shapes baked in memory (0 blob round-trips), {} bytes",
            section.len()
        ));
        w.raw("colliders", section, 4);
        w.finish()
    } else {
        w.finish()
    };
    let vertices = prims.iter().map(|p| p.vertex_count as usize).sum();
    Ok((
        bytes,
        ModelNotes {
            notes,
            fallback_card,
            triangles: tris,
            vertices,
            sources,
        },
    ))
}

/// Bakes every primitive's triangle-mesh collider directly in memory from the
/// quantized LOD 0 [`og_physics_data::MeshDesc`] collected during primitive cook,
/// eliminating the intermediate `.ogb` serialize + `Bundle::decode_model` round-trip.
pub(crate) fn colliders_from_memory(
    meshes: &[Option<og_physics_data::MeshDesc>],
    kind: og_physics_data::trimesh::BakeKind,
    mut capsules: std::collections::BTreeMap<usize, Vec<u8>>,
) -> Result<(Vec<u8>, usize), CookError> {
    let mut baked: Vec<Vec<u8>> = Vec::with_capacity(meshes.len());
    for (i, mesh_opt) in meshes.iter().enumerate() {
        if let Some(bytes) = capsules.remove(&i) {
            baked.push(bytes);
            continue;
        }
        match mesh_opt {
            Some(mesh) if !mesh.indices.is_empty() => {
                let bytes = if kind == og_physics_data::trimesh::BakeKind::Coacd {
                    let mut solid = og_shape::mesh::Solid::default();
                    let mut lo = og_shape::math::DVec3::splat(f64::INFINITY);
                    let mut hi = og_shape::math::DVec3::splat(f64::NEG_INFINITY);
                    solid.positions.reserve(mesh.positions.len());
                    for p in &mesh.positions {
                        let v = og_shape::math::DVec3::new(
                            f64::from(p.x),
                            f64::from(p.y),
                            f64::from(p.z),
                        );
                        lo = lo.min(v);
                        hi = hi.max(v);
                        solid.positions.push(v);
                    }
                    solid.triangles = mesh.indices.clone();
                    solid.surfaces = vec![0; solid.triangles.len()];
                    solid.face_tags = vec![Default::default(); solid.triangles.len()];
                    let diag = (hi - lo).length().max(1e-4);
                    match og_shape_tools::colliders(
                        &solid,
                        &og_shape_tools::Collide {
                            max_hulls: 16,
                            concavity: diag * 0.02,
                            max_vertices: 64,
                            no_merge: false,
                            lookahead: 0,
                        },
                    ) {
                        Ok((hulls, _)) => {
                            let hull_pts: Vec<Vec<[f32; 3]>> = hulls
                                .into_iter()
                                .map(|h| {
                                    h.positions
                                        .into_iter()
                                        .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                                        .collect()
                                })
                                .collect();
                            og_physics_data::trimesh::bake_compound_hulls(mesh, &hull_pts).map_err(
                                |e| CookError(format!("primitive {i}: collider: {}", e.reason())),
                            )?
                        }
                        Err(_) => og_physics_data::trimesh::bake_collider(
                            mesh,
                            og_physics_data::trimesh::BakeKind::Vhacd,
                        )
                        .map_err(|e| {
                            CookError(format!("primitive {i}: collider: {}", e.reason()))
                        })?,
                    }
                } else {
                    og_physics_data::trimesh::bake_collider(mesh, kind).map_err(|e| {
                        CookError(format!("primitive {i}: collider: {}", e.reason()))
                    })?
                };
                baked.push(bytes);
            }
            _ => baked.push(Vec::new()),
        }
    }
    let mut section = (baked.len() as u32).to_le_bytes().to_vec();
    let mut at = 0u32;
    let mut count = 0usize;
    for c in &baked {
        section.extend(at.to_le_bytes());
        section.extend((c.len() as u32).to_le_bytes());
        at += c.len() as u32;
        if !c.is_empty() {
            count += 1;
        }
    }
    for c in &baked {
        section.extend_from_slice(c);
    }
    Ok((section, count))
}

/// Bounds of the default scene's vertices with node transforms, from the
/// source positions: what og-render's glTF bridge computes, less the
/// nodes hidden at rest (`KHR_node_visibility` `visible: false`) and
/// what is under them, which the rest pose does not draw (an animated
/// `.vox`'s frames after 0). Zero for a scene with no vertices.
pub(super) fn scene_bounds(
    src: &GltfSource,
    instanced: &std::collections::BTreeMap<usize, Vec<Mat4>>,
) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    visit_scene(src, instanced, |prim, at, _node| {
        let reader = prim.reader(|b| Some(&src.buffers[b.index()].0[..]));
        if let Some(ps) = reader.read_positions() {
            for p in ps {
                for m in at {
                    let w = m.transform_point3(Vec3::from(p));
                    lo = lo.min(w);
                    hi = hi.max(w);
                }
            }
        }
    });
    if lo.x > hi.x {
        (lo, hi) = (Vec3::ZERO, Vec3::ZERO);
    }
    (lo, hi)
}

/// Every triangle primitive the default scene draws at rest, with the
/// placements it is drawn at in model space (a skinned mesh at its bind
/// pose, an instanced node at each instance), skipping the nodes hidden
/// at rest and what is under them.
pub(super) fn visit_scene(
    src: &GltfSource,
    instanced: &std::collections::BTreeMap<usize, Vec<Mat4>>,
    mut f: impl FnMut(&gltf::Primitive, &[Mat4], &gltf::Node),
) {
    let doc = &src.doc;
    // A skinned mesh's vertices are placed by its bind pose, not its node.
    let binds = super::skin_binds(src);
    let Some(scene) = doc.default_scene().or_else(|| doc.scenes().next()) else {
        return;
    };
    let mut stack: Vec<(gltf::Node, Mat4)> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        if node
            .extension_value("KHR_node_visibility")
            .and_then(|v| v.get("visible")?.as_bool())
            == Some(false)
        {
            continue;
        }
        let (t, r, s) = node.transform().decomposed();
        let world = parent
            * Mat4::from_scale_rotation_translation(
                Vec3::from(s),
                Quat::from_array(r),
                Vec3::from(t),
            );
        // An instanced node draws its mesh at each instance only.
        let at: Vec<Mat4> = match (binds.get(&node.index()), instanced.get(&node.index())) {
            (Some(b), _) => vec![*b],
            (None, Some(i)) => i.iter().map(|m| world * *m).collect(),
            (None, None) => vec![world],
        };
        if let Some(mesh) = node.mesh() {
            for prim in mesh
                .primitives()
                .filter(|p| p.mode() == gltf::mesh::Mode::Triangles)
            {
                f(&prim, &at, &node);
            }
        }
        for c in node.children() {
            stack.push((c, world));
        }
    }
}

/// The asset ids of model `id`'s impostor atlases: the albedo, then the
/// normal and depth.
pub fn impostor_ids(id: &str) -> [String; 3] {
    [
        format!("{id}#impostor"),
        format!("{id}#impostor-normal"),
        format!("{id}#impostor-material"),
    ]
}
