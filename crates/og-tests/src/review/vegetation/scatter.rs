//! Whole plants scattered on a terrain as og.TerrainScatter.model has
//! og-runtime make them, their copies handing over to their impostor cards
//! with distance: `vegetation-scatter`, with `@autumn`, `@winter` and
//! `@toon`.

use super::plants::{bundle, card_distance, plant};
use crate::registry::GfxScene;
use crate::stage::kit;
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Camera, Grass, GrassDraw, MaterialStyle, OutlinePlace, Projection, ScatterDraw, Terrain,
    TerrainControl, TerrainData, TerrainLayer, TerrainScatter, Wind,
};
use std::sync::Arc;

/// `vegetation-scatter`'s ground: a hill 6 m high on a slope that rises
/// 2 m every 64 m to the north.
fn hill_height(x: f32, z: f32) -> f32 {
    1.0 - z / 32.0 + 6.0 * (-(x * x + z * z) / 320.0).exp()
}

/// The hill and the land round it, 384 m square, out to where the kit's
/// hills take over.
fn hill() -> TerrainData {
    let (n, size) = (385u32, 384.0f32);
    let at = |i: u32| (i as f32 / (n - 1) as f32 - 0.5) * size;
    let heights: Vec<f32> = (0..n * n)
        .map(|i| hill_height(at(i % n), at(i / n)))
        .collect();
    // The control map (0.75 m a texel): the meadow (layer 1, where nothing
    // is scattered) south of a ragged line 40 m from the hill's top, the
    // wood's ground (layer 0) north of it.
    let m = 512u32;
    let mut rgba = Vec::with_capacity((m * m * 4) as usize);
    for y in 0..m {
        for x in 0..m {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / m as f32 * size - size * 0.5;
            let edge = 40.0 + 6.0 * (p.x * 0.11).sin() + 3.0 * (p.x * 0.37 + 1.0).cos();
            let meadow = ((p.y - edge) / 3.0).clamp(0.0, 1.0);
            let w = (meadow * 255.0) as u8;
            rgba.extend_from_slice(&[255 - w, w, 0, 0]);
        }
    }
    TerrainData {
        heights: Arc::from(heights),
        control: Some(TerrainControl {
            width: m,
            height: m,
            rgba: Arc::from(rgba),
        }),
        ..TerrainData::flat(Vec2::splat(size), n, n)
    }
}

/// The temperate year of the seasons' variants: the leaves bud on day
/// 100, open over 21 days, turn 190 days later over 18 and fall from 10 to
/// 38 days after the turn starts.
const LEAF_BUD: f32 = 100.0;
const LEAF_GROWING: f32 = 190.0;

/// `vegetation-scatter`: og.TerrainScatter.model's whole plants: one
/// `ScatterDraw` per part, the parts after the first drawn `with` it, each
/// with its cooked levels (`lods`, `lod_materials`), oaks keeping pines and
/// shrubs out of their footprint (`priority`, `footprint`), every copy
/// handing over to its impostor card past [`card_distance`] (shrubs from
/// 28 m, pines from 81 m, oaks from 113 m, cross-dithered), a light wind
/// swaying each copy's wood and leaves as one plant; og.Grass on the
/// meadow's layer. From the meadow 6 m up at the wood's edge, looking
/// along it over the hill: the shrubs nearest turning to cards in the
/// foreground, the pines' and then the oaks' hand-over further in, so a
/// card lit, shadowed or coloured unlike its mesh shows as a band across
/// the wood. At the compatibility tier the placement, the cards and the
/// grass take their fallbacks.
pub fn scatter(g: &mut GfxScene) -> Result<(), String> {
    let bundle = bundle()?;
    let scene = &mut g.scene;
    let h = scene.add_terrain(hill());
    let (grass, grass_normal) = kit::layer_maps(scene, "grass");
    let wood_floor = TerrainLayer {
        albedo: Some(grass),
        normal: Some(grass_normal),
        roughness: 0.95,
        tile: 3.5,
        anti_tiling: 0.5,
        macro_tint: 0.5,
        macro_relief: 0.5,
        ..Default::default()
    };
    scene.world.terrains.push(Terrain {
        // The wood's floor (layer 0, where the plants are scattered) and
        // the meadow (layer 1, the grass's).
        layers: vec![wood_floor, wood_floor],
        fade_in: false,
        ..Terrain::new(h)
    });
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            layer: 1,
            height: 0.4,
            dryness: 0.1,
            cast_shadows: true,
            ..Default::default()
        },
    });
    kit::hills(scene, None);
    crate::terrain_scenes::afternoon(scene);
    scene.lighting.light.direction_to_light = Vec3::new(0.5, 0.7, 0.45).normalize();
    scene.lighting.light.max_shadow_distance = 160.0;
    crate::terrain_scenes::fair_sky(scene, 8.6);
    // (plant, copies a square metre, seed, priority, footprint in metres,
    // the share of the ground its noise leaves bare).
    for (name, density, seed, priority, footprint, bare) in [
        ("oak", 0.012, 3, 3, 5.0, 0.5),
        ("pine", 0.016, 5, 2, 4.0, 0.55),
        ("bush", 0.03, 9, 1, 2.0, 0.4),
    ] {
        let p = plant(scene, &bundle, name)?;
        let scatter = TerrainScatter {
            density,
            distance: 200.0,
            fade: 0.1,
            scale: [0.7, 1.15],
            seed,
            priority,
            footprint,
            noise_scale: 14.0,
            noise_threshold: bare,
            sway: 1.0,
            ..TerrainScatter::default()
        };
        // A model's parts are one copy: the first places it, the rest
        // draw with it (og-runtime's terrain.rs `extract`).
        let first = scene.world.scatters.len();
        for (k, (mesh, material, local)) in p.parts.into_iter().enumerate() {
            // A scatter draws a part as it is made: a grown plant's stand
            // at its origin (og-runtime skips a model whose nodes move
            // its parts and that has no impostor).
            if local != Mat4::IDENTITY {
                return Err(format!("{name}: a part is moved by its node"));
            }
            scene.world.scatters.push(ScatterDraw {
                id: 0,
                terrain: 0,
                mesh,
                material,
                scatter,
                cast_shadows: true,
                impostor: p.impostor,
                impostor_distance: p.impostor.map_or(0.0, card_distance),
                with: (k > 0).then_some(first),
                lods: p.levels[k],
                lod_materials: p.level_materials[k],
                instances: None,
            });
        }
    }
    scene.atmosphere.wind = Some(Wind {
        strength: 0.06,
        direction: Vec3::new(1.0, 0.0, 0.3).normalize(),
        ..Wind::default()
    });
    // The wind's phase: 1.5 s in.
    scene.frame.tick = 90;
    scene.frame.camera = Camera {
        position: Vec3::new(-12.0, 6.0, 62.0),
        target: Vec3::new(4.0, 3.0, -40.0),
        far: 4000.0,
        projection: Projection::Perspective {
            fov_y_degrees: 50.0,
        },
        ..Default::default()
    };
    Ok(())
}

/// The leaves on `day` of the temperate year, on the copies, their levels
/// and their cards.
fn season(g: &mut GfxScene, day: f32) {
    g.scene.atmosphere.leaves = Some(og_render::foliage::LeafCalendar {
        year: og_env::season::LeafYear::Seasonal {
            bud: LEAF_BUD,
            growing: LEAF_GROWING,
            opening: 21.0,
            turning: 18.0,
            fall: [10.0, 38.0],
        },
        day,
    });
}

/// `vegetation-scatter@autumn`: day 314 of an og.Season year, the leaves
/// turned and half fallen.
pub fn autumn(g: &mut GfxScene) -> Result<(), String> {
    season(g, LEAF_BUD + LEAF_GROWING + 24.0);
    Ok(())
}

/// `vegetation-scatter@winter`: day 350, the trees bare.
pub fn winter(g: &mut GfxScene) -> Result<(), String> {
    season(g, LEAF_BUD + LEAF_GROWING + 60.0);
    Ok(())
}

/// `vegetation-scatter@toon`: the scatter under the anime cel look's
/// `MaterialStyle` (two bands, a cool shadow tint, a 2.5 px line outside
/// the shape), at the wood's edge: the leaves, the cards beyond and the
/// meadow take the look's bands and its line as masses, as its meshes do.
pub fn toon(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    // templates/looks/anime-cel-3d.ts, its colours linear.
    scene.look.stylise.material = MaterialStyle {
        toon: true,
        shadow_tint: [0.0232, 0.0296, 0.117],
        shadow_tint_amount: 0.7,
        outline_color: [0.007, 0.0052, 0.0212],
        outline_width: 2.5,
        outline_distance: 10.0,
        outline_place: OutlinePlace::Outside,
        ..Default::default()
    };
    scene.frame.camera.position = Vec3::new(-6.0, 5.0, 52.0);
    scene.frame.camera.target = Vec3::new(2.0, 6.0, 18.0);
    Ok(())
}
