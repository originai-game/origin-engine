//! A terrain's eight layers (two control-map pages) and plants scattered on
//! its layers without shadows: `terrain-layers`.

use super::island::camera_at;
use super::meadow::{MEADOW_AHEAD, MEADOW_EYE, View, island_view};
use super::noise::fbm;
use crate::registry::GfxScene;
use crate::stage::island::{ISLAND_SIZE, flower_clump, island_height};
use crate::stage::textures::texture;
use crate::stage::textures::{smooth, tiling_fbm};
use glam::{Vec2, Vec3};
use og_render::{
    ColorSpace, Material, RenderScene, ScatterDraw, TerrainControl, TerrainLayer, TerrainScatter,
};
use std::sync::Arc;

/// `terrain-layers`' flowers: clumps of blossoms of colour `petal` (sRGB)
/// over half of a dark turf, the blossoms the layer's height.
fn flowers(scene: &mut RenderScene, petal: [f32; 3], seed: u32) -> og_render::TextureHandle {
    scene.add_texture(texture(256, ColorSpace::Srgb, |u, v| {
        let clump = tiling_fbm(u, v, 5, seed) + 0.3 * tiling_fbm(u, v, 14, seed + 1);
        let speck = tiling_fbm(u, v, 56, seed + 2);
        let turf = 0.7 + 0.5 * tiling_fbm(u, v, 32, seed + 3);
        if clump > 0.6 && speck > 0.42 {
            let g = 0.75 + 0.5 * speck;
            [
                (petal[0] * g).min(255.0) as u8,
                (petal[1] * g).min(255.0) as u8,
                (petal[2] * g).min(255.0) as u8,
                235,
            ]
        } else {
            [
                (52.0 * turf) as u8,
                (84.0 * turf) as u8,
                (34.0 * turf) as u8,
                110,
            ]
        }
    }))
}

/// The weights of `terrain-layers`' three extra layers at world `p` (xz),
/// their sum at most 1: the trodden mud of the path from behind the near
/// camera to the gate (2.4 m wide) and of the ruin's floor round the gate,
/// and drifts of heather and of gold flowers over the meadow within 150 m
/// of the gate, none within 5 m of the path.
fn layer_paint(p: Vec2) -> [f32; 3] {
    let right = Vec2::new(-MEADOW_AHEAD.y, MEADOW_AHEAD.x);
    let rel = p - MEADOW_EYE;
    let (ahead, to_right) = (rel.dot(MEADOW_AHEAD), rel.dot(right));
    let gate = Vec2::new(62.0, 13.0);
    // The path wanders a few metres about its line, straight into the gate.
    let line = 9.0
        + 4.0 * ((ahead - 20.0) / 42.0).clamp(-1.0, 1.0)
        + 9.0 * fbm(ahead / 45.0, 0.5, 2, 61) * smooth(4.0, 30.0, gate.x - ahead);
    let off = if ahead < gate.x - 4.0 && ahead > -60.0 {
        (to_right - line).abs()
    } else {
        f32::MAX
    };
    let edge = 1.2 * fbm(p.x / 2.5, p.y / 2.5, 2, 62);
    let mud = 1.0 - smooth(0.5, 1.9, off + edge);
    let from_gate = (Vec2::new(ahead, to_right) - gate).length();
    let clay =
        (1.0 - smooth(
            9.0,
            14.0,
            from_gate + 5.0 * fbm(p.x / 9.0, p.y / 9.0, 3, 63),
        )) * (1.0 - mud);
    let open = smooth(5.0, 9.0, off) * (1.0 - clay) * (1.0 - smooth(110.0, 150.0, from_gate));
    // The drifts thin out over metres, their edges ragged.
    let fine = 0.14 * fbm(p.x / 2.2, p.y / 2.2, 2, 66);
    let drift = |scale: f32, seed: u32| {
        smooth(0.0, 0.14, fbm(p.x / scale, p.y / scale, 3, seed) + fine) * open
    };
    let heather = drift(34.0, 64);
    let gold = drift(27.0, 65) * (1.0 - heather);
    [mud + clay, heather, gold]
}

/// `terrain-layers`: a terrain's eight layers (`MAX_TERRAIN_LAYERS`), the
/// last four on the control map's second page (two 2048² pages), each
/// blended into the grass by the terrain's height blend, and plants
/// scattered on two of them. The island's meadow from 7 m up behind the
/// near camera: its five layers (the woods' floor on the second page), and
/// three more painted ([`layer_paint`]) where the island's then give the
/// grass nothing: a mud path to the gate and the ruin's floor (the
/// island's rock, tinted), heather and gold flowers in drifts (their
/// ground [`flowers`], the plants [`flower_clump`]s scattered on the two
/// layers, beside the boulders' and the gate's shadows).
pub fn layers(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_view(View::Near)?;
    let heather = flowers(&mut scene, [150.0, 72.0, 176.0], 201);
    let gold = flowers(&mut scene, [236.0, 190.0, 44.0], 211);
    let t = &mut scene.world.terrains[0];
    let (grass, rock) = (t.layers[0], t.layers[1]);
    let painted = t.layers.len();
    for (albedo, tint, tile) in [
        (rock.albedo, [0.86, 0.72, 0.6], 5.0),
        (Some(heather), [1.0; 3], 6.0),
        (Some(gold), [1.0; 3], 6.0),
    ] {
        t.layers.push(TerrainLayer {
            albedo,
            normal: None,
            color: Vec3::from(tint),
            roughness: 0.9,
            tile,
            macro_tint: 0.5,
            macro_relief: 0.5,
            ..grass
        });
    }
    // The flowers themselves: plants scattered on the two flower layers.
    let bloom = scene.add_material(Material {
        base_color: [1.0; 4],
        roughness: 0.8,
        ..Default::default()
    });
    for (layer, petal, spike, seed) in [
        (painted + 1, [0.42, 0.12, 0.52], true, 31),
        (painted + 2, [0.95, 0.66, 0.05], false, 37),
    ] {
        let mesh = scene.add_mesh(flower_clump(petal, spike));
        scene.world.scatters.push(ScatterDraw {
            id: 0,
            terrain: 0,
            mesh,
            material: bloom,
            lod_materials: Default::default(),
            instances: None,
            scatter: TerrainScatter {
                layers: 1 << layer,
                density: 7.0,
                scale: [0.8, 1.4],
                align: 0.2,
                seed,
                sway: 0.7,
                ..Default::default()
            },
            impostor: None,
            with: None,
            lods: Default::default(),
        });
    }
    let eye = MEADOW_EYE - MEADOW_AHEAD * 14.0;
    let to = MEADOW_EYE + MEADOW_AHEAD * 58.0;
    scene.frame.camera = camera_at(
        Vec3::new(eye.x, island_height(eye.x, eye.y) + 7.0, eye.y),
        Vec3::new(to.x, island_height(to.x, to.y) + 3.0, to.y),
    );
    let handle = scene.world.terrains[0].terrain;
    let mut data = scene.terrain(handle).expect("the island").clone();
    // Both pages at 2048 texels (1 m): the island's layers resampled from
    // its map, their weights scaled down under the painted ones' by as
    // much as those take.
    let m = 2048u32;
    let page = (m * m * 4) as usize;
    let mut rgba = vec![0u8; page * 2];
    for y in 0..m {
        for x in 0..m {
            let p =
                (Vec2::new(x as f32, y as f32) + 0.5) / m as f32 * ISLAND_SIZE - ISLAND_SIZE * 0.5;
            let c = data.control_at(p);
            let at = ((y * m + x) * 4) as usize;
            let mut keep = 1.0;
            // Only the meadow about the view is painted.
            if (p - MEADOW_EYE).length() < 260.0 {
                for (i, w) in layer_paint(p).into_iter().enumerate() {
                    let k = painted + i;
                    rgba[k / 4 * page + at + k % 4] = (w * 255.0).round() as u8;
                    keep -= w;
                }
            }
            for (k, &w) in c.iter().enumerate().take(painted) {
                rgba[k / 4 * page + at + k % 4] = (w * keep.max(0.0) * 255.0).round() as u8;
            }
        }
    }
    data.control = Some(TerrainControl {
        width: m,
        height: m,
        rgba: Arc::from(rgba),
        tracks: false,
    });
    assert!(scene.set_terrain(handle, data));
    g.scene = scene;
    Ok(())
}
