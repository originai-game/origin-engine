//! A terrain's eight layers (two control-map pages) and plants scattered on
//! its layers without shadows: `terrain-layers`.

use super::island::{MEADOW_AHEAD, MEADOW_EYE, View, camera_at, island_view};
use super::noise::fbm;
use crate::fx_scenes::{smooth, tiling_fbm};
use crate::registry::GfxScene;
use crate::scenes::texture;
use crate::terrain_scenes::{ISLAND_SIZE, island_height};
use glam::{Vec2, Vec3};
use og_render::{
    ColorSpace, Material, MeshData, RenderScene, ScatterDraw, TerrainControl, TerrainLayer,
    TerrainScatter, Vertex,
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

/// A clump of seven flowering stems up to 0.55 m, their roots over a
/// disc 0.22 m in radius: each a thin green blade leaning outwards with a
/// blossom of colour `petal` (linear) at its tip, drawn on both sides: a
/// `spike` (heather: two crossed upright diamonds over the stem's upper
/// half) or a flat head 0.14 m across facing up (a buttercup's).
pub(super) fn flower_clump(petal: [f32; 3], spike: bool) -> MeshData {
    const STEMS: u32 = 7;
    let mut m = MeshData::default();
    let leaf = [0.2, 0.36, 0.1];
    // A fan of triangles about its first point, seen from both sides.
    let mut fan = |points: &[(Vec3, [f32; 3], f32)], normal: Vec3| {
        for face in [1.0f32, -1.0] {
            let first = m.vertices.len() as u32;
            for &(p, tone, shade) in points {
                m.vertices.push(Vertex {
                    position: p.into(),
                    normal: (normal * face.max(0.6)).normalize().into(),
                    uv: [0.5, 0.5],
                    color: [shade * tone[0], shade * tone[1], shade * tone[2], 1.0],
                    tangent: [0.0; 4],
                });
            }
            for i in 1..points.len() as u32 - 1 {
                if face > 0.0 {
                    m.indices.extend([first, first + i, first + i + 1]);
                } else {
                    m.indices.extend([first, first + i + 1, first + i]);
                }
            }
        }
    };
    for b in 0..STEMS {
        let yaw = b as f32 * 2.4 + 0.7;
        let (sn, cs) = yaw.sin_cos();
        let out = Vec3::new(cs, 0.0, sn);
        let side = Vec3::new(-sn, 0.0, cs);
        let root = out * (0.22 * ((b as f32 + 0.5) / STEMS as f32).sqrt());
        let tall = 0.36 + 0.06 * (b % 4) as f32;
        let tip = root + out * 0.07 + Vec3::Y * tall;
        let up = (Vec3::Y * 2.0 + out).normalize();
        fan(
            &[
                (tip, leaf, 0.9),
                (root - side * 0.012, leaf, 0.45),
                (root + side * 0.012, leaf, 0.45),
            ],
            up,
        );
        let tone = 0.8 + 0.1 * (b % 3) as f32;
        if spike {
            let (low, high) = (root.lerp(tip, 0.45), tip + Vec3::Y * 0.06);
            let waist = low.lerp(high, 0.4);
            for across in [side, out] {
                fan(
                    &[
                        (low, petal, 0.6 * tone),
                        (waist + across * 0.05, petal, tone),
                        (high, petal, 1.1 * tone),
                        (waist - across * 0.05, petal, tone),
                    ],
                    up,
                );
            }
        } else {
            let mut head = vec![(tip, [1.0, 0.72, 0.1], 0.9)];
            for k in 0..=6 {
                let a = k as f32 * std::f32::consts::TAU / 6.0;
                head.push((
                    tip + (side * a.cos() + out * a.sin()) * 0.07 + Vec3::Y * 0.015,
                    petal,
                    tone,
                ));
            }
            fan(&head, Vec3::Y);
        }
    }
    m
}

/// The weights of `terrain-layers`' four extra layers at world `p` (xz),
/// their sum at most 1: the path from behind the near camera to the gate
/// (2.4 m wide), the ruin's floor round the gate, and drifts of heather
/// and of gold flowers over the meadow within 150 m of the gate, none
/// within 5 m of the path.
fn layer_paint(p: Vec2) -> [f32; 4] {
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
    [mud, clay, heather, gold]
}

/// `terrain-layers`: a terrain's eight layers (`MAX_TERRAIN_LAYERS`), the
/// last four on the control map's second page (two 2048² pages), each
/// blended into the grass by the terrain's height blend, and plants
/// scattered on two of them that cast no shadow (`ScatterDraw.cast_shadows`
/// false). The island's meadow from 7 m up behind the near camera: its four
/// layers, and four more painted ([`layer_paint`]) where the first page
/// then gives the grass nothing: a mud path to the gate and the clay floor
/// of the ruin (the island's rock and sand, tinted), heather and gold
/// flowers in drifts (their ground [`flowers`], the plants
/// [`flower_clump`]s scattered on the two layers, unshadowed, beside the
/// boulders' and the gate's shadows).
pub fn layers(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_view(View::Near);
    let heather = flowers(&mut scene, [150.0, 72.0, 176.0], 201);
    let gold = flowers(&mut scene, [236.0, 190.0, 44.0], 211);
    let t = &mut scene.world.terrains[0];
    let (grass, rock, sand) = (t.layers[0], t.layers[1], t.layers[2]);
    for (albedo, tint, tile) in [
        (rock.albedo, [0.86, 0.72, 0.6], 5.0),
        (sand.albedo, [0.66, 0.5, 0.4], 5.0),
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
        (6, [0.42, 0.12, 0.52], true, 31),
        (7, [0.95, 0.66, 0.05], false, 37),
    ] {
        let mesh = scene.add_mesh(flower_clump(petal, spike));
        scene.world.scatters.push(ScatterDraw {
            id: 0,
            terrain: 0,
            mesh,
            material: bloom,
            lod_materials: [None; 2],
            instances: None,
            scatter: TerrainScatter {
                layer,
                density: 7.0,
                distance: 120.0,
                fade: 0.3,
                scale: [0.8, 1.4],
                align: 0.2,
                seed,
                sway: 0.7,
                ..Default::default()
            },
            cast_shadows: false,
            impostor: None,
            impostor_distance: 0.0,
            with: None,
            lods: [None; 2],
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
    // Both pages at 2048 texels (1 m): the first resampled from the
    // island's, its weights scaled down under the second's by as much as
    // those take.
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
                    rgba[page + at + i] = (w * 255.0).round() as u8;
                    keep -= w;
                }
            }
            for k in 0..4 {
                rgba[at + k] = (c[k] * keep.max(0.0) * 255.0).round() as u8;
            }
        }
    }
    data.control = Some(TerrainControl {
        width: m,
        height: m,
        rgba: Arc::from(rgba),
    });
    assert!(scene.set_terrain(handle, data));
    g.scene = scene;
    Ok(())
}
