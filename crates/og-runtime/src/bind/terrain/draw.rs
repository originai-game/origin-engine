//! What the renderer draws of the terrains: their extraction, diagnostics and the seabed grid.

use super::*;
use crate::bind::terrain_stream::Tiles;

/// Presentation-only diagnostics of the extracted terrain, from the same
/// clipmap layout the renderer uploads. Never stored in the ECS.
/// The samples the id pass draws this frame's streamed terrains with
/// (`og_render::IdHeights`): each one's level-0 heights and the hole mask
/// of the cell at each, decoded from its cooked tiles as they are read
/// (the tiles og.terrain.sample reads). A terrain whose field is in
/// memory is read from the scene.
pub(crate) fn id_heights(rs: &RenderState) -> impl Fn(usize, u32, u32) -> Option<(f32, bool)> + '_ {
    let loaded: Vec<Option<&super::LoadedTerrain>> = rs
        .scene
        .world
        .terrains
        .iter()
        .map(|d| {
            rs.terrain
                .loaded
                .iter()
                .find(|(_, t)| t.render == d.terrain)
                .map(|(_, t)| t)
        })
        .collect();
    move |k, c, r| {
        let t = (*loaded.get(k)?)?;
        t.cooked.as_ref()?;
        Some((
            (t.tile_sampler().sample)(c.into(), r.into()),
            t.hole_at(c, r),
        ))
    }
}

pub(crate) fn dump_render(rs: &RenderState, entity: u64) -> Option<Value> {
    let i = rs.ids.terrains.iter().position(|&e| e == entity)?;
    let t = rs.scene.world.terrains.get(i)?;
    let layout = rs.scene.terrain_layout(t.terrain)?;
    let height = match rs.backend.as_ref().map(|b| b.size()) {
        Some((_, ht)) if ht > 0 => ht,
        _ => crate::present::fx::viewport(rs).1 as u32,
    };
    let c = rs.scene.terrain_clipmap(
        i,
        &og_render::TerrainView::of(&rs.scene.frame.camera, height),
    )?;
    let regions: Vec<Value> = c
        .levels
        .iter()
        .map(|l| {
            let spacing = c.unit as f64 * l.step;
            let center = l.center.map(|v| v * c.unit as f64);
            let half = c.ring as f64 * spacing * 0.5;
            json!({
                "level": l.decimation(), "ring": l.hole.is_some(), "holeOffset": l.hole,
                "localBoundsXZ": [center[0] - half - layout.size.x as f64 * 0.5,
                    center[1] - half - layout.size.y as f64 * 0.5,
                    center[0] + half - layout.size.x as f64 * 0.5,
                    center[1] + half - layout.size.y as f64 * 0.5],
                "triangleSpacingLocal": spacing,
                "triangleSpacingWorldXZ": [t.transform.x_axis.truncate().length() as f64 * spacing,
                    t.transform.z_axis.truncate().length() as f64 * spacing],
                "seam": {"morph": l.morph, "startQuads": l.morph_start,
                    "widthQuads": if l.morph { c.morph_width } else { 0.0 }},
            })
        })
        .collect();
    Some(json!({
        "visible": t.visible, "cell": layout.cell().to_array(), "ringQuads": c.ring,
        "regionsBeforeCulling": regions, "skirts": false,
        "heightBlend": t.height_blend,
        "layers": t.layers.iter().enumerate().map(|(i, l)| json!({
            "index": i, "triplanar": l.triplanar, "tile": l.tile,
            "slope": l.slope, "slopeFade": l.slope_fade,
            "altitude": l.altitude, "altitudeFade": l.altitude_fade,
        })).collect::<Vec<_>>(),
        "projectionWeights": {"view": "terrainProjection", "rgb": ["X", "Y", "Z"],
            "normal": "filtered height-field normal", "exponent": 4},
        "verticalTexelDensity": {"view": "terrainDensity", "rgb": ["X", "Y", "Z"],
            "layer": "dominant raw layer", "units": "base-level albedo texels per vertical screen pixel",
            "encoding": "linear RGB d/(1+d), before projection weighting"},
        "normalMip": {"view": "terrainMip", "measurement": "isotropic derivative estimate",
            "colors": ["green", "yellow", "red", "cyan", "purple", "orange"]},
    }))
}

fn rgb(c: &Color) -> Vec3 {
    Vec3::new(c.r, c.g, c.b)
}

/// Terrain `t` as an og.Terrain draws it at `transform`.
fn placed(
    t: &LoadedTerrain,
    v: &record::Terrain,
    transform: glam::Mat4,
    budget: u64,
    fade_in: bool,
) -> og_render::Terrain {
    og_render::Terrain {
        terrain: t.render,
        transform,
        layers: t.layers.clone(),
        height_blend: t.height_blend,
        tracks: t.tracks,
        cast_shadows: v.cast_shadows && t.cast_shadows,
        lod: TerrainLod {
            spacing: if v.lod_spacing > 0.0 {
                v.lod_spacing
            } else {
                t.lod.spacing
            },
            ring: if v.lod_ring > 0 {
                v.lod_ring
            } else {
                t.lod.ring
            },
            budget: if budget > 0 { budget } else { t.lod.budget },
            error: v.lod_error.max(0.0),
        },
        fade_in,
        visible: v.visible,
        horizon_shadows: v.horizon_shadows,
        expose_soil: v.expose_soil,
        displacement_distance: v.displacement_distance.max(0.0),
        moisture: og_render::GroundMoisture::of(
            v.moisture,
            v.moisture_slope,
            v.moisture_canopy,
            v.moisture_patches,
            v.moisture_patch_size,
            v.moisture_bank,
        ),
        roads: t.roads.clone(),
    }
}

/// Whether og.GlobalIllumination, or a live region, traces this frame's
/// scene: as the game set it, under the player's own quality where they
/// chose one. Automatic quality may leave it out for a while; what it traces
/// is kept ready.
fn lit(rs: &RenderState) -> bool {
    let quality = (rs.display.settings.quality).map(og_render::RenderQuality::preset);
    let quality = quality.as_ref().unwrap_or(&rs.scene.frame.quality);
    quality.global_illumination
        && (rs.scene.look.post.gi.is_some() || !rs.scene.lighting.live_regions.is_empty())
        && (rs.backend.as_ref().and_then(|b| b.info())).is_some_and(|i| {
            i.caps.contains(og_render::Caps::COMPUTE)
                && !i.without.contains(og_render::LitFeatures::GI)
        })
}

/// og.Terrain components into `rs.scene.terrains`: each terrain placed by
/// its entity's world transform with its layers; og.GroundCover components
/// into the scene's covers by their form; then the streamed terrains' tiles.
/// A frame whose terrains are all new settles their tiles as a capture
/// does, so no frame draws a terrain before any of its tiles arrived (web
/// findings #5: Lantern Vale's first frame drew no ground, on one host at
/// tick 0 and on the other at tick 1, and auto exposure started from that
/// frame's metering). One that joins a terrain already shown is not drawn,
/// nor its cover, until its tiles are made (`terrain_stream.rs`); an entity
/// that takes other data shows what it had until then.
// A guarded entry into the 3D world's engine module (wasm-modules.json).
#[inline(never)]
pub(crate) fn extract(world: &World, rs: &mut RenderState, h: &mut Hierarchy) -> Vec<(u64, u32)> {
    rs.scene.world.terrains.clear();
    rs.ids.terrains.clear();
    rs.scene.frame.probes_wait = false;
    let layout = rs.draw.terrain.clone();
    let mut settle = std::mem::take(&mut rs.terrain.settle) || rs.terrain.resident;
    let budget = rs.terrain.budget;
    let mut streamed = Vec::new();
    // The drawn terrains with cooked cliffs: their load and draw indices.
    let mut cliffed = Vec::new();
    // The data each entity shows, and the draw indices of the terrains that
    // wait for their tiles with those that stand in for them.
    let mut showing = BTreeMap::new();
    let mut stands: BTreeMap<usize, usize> = BTreeMap::new();
    for (e, v) in crate::bind::physics_ext::Reader::World(world)
        .typed_rows::<record::Terrain>(layout.as_ref())
        .unwrap_or_default()
    {
        let Some(i) = crate::world::assets::index_of(v.data as f64) else {
            continue;
        };
        let Some(t) = rs.terrain.loaded.get(i) else {
            rs.notes
                .push(format!("og.Terrain on entity {e} names no loaded terrain"));
            continue;
        };
        let world = h.world_of(e);
        rs.scene
            .world
            .terrains
            .push(placed(t, &v, world, budget, !settle));
        rs.ids.terrains.push(e);
        // A field's tiles are made for a renderer only.
        if (t.cooked.is_some() && !t.edited) || rs.backend.is_some() {
            streamed.push((i, rs.scene.world.terrains.len() - 1));
        }
        if !t.cliffs.is_empty() {
            cliffed.push((i, rs.scene.world.terrains.len() - 1, e));
        }
        let k = rs.scene.world.terrains.len() - 1;
        let st = &mut rs.terrain;
        let waits = streamed.last().is_some_and(|s| s.1 == k)
            && (!st.drawn.contains(&i) || st.streamer.arriving(i));
        let before = st.showing.get(&e).copied().filter(|&b| b != i);
        let Some(before) = before.filter(|_| waits && !settle) else {
            showing.insert(e, i);
            continue;
        };
        let Some(old) = st.loaded.get(before) else {
            // What it showed was freed: the new one is made in this frame.
            // It waits no longer, if it did.
            st.drawn.insert(i);
            st.streamer.remove(i);
            st.streamer.edited(i, None, None);
            showing.insert(e, i);
            continue;
        };
        rs.scene
            .world
            .terrains
            .push(placed(old, &v, world, budget, true));
        rs.ids.terrains.push(e);
        showing.insert(e, before);
        streamed.push((before, k + 1));
        if !old.cliffs.is_empty() {
            cliffed.push((before, k + 1, e));
        }
        stands.insert(k, k + 1);
    }
    rs.terrain.showing = showing;
    // With no other terrain to show, a new one is shown whole at once.
    let st = &mut rs.terrain;
    st.streamer.by_tick = !rs.display.kind.displayed();
    for i in st.streamer.leave(&streamed.iter().map(|s| s.0).collect()) {
        st.drawn.remove(&i);
    }
    // A capture's frame waits for its pipelines, and so does the first.
    st.streamer.compiling = !settle
        && rs.display.kind.displayed()
        && (rs.backend.as_ref()).is_some_and(|b| b.frame_stats().ground_made == Some(false));
    let shown = |st: &TerrainState, i| st.drawn.contains(&i) && st.streamer.made(i);
    settle |= !streamed.is_empty() && !streamed.iter().any(|&(i, _)| shown(st, i));
    for &(i, k) in &streamed {
        if settle && !shown(st, i) {
            rs.scene.world.terrains[k].fade_in = false;
        }
        if st.drawn.insert(i) {
            st.streamer.arrive(i);
        }
    }
    // og.GroundCover: what grows over the drawn terrain of the same data,
    // placed and drawn by the renderer; its form is the og.CoverBlades,
    // og.CoverMesh or og.CoverModel beside it (none: a meadow's community).
    rs.scene.world.scatters.clear();
    rs.scene.world.grass.clear();
    rs.ids.grass.clear();
    rs.scene.world.instance_sets = rs
        .terrain
        .instance_sets
        .iter()
        .filter_map(|(i, s)| Some((i, s.clone()?)))
        .collect();
    rs.terrain.scatter_issues.clear();
    let reader = crate::bind::physics_ext::Reader::World(world);
    let blades: og_core::IdMap<u64, record::CoverBlades> = reader
        .typed_rows::<record::CoverBlades>(rs.draw.cover_blades.as_ref())
        .unwrap_or_default()
        .into_iter()
        .collect();
    let meshes: og_core::IdMap<u64, record::CoverMesh> = reader
        .typed_rows::<record::CoverMesh>(rs.draw.cover_mesh.as_ref())
        .unwrap_or_default()
        .into_iter()
        .collect();
    let models: og_core::IdMap<u64, record::CoverModel> = reader
        .typed_rows::<record::CoverModel>(rs.draw.cover_model.as_ref())
        .unwrap_or_default()
        .into_iter()
        .collect();
    let layout = rs.draw.cover.clone();
    for (e, v) in reader
        .typed_rows::<record::GroundCover>(layout.as_ref())
        .unwrap_or_default()
    {
        if !v.visible {
            continue;
        }
        // A set's copies, where it put them in the entity's frame; else
        // placed over the drawn terrain of the same data.
        let instances = crate::world::assets::index_of(v.instances as f64)
            .filter(|&i| rs.terrain.instance_sets.get(i).is_some_and(Option::is_some))
            .map(|set| og_render::ScatterInstances {
                set,
                kind: v.kind.min(u32::from(u16::MAX)) as u16,
                transform: h.world_of(e),
            });
        let terrain = if instances.is_some() {
            usize::MAX
        } else {
            let Some(i) = crate::world::assets::index_of(v.data as f64) else {
                continue;
            };
            let Some(t) = rs.terrain.loaded.get(i) else {
                rs.notes.push(format!(
                    "og.GroundCover on entity {e} names no loaded terrain"
                ));
                continue;
            };
            let Some(terrain) = rs
                .scene
                .world
                .terrains
                .iter()
                .position(|d| d.terrain == t.render)
            else {
                continue;
            };
            stands.get(&terrain).copied().unwrap_or(terrain)
        };
        let density_map = crate::world::assets::index_of(v.density_map as f64)
            .and_then(|i| rs.textures.get(i).copied());
        if let Some(m) = models.get(&e) {
            cover_model(rs, e, &v, m, terrain, instances, density_map);
        } else if let Some(m) = meshes.get(&e) {
            cover_mesh(rs, e, &v, m, terrain, instances, density_map);
        } else if terrain != usize::MAX {
            let rules = cover_grass(&v, density_map);
            // A stylised look has one even sward in place of the meadow's
            // species.
            let sward = rs.scene.look.stylise.is_active().then(sward);
            let fields = if let Some(b) = blades.get(&e).cloned().or(sward) {
                let texture = |h: u64| {
                    crate::world::assets::index_of(h as f64)
                        .and_then(|i| rs.textures.get(i).copied())
                };
                vec![og_render::Grass {
                    density: b.density,
                    height: b.height,
                    height_variation: b.height_variation,
                    width: b.width,
                    tip_width: b.tip_width,
                    crossed: b.crossed,
                    curve: b.curve,
                    lean: b.lean,
                    clump_size: b.clump_size,
                    clump_lean: b.clump_lean,
                    tufts: b.tufts,
                    base_color: rgb(&b.base_color),
                    tip_color: rgb(&b.tip_color),
                    dry_color: rgb(&b.dry_color),
                    dryness: b.dryness,
                    translucency: b.translucency,
                    roughness: b.roughness,
                    sway: b.sway,
                    stiffness: b.stiffness,
                    flutter: b.flutter,
                    recovery: b.recovery,
                    texture: texture(b.texture),
                    variants: b.variants,
                    variant_by_clump: b.variant_by_clump,
                    height_map: texture(b.height_map),
                    ..rules
                }]
            } else {
                let pictures = *rs
                    .terrain
                    .meadow
                    .get_or_insert_with(|| community::Pictures::draw(&mut rs.scene));
                community::fields(&v, rules, pictures)
            };
            for grass in fields {
                rs.scene
                    .world
                    .grass
                    .push(og_render::GrassDraw { terrain, grass });
                rs.ids.grass.push(e);
            }
        }
    }
    // What their trees shed, over all of it.
    let grown: Vec<usize> = (0..rs.scene.world.terrains.len())
        .filter(|k| !stands.contains_key(k))
        .collect();
    litter::lay(rs, &grown);
    // og.TerrainStamp: meshes drawn with the drawn terrain of the same
    // data, in its material and blended into its ground.
    rs.scene.world.terrain_stamps.clear();
    rs.ids.stamps.clear();
    let layout = rs.draw.stamp.clone();
    for (e, v) in crate::bind::physics_ext::Reader::World(world)
        .typed_rows::<record::TerrainStamp>(layout.as_ref())
        .unwrap_or_default()
    {
        if !v.visible {
            continue;
        }
        let Some(t) =
            crate::world::assets::index_of(v.data as f64).and_then(|i| rs.terrain.loaded.get(i))
        else {
            rs.notes.push(format!(
                "og.TerrainStamp on entity {e} names no loaded terrain"
            ));
            continue;
        };
        let Some(terrain) = rs
            .scene
            .world
            .terrains
            .iter()
            .position(|d| d.terrain == t.render)
        else {
            continue;
        };
        let terrain = stands.get(&terrain).copied().unwrap_or(terrain);
        let geometry = (v.geometry & 0xffff_ffff) as usize;
        let Some(&mesh) = rs.geometries.get(geometry) else {
            continue;
        };
        rs.scene
            .world
            .terrain_stamps
            .push(og_render::TerrainStampDraw {
                terrain,
                mesh,
                transform: h.world_of(e),
                blend: v.blend,
                layer: None,
                strata: og_render::Strata::None,
                join: 0.0,
                aged: None,
                cast_shadows: v.cast_shadows,
            });
        rs.ids.stamps.push(e);
    }
    // A generated terrain's cliffs: its own stamps, drawn with it.
    for (i, k, e) in cliffed {
        let terrain = &rs.terrain.loaded[i];
        let meshes = terrain
            .cliff_meshes
            .get_or_init(|| cliff_meshes(&mut rs.scene, &terrain.cliffs));
        let drawn = &rs.scene.world.terrains[k];
        let (transform, cast_shadows) = (drawn.transform, drawn.cast_shadows);
        for &(mesh, layer, strata, blend, aged) in meshes {
            rs.scene
                .world
                .terrain_stamps
                .push(og_render::TerrainStampDraw {
                    terrain: k,
                    mesh,
                    transform,
                    blend,
                    layer,
                    strata,
                    // A riverbed's boulders have no beds, and keep their line.
                    join: if strata == og_render::Strata::None {
                        0.0
                    } else {
                        CLIFF_JOIN
                    },
                    aged,
                    cast_shadows,
                });
            rs.ids.stamps.push(e);
        }
    }
    // What wheels, feet and bodies have pressed into the soft ground near the
    // camera.
    let middle = og_render::marks_middle(rs.scene.frame.camera.position.xz());
    let physics = rs.draw.atmo.physics.as_ref();
    rs.scene.world.ground_marks = physics.map_or(vec![], |p| {
        let near = p.marks(middle, og_render::MARKS_REACH);
        let drawn = |(mark, kept, id)| og_render::GroundMark { id, mark, kept };
        near.into_iter().map(drawn).collect()
    });
    rs.scene.world.raised = physics.map_or(vec![], |p| p.raised());
    // og.CoverPusher: what presses the cover (the renderer's trample map),
    // placed by their entities' drawn transforms.
    rs.scene.atmosphere.grass_pushers.clear();
    let layout = rs.draw.cover_pusher.clone();
    for (e, v) in crate::bind::physics_ext::Reader::World(world)
        .typed_rows::<record::CoverPusher>(layout.as_ref())
        .unwrap_or_default()
    {
        let m = h.world_of(e);
        rs.scene
            .atmosphere
            .grass_pushers
            .push(og_render::GrassPusher {
                entity: e,
                position: m.transform_point3(glam::Vec3::ZERO),
                radius: v.radius,
                height: v.height,
                strength: v.strength,
            });
    }
    // og.CoverClearing: the boxes no cover grows in, placed by their
    // entities' drawn transforms.
    rs.scene.world.scatter_clearings.clear();
    let layout = rs.draw.cover_clearing.clone();
    for (e, v) in crate::bind::physics_ext::Reader::World(world)
        .typed_rows::<record::CoverClearing>(layout.as_ref())
        .unwrap_or_default()
    {
        rs.scene
            .world
            .scatter_clearings
            .push(og_render::ScatterClearing {
                transform: h.world_of(e),
                size: v.size,
            });
    }
    // The terrains' tiles, as the camera needs them.
    if !streamed.is_empty() {
        let height = match rs.backend.as_ref().map(|b| b.size()) {
            Some((_, ht)) if ht > 0 => ht,
            _ => crate::present::fx::viewport(rs).1 as u32,
        };
        let view = og_render::TerrainView::of(&rs.scene.frame.camera, height);
        let terrains = rs.scene.world.terrains.clone();
        let details: Vec<f32> = (0..terrains.len())
            .map(|k| rs.scene.scatter_detail(k))
            .collect();
        let lit = lit(rs);
        let st = &mut rs.terrain;
        let drawn: Vec<crate::bind::terrain_stream::Drawn> = streamed
            .iter()
            .filter_map(|&(i, k)| {
                let t = &st.loaded[i];
                let (tiles, range) = match &t.cooked {
                    Some(c) if !t.edited => (Tiles::Cooked(c.clone()), c.range),
                    _ => {
                        let (field, range) = rs.scene.terrain_field_tiles(t.render)?;
                        (Tiles::Field(field), range)
                    }
                };
                Some(crate::bind::terrain_stream::Drawn {
                    index: i,
                    render: t.render,
                    tiles,
                    range,
                    terrain: &terrains[k],
                    detail: details[k],
                })
            })
            .collect();
        let hooks = crate::engine::hooks();
        st.streamer.update(
            &drawn,
            &mut rs.scene,
            view,
            lit,
            settle,
            hooks.as_deref(),
            &mut rs.notes,
        );
        rs.scene.frame.probes_wait = st.streamer.light_waits();
        for &(i, k) in &streamed {
            rs.scene.world.terrains[k].visible &=
                !st.streamer.arriving(i) && !stands.contains_key(&k);
        }
    }
    Vec::new()
}

/// What a copy of a cover's model draws, in the model's space: every
/// part, with its coarser levels and their materials.
type CoverPart = (
    og_render::MeshHandle,
    og_render::MaterialHandle,
    og_render::ScatterLevels,
    [Option<og_render::MaterialHandle>; og_render::SCATTER_LEVELS - 1],
);

/// The default grass of a stylised look: one even sward, dense enough to read
/// as a single surface with lighter tips.
fn sward() -> record::CoverBlades {
    let rgb = |r, g, b| og_api::wire::Color { r, g, b };
    record::CoverBlades {
        density: 340.0,
        height: 0.5,
        height_variation: 0.3,
        width: 0.026,
        curve: 0.6,
        lean: 0.35,
        clump_size: 2.4,
        clump_lean: 0.5,
        tufts: 0.0,
        base_color: rgb(0.065, 0.17, 0.04),
        tip_color: rgb(0.3, 0.5, 0.115),
        dry_color: rgb(0.55, 0.5, 0.2),
        dryness: 0.05,
        translucency: 0.7,
        ..Default::default()
    }
}

/// The rules of an og.GroundCover as a field of blades keeps them.
fn cover_grass(
    v: &record::GroundCover,
    density_map: Option<og_render::TextureHandle>,
) -> og_render::Grass {
    og_render::Grass {
        layers: v.layers,
        edge: v.edge,
        noise_scale: v.patch_size,
        noise_threshold: v.patch_threshold,
        color_variation: v.color_variation,
        seasonal: v.seasonal,
        seed: v.seed,
        water_depth: [v.water_depth_min, v.water_depth_max],
        water_depth_fade: v.water_depth_fade,
        shade: [v.shade_min, v.shade_max],
        shade_fade: v.shade_fade,
        moisture: [v.moisture_min, v.moisture_max],
        moisture_fade: v.moisture_fade,
        road: [v.road_min, v.road_max],
        road_fade: v.road_fade,
        slope: [v.slope_min, v.slope_max],
        slope_fade: v.slope_fade,
        density_map,
        ..og_render::Grass::default()
    }
}

/// The render placement of an og.GroundCover's copies.
fn cover_placement(
    v: &record::GroundCover,
    sway: f32,
    density: f32,
    density_map: Option<og_render::TextureHandle>,
) -> og_render::TerrainScatter {
    og_render::TerrainScatter {
        layers: v.layers,
        edge: v.edge,
        density,
        scale: [v.min_scale, v.max_scale],
        scale_skew: v.scale_skew,
        jitter: v.scale_jitter,
        tilt: v.tilt.to_radians(),
        sink: v.sink,
        girth: v.girth,
        tint: [v.color_variation, v.hue_variation],
        seam: v.seam,
        align: v.align,
        seed: v.seed,
        sway,
        noise_scale: v.patch_size,
        noise_threshold: v.patch_threshold,
        footprint: v.footprint,
        priority: v.priority,
        water_depth: [v.water_depth_min, v.water_depth_max],
        water_depth_fade: v.water_depth_fade,
        shade: [v.shade_min, v.shade_max],
        shade_fade: v.shade_fade,
        moisture: [v.moisture_min, v.moisture_max],
        moisture_fade: v.moisture_fade,
        road: [v.road_min, v.road_max],
        road_fade: v.road_fade,
        slope: [v.slope_min, v.slope_max],
        slope_fade: v.slope_fade,
        density_map,
        individual: [0, 1],
    }
}

/// An og.GroundCover with an og.CoverModel into the scene's scattered
/// copies: the model's parts as one copy, the first placing it. A plant's
/// set shares out the copies the cover places; an instance set's copies
/// each name their own plant.
fn cover_model(
    rs: &mut RenderState,
    e: u64,
    v: &record::GroundCover,
    m: &record::CoverModel,
    terrain: usize,
    instances: Option<og_render::ScatterInstances>,
    density_map: Option<og_render::TextureHandle>,
) {
    let mut models = vec![m.model];
    if instances.is_none() {
        models.extend(rs.individuals.get(&m.model).into_iter().flatten());
    }
    // Hidden as its og.Model entities are (its streaming group, which a set
    // shares, not resident).
    let mut waiting = std::collections::BTreeSet::new();
    let hidden = models.iter().any(|&model| {
        crate::world::stream::model_hidden(&rs.decoded, &rs.fx.models, model, &mut waiting)
    });
    if hidden {
        crate::world::stream::say_waiting(&mut rs.waiting_groups, waiting);
        return;
    }
    let made: Result<Vec<_>, &str> = models.iter().map(|&m| model_parts(rs, m)).collect();
    let made = match made {
        Ok(made) => made,
        Err(issue) => {
            rs.notes
                .push(format!("og.CoverModel on entity {e}: {issue}"));
            rs.terrain.scatter_issues.insert(e, issue.into());
            return;
        }
    };
    let of = made.len() as u32;
    for (which, (parts, impostor)) in (0..).zip(made) {
        for (level, _) in parts.iter().flat_map(|p| p.2.into_iter().flatten()) {
            rs.geo.make_level(&mut rs.scene, level);
        }
        let scatter = og_render::TerrainScatter {
            individual: [which, of],
            ..cover_placement(v, m.sway, m.density, density_map)
        };
        push_parts(rs, e, terrain, scatter, impostor, instances, parts);
    }
}

/// What a copy of model `asset` draws, and its impostor.
fn model_parts(
    rs: &RenderState,
    asset: u64,
) -> Result<(Vec<CoverPart>, Option<og_render::Impostor>), &'static str> {
    let Some(model) = rs.models.get(&asset) else {
        return Err("model names no loaded glTF (og.load.gltf)");
    };
    let lods = rs.model_lods.get(&asset);
    let card = lods.and_then(|l| l.impostor.as_ref()).map(|i| i.1);
    let mut parts: Vec<CoverPart> = Vec::new();
    let mut seen = Vec::new();
    for (k, &(mesh, material, _)) in model.iter().enumerate() {
        if seen.contains(&mesh) {
            continue;
        }
        seen.push(mesh);
        // The coarser levels it draws (scatter_picks).
        let picks = lods.and_then(|l| l.parts.get(k)).map_or(Vec::new(), |l| {
            crate::world::assets::models::scatter_picks(&rs.geo, &rs.scene, mesh, l, card)
        });
        // The part placed where its nodes put it (the load placed every
        // part a node moves), or standing at the model's origin as made,
        // with its own levels.
        let (mesh, levels) = lods
            .and_then(|l| l.scatter_meshes.iter().find(|p| p.0 == mesh))
            .map_or_else(
                || {
                    let mut levels = og_render::ScatterLevels::default();
                    let own = lods.and_then(|l| l.parts.get(k));
                    for (to, &p) in levels.iter_mut().zip(&picks) {
                        *to = own.map(|o| o[p]);
                    }
                    (mesh, levels)
                },
                |p| (p.1, p.2),
            );
        parts.push((
            mesh,
            material,
            levels,
            std::array::from_fn(|level| {
                let level = picks.get(level).map_or(level, |p| *p);
                lods.map(|l| l.material(k, level + 1, material))
            }),
        ));
    }
    if parts.is_empty() {
        return Err("model has no mesh");
    }
    Ok((parts, lods.and_then(|l| l.impostor.map(|i| i.0))))
}

/// An og.GroundCover with an og.CoverMesh into the scene's scattered
/// copies: the one mesh in its material.
fn cover_mesh(
    rs: &mut RenderState,
    e: u64,
    v: &record::GroundCover,
    m: &record::CoverMesh,
    terrain: usize,
    instances: Option<og_render::ScatterInstances>,
    density_map: Option<og_render::TextureHandle>,
) {
    let index = |h: u64| (h & 0xffff_ffff) as usize;
    let (Some(&mesh), Some(&material)) = (
        rs.geometries.get(index(m.geometry)),
        rs.materials.get(index(m.material)),
    ) else {
        return;
    };
    // A destroyed geometry or material draws nothing.
    if !rs.scene.contains_mesh(mesh) || !rs.scene.contains_material(material) {
        return;
    }
    let scatter = cover_placement(v, m.sway, m.density, density_map);
    let level = |h, error: f32| {
        if h == 0 || !error.is_finite() || error <= 0. {
            return None;
        }
        let &id = rs.geometries.get(index(h))?;
        rs.scene.contains_mesh(id).then_some((id, error))
    };
    let coarse = level(m.coarse, m.coarse_error);
    let far = if coarse.is_some() && m.far_error > m.coarse_error {
        level(m.far, m.far_error)
    } else {
        None
    };
    // Without levels of its own, the engine's: every copy then draws by
    // its size on screen, in the camera's passes and the shadows' alike.
    let levels = match coarse {
        Some(_) => [coarse, far, None, None],
        None => crate::present::geometry::auto_levels(rs, index(m.geometry), mesh),
    };
    let parts = vec![(mesh, material, levels, Default::default())];
    push_parts(rs, e, terrain, scatter, None, instances, parts);
}

/// A cover's parts into the scene's scattered copies: a model's parts are
/// one copy, the first places it and the rest draw with it.
fn push_parts(
    rs: &mut RenderState,
    e: u64,
    terrain: usize,
    scatter: og_render::TerrainScatter,
    impostor: Option<og_render::Impostor>,
    instances: Option<og_render::ScatterInstances>,
    parts: Vec<CoverPart>,
) {
    let first = rs.scene.world.scatters.len();
    for (k, (mesh, material, lods, lod_materials)) in parts.into_iter().enumerate() {
        rs.scene.world.scatters.push(og_render::ScatterDraw {
            id: e,
            terrain,
            mesh,
            material,
            scatter,
            impostor,
            with: (k > 0).then_some(first),
            lods,
            lod_materials,
            instances,
        });
    }
}

/// The heights of a terrain under a sea (og.Sea.seabed): the terrain
/// at load index `index`, placed by `m`, sampled as world heights on a grid
/// over the world xz rectangle `lo` to `hi` (its part over the terrain),
/// at the terrain's own spacing or coarser (at most 1025 samples a side;
/// [`SeabedGrid::heights`]). Off the terrain the seabed is unknown and taken
/// to be far below. With a key for what makes it (the terrain's heights'
/// version, its placement, the rectangle), so the tick and the frame share
/// one field and rebuild it only when one changes.
// A guarded entry into the 3D world's engine module (wasm-modules.json).
#[inline(never)]
pub(crate) fn seabed_grid(
    t: &TerrainState,
    index: usize,
    m: Mat4,
    lo: Vec2,
    hi: Vec2,
) -> Option<SeabedGrid> {
    let terrain = t.loaded.get(index)?;
    let size = terrain.size();
    let half = size * 0.5;
    let (along, _) = scales(m);
    // The terrain's footprint in the world, cut to the rectangle.
    let (mut tlo, mut thi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let w = m.transform_point3(Vec3::new(x * half.x, 0.0, z * half.y));
        tlo = tlo.min(Vec2::new(w.x, w.z));
        thi = thi.max(Vec2::new(w.x, w.z));
    }
    let (lo, hi) = (lo.max(tlo), hi.min(thi));
    if !(hi.x > lo.x && hi.y > lo.y) {
        return None;
    }
    let l = terrain.layout;
    let spacing = (size.x / (l.columns.max(2) - 1) as f32) * along;
    let extent = (hi - lo).max_element();
    let cell = spacing.max(extent / 1024.0).max(1e-3);
    let columns = (((hi.x - lo.x) / cell).ceil() as u32 + 1).max(2);
    let rows = (((hi.y - lo.y) / cell).ceil() as u32 + 1).max(2);
    let mut key = og_core::hash::StableHasher::new();
    key.write_u64(terrain.generation);
    for v in m.to_cols_array().iter().chain(&[lo.x, lo.y, hi.x, hi.y]) {
        key.write_u32(v.to_bits());
    }
    Some(SeabedGrid {
        origin: lo,
        cell,
        columns,
        rows,
        key: key.finish(),
        index,
        m,
    })
}

impl SeabedGrid {
    /// The world height of its terrain's lowest ground.
    pub(crate) fn lowest(&self, t: &TerrainState) -> f32 {
        let low = t.loaded.get(self.index).map_or(0.0, |l| l.range().0);
        self.m.transform_point3(Vec3::Y * low).y
    }

    /// The world heights of its samples, row-major from `origin`.
    pub(crate) fn heights(&self, t: &TerrainState) -> Vec<f32> {
        let Some(terrain) = t.loaded.get(self.index) else {
            return vec![f32::MIN; (self.columns * self.rows) as usize];
        };
        let half = terrain.size() * 0.5;
        let inverse = self.m.inverse();
        let (deep, _) = terrain.range();
        let (m, lo, cell, columns, rows) =
            (self.m, self.origin, self.cell, self.columns, self.rows);
        terrain.with_heights(|h| {
            (0..rows)
                .flat_map(|r| (0..columns).map(move |c| (c, r)))
                .map(|(c, r)| {
                    let w = lo + Vec2::new(c as f32, r as f32) * cell;
                    let p = inverse.transform_point3(Vec3::new(w.x, 0.0, w.y));
                    let p = Vec2::new(p.x, p.z);
                    let inside = p.x.abs() <= half.x && p.y.abs() <= half.y;
                    let local = if inside { h(p) } else { deep - 1000.0 };
                    m.transform_point3(Vec3::new(p.x, local, p.y)).y
                })
                .collect()
        })
    }
}

/// [`seabed_grid`]'s grid: `columns` × `rows` samples from `origin` (world
/// xz) `cell` metres apart, and the key of what makes its heights.
pub(crate) struct SeabedGrid {
    pub origin: Vec2,
    pub cell: f32,
    pub columns: u32,
    pub rows: u32,
    pub key: u64,
    index: usize,
    m: Mat4,
}

/// Metres above the ground over which a cliff face takes the ground's
/// look: its foot and lip meet the ground without a seam, its face is rock.
/// A face shorter than four times that blends over a quarter of its
/// height, so a boulder in a riverbed is stone above its foot.
const CLIFF_BLEND: f32 = 0.6;
const CLIFF_BLEND_SHARE: f32 = 0.25;
/// Metres from the line over which a cliff and a rock against it (og.Mesh.seam
/// `join`) run into each other: a material's own `seamWidth`.
const CLIFF_JOIN: f32 = 0.15;

fn cliff_meshes(
    scene: &mut og_render::RenderScene,
    cliffs: &[og_bundle::runtime::TerrainCliff],
) -> Vec<crate::bind::terrain::CliffMesh> {
    cliffs
        .iter()
        .map(|c| {
            let mesh = scene.add_mesh(og_render::MeshData {
                vertices: (0..c.positions.len())
                    .map(|k| og_render::Vertex {
                        position: c.positions[k],
                        normal: c.normals[k],
                        uv: c.uvs[k],
                        color: c
                            .aging
                            .as_ref()
                            .map_or([1.0; 4], |a| a.amounts[k].map(|v| f32::from(v) / 255.0)),
                        // Stamps read their layers without one: it holds the
                        // colour of their bed.
                        tangent: c.tint.get(k).map_or([0.0; 4], |&[r, g, b]| {
                            [r, g, b, 128].map(|v| f32::from(v) / 128.0)
                        }),
                    })
                    .collect(),
                indices: c.indices.clone(),
            });
            let (lo, hi) = c
                .positions
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                    (lo.min(p[1]), hi.max(p[1]))
                });
            let stands = if c.rise > 0.0 { c.rise } else { hi - lo };
            let blend = CLIFF_BLEND.min(CLIFF_BLEND_SHARE * stands.max(0.0));
            let aged = c.aging.as_ref().map(|a| og_render::StampAged {
                fade: a.fade,
                stain: a.stain,
                moss: a.moss,
                patch: a.patch,
                patchiness: a.patchiness,
            });
            let strata = if !c.tint.is_empty() {
                og_render::Strata::Tinted
            } else if c.bed > 0.0 {
                og_render::Strata::Bands(c.bed)
            } else if c.layer.is_none() {
                og_render::Strata::Ground
            } else {
                og_render::Strata::None
            };
            (mesh, c.layer, strata, blend, aged)
        })
        .collect()
}
