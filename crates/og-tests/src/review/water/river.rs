//! Running water: og.Water with og.River (`RiverForm`: an `og_env::river`
//! course drawn as a ribbon, its flow derived from the course: slowing to
//! its banks, a fall where it drops steeper than 45°, a pool under it)
//! down a valley over a fall into a gorge (`water-river`), its current
//! seen from over a bend (`@flow`) and its fall from the pool (`@fall`).
//!
//! The body is og-runtime's for og.Water and og.River at their defaults
//! ([`super::forms`]: the river medium, foam 1, caustics 1, mist 1) but
//! for the course (og.River.path, with its width 7 m and speed 1.8 m/s):
//! the form itself, which the valley is cut round.

use super::forms;
use crate::registry::GfxScene;
use crate::stage::light::physical_light;
use glam::{Vec2, Vec3};
use og_render::{Camera, PhysicalAtmosphere};

/// `water-river`'s course: down an upland valley at 4 m, over a rock
/// ledge in a 4 m fall into a gorge, then meandering on across the lower
/// valley (frame xz and the water's level).
const RIVER_COURSE: [Vec3; 14] = [
    Vec3::new(-90.0, 4.0, -80.0),
    Vec3::new(-62.0, 4.0, -58.0),
    Vec3::new(-44.0, 4.0, -52.0),
    Vec3::new(-28.0, 4.0, -38.0),
    Vec3::new(-16.0, 4.0, -24.0),
    Vec3::new(-6.0, 4.0, -15.0),
    Vec3::new(-5.0, 0.0, -13.6),
    Vec3::new(2.0, 0.0, -7.0),
    Vec3::new(8.0, 0.0, 3.0),
    Vec3::new(8.0, 0.0, 14.0),
    Vec3::new(16.0, 0.0, 26.0),
    Vec3::new(34.0, 0.0, 34.0),
    Vec3::new(60.0, 0.0, 38.0),
    Vec3::new(110.0, 0.0, 44.0),
];
const RIVER_WIDTH: f32 = 7.0;
const RIVER_SPEED: f32 = 1.8;

/// The fall's foot, where the pool is scoured deepest (frame xz).
const RIVER_FOOT: Vec2 = Vec2::new(-3.5, -12.0);

/// `water-river`'s valley: the land's height at frame point `p` (xz).
/// `wide` is the course run on 300 m past either end, 800 m wide, so every
/// point has a nearest place on it.
/// The channel's bed lies 1.4 m under the water mid-stream, rising to banks
/// half a metre over it; the pool below the fall is scoured 1.6 m deeper.
/// Away from the river the land is the upland's (4 m) above the fall and
/// for 40 m below it, easing down to the lower valley's after: the river
/// cuts its own gorge below the ledge, its walls steep near the fall and
/// opening downstream, and the valley's sides rise to hills 40 m and more
/// up some hundreds of metres out. Where it falls the river cuts through
/// a band of rock standing over the upland, its walls sheer and up to 6 m
/// tall about the fall.
fn river_height(wide: &og_env::river::River, p: Vec2) -> f32 {
    use crate::stage::textures::{noise2, smooth};
    let Some(at) = wide.at(p) else {
        return 0.0;
    };
    let d = at.across.abs() * wide.widths()[0] * 0.5;
    let half = RIVER_WIDTH * 0.5;
    // How far below the fall's lip, along the fall's own direction: a
    // plane across the valley. The course's `along` jumps where the nearest
    // place on it does (inside every bend, out to the wide course's 400 m),
    // and each jump drew a straight crease or cliff across the land.
    let (lip, foot) = (RIVER_COURSE[5], RIVER_COURSE[6]);
    let down = Vec2::new(foot.x - lip.x, foot.z - lip.z).normalize();
    let below = (p - Vec2::new(lip.x, lip.z)).dot(down);
    // 1 at the fall's lip and above, 0 from 40 m below it.
    let gorge = 1.0 - smooth(0.0, 40.0, below);
    let upland = 4.0 * gorge;
    // The bed rises through the water's level some 0.85 m inside the
    // ribbon's edge and on to 0.5 m over it: the water ends where it meets
    // its banks. Rising later (the ribbon's edge 0.8 m over the ground),
    // every edge of the river was the ribbon's own straight cut, its sheet
    // standing in the air over the grass.
    let rise = smooth(half - 2.5, half, d);
    let scour = 1.6 * (-(p - RIVER_FOOT).length_squared() / 25.0).exp();
    let channel = at.level - 1.4 + 1.9 * rise - scour;
    let hills = 2.5 * (noise2(p.x / 60.0 + 3.0, p.y / 60.0 + 7.0, 0x91) - 0.5)
        + 6.0 * (noise2(p.x / 180.0, p.y / 180.0, 0x92) - 0.5);
    let side = smooth(20.0, 120.0, d);
    // The band of rock the river cuts through at the fall: 6 m over the
    // upland at its crest, just above the lip, across some 50 m of
    // the valley (an outcrop, not a step across it).
    let raw = 6.0 * (-((below + 3.0) / 12.0).powi(2)).exp() * (1.0 - smooth(25.0, 60.0, d));
    // Bedded rock: the outcrop's flanks climb in strata some 2 m high,
    // each a steep riser (rock) under a near-level tread (turf), their
    // edges wandering. A smooth hump of rock had one even 35° flank, too
    // steep for the drawn relief (none past some 45°) and, under a flat
    // rock texture, one broad slab of dirt.
    let strata = 2.0;
    let q = raw * (1.0 + 0.25 * (noise2(p.x / 9.0, p.y / 9.0, 0x95) - 0.5)) / strata;
    let k = q.floor();
    let band = ((k + smooth(0.0, 0.4, q - k)) * strata).min(raw + 0.5);
    let land = upland
        + band
        + 0.6
        + hills * smooth(8.0, 40.0, d)
        + 14.0 * side
        + 30.0 * smooth(150.0, 450.0, d);
    // Sheer (the gorge's rock walls) through the band, wide banks after.
    let sheer = raw / 6.0;
    let banks = 2.0 + (1.0 - gorge) * 12.0;
    // A wall's foot wanders back from the water by up to 3.6 m along the
    // gorge and its face climbs some 8 m out from foot to rim: a face 1.2 m
    // across stood on one or two of the field's metre cells, a smooth slab
    // with a straight rim from end to end.
    let wander = 2.4 * (noise2(p.x / 7.0, p.y / 7.0, 0x93) - 0.5)
        + 1.2 * (noise2(p.x / 2.5, p.y / 2.5, 0x94) - 0.5);
    // At the fall the walls close in over the sheet's edges (from just above
    // the lip to its foot): the water pours through a notch in the rock,
    // not across a gap wider than itself.
    let notch = smooth(-2.5, -0.5, below) * (1.0 - smooth(4.0, 7.0, below));
    let foot = half + 2.5 + (wander + 1.8) * sheer;
    let foot = foot + (half - 0.6 + 0.3 * wander - foot) * notch;
    // The banks widen with what they climb (some 2 m out for each metre up,
    // under 35° at their steepest: turf holds); through the band they are
    // its rock walls, a ledge every 3.5 m of their width at most (a ledge
    // narrower than the field's metre cells blurs into one smooth slab).
    let rise_h = (land - channel).max(0.0);
    let gentle = foot + banks.max(2.0 * rise_h);
    let reach = gentle + (foot + 8.0 - gentle) * sheer;
    let t = ((d - foot) / (reach - foot).max(1e-3)).clamp(0.0, 1.0);
    let steps = (rise_h / 1.6).min((reach - foot) / 3.5).round().max(1.0);
    let k = (t * steps).floor();
    let edge = 0.45 + 0.25 * (noise2(p.x / 5.0, p.y / 5.0, 0x96) - 0.5);
    let ledged = ((k + smooth(0.0, edge, t * steps - k)) / steps).min(1.0);
    let m = t * t * (3.0 - 2.0 * t) * (1.0 - sheer) + ledged * sheer;
    channel + (land - channel) * m
}

/// `water-river`: og.River down an upland valley, over a rock ledge in a
/// 4 m fall into a gorge (the renderer draws the curtain where the course
/// drops past 45°, its pool, mist and spray) and on across the lower
/// valley, seen from the lower reach's bank. In the frame: the current
/// turning with its course and slowing to its banks, the fall's curtain in
/// its notch in the rock band, the white water of its pool clearing
/// downstream; the land a 1 km terrain
/// (grass, rock on the ledge and the gorge's walls, stones on the bed)
/// with turf, pines in the meadows and boulders on the banks and in the
/// pool, the mid-morning sun on the fall's face.
pub fn river(g: &mut GfxScene) -> Result<(), String> {
    use crate::stage::textures::hash2;
    use og_render::{Terrain, TerrainData, TerrainLayer};
    use std::sync::Arc;
    let scene = &mut g.scene;
    // The river's own animation runs on the frame's clock: a minute and a
    // half in, at 60 ticks a second.
    scene.frame.tick = 5400;
    scene.frame.tick_rate = 60.0;
    // Mid-morning: the sun in the east, on the fall's face.
    physical_light(scene, 10.0, PhysicalAtmosphere::EARTH);
    scene.lighting.light.cast_shadows = true;
    let course =
        og_env::river::River::new(&RIVER_COURSE, RIVER_WIDTH, RIVER_SPEED).expect("a river");
    let mut long = RIVER_COURSE.to_vec();
    let flat = Vec3::new(1.0, 0.0, 1.0);
    let (a, b) = (RIVER_COURSE[0], RIVER_COURSE[1]);
    long.insert(0, a + (a - b).normalize() * 300.0 * flat);
    let (y, z) = (RIVER_COURSE[13], RIVER_COURSE[12]);
    long.push(y + (y - z).normalize() * 300.0 * flat);
    let wide = og_env::river::River::new(&long, 800.0, 0.0).expect("a course");
    let h = |p: Vec2| river_height(&wide, p);
    // The valley: 1 km square at a metre.
    let (n, size) = (1025u32, 1024.0f32);
    let cell = size / (n - 1) as f32;
    let heights: Vec<f32> = (0..n * n)
        .map(|i| {
            h(Vec2::new(
                -size * 0.5 + (i % n) as f32 * cell,
                -size * 0.5 + (i / n) as f32 * cell,
            ))
        })
        .collect();
    // Grass (red) on the land, stones (blue) on the bed under the water,
    // rock (green) left to its slope rule. Grass all over, the bed grew
    // turf under the river, its blades standing through the water.
    let control: Vec<u8> = heights
        .iter()
        .enumerate()
        .flat_map(|(i, &y)| {
            let p = Vec2::new(
                -size * 0.5 + (i as u32 % n) as f32 * cell,
                -size * 0.5 + (i as u32 / n) as f32 * cell,
            );
            let bed = wide.at(p).map_or(0.0, |at| {
                let d = at.across.abs() * wide.widths()[0] * 0.5;
                crate::stage::textures::smooth(at.level + 0.25, at.level - 0.15, y)
                    * (1.0
                        - crate::stage::textures::smooth(
                            RIVER_WIDTH * 0.5 + 1.0,
                            RIVER_WIDTH * 0.5 + 3.0,
                            d,
                        ))
            });
            let b = (bed * 255.0).round() as u8;
            [255 - b, 255, b, 0]
        })
        .collect();
    let handle = scene.add_terrain(TerrainData {
        size: Vec2::splat(size),
        columns: n,
        rows: n,
        heights: Arc::from(heights),
        control: Some(og_render::TerrainControl {
            width: n,
            height: n,
            rgba: Arc::from(control),
            tracks: false,
        }),
        holes: None,
        halo: None,
        start: [0, 0],
    });
    let (grass, grass_n) = crate::stage::kit::layer_maps(scene, "grass");
    let (rock, rock_n) = crate::stage::kit::layer_maps(scene, "rock");
    let (stone, stone_n) = crate::stage::kit::layer_maps(scene, "stone");
    scene.world.terrains.push(Terrain {
        layers: vec![
            TerrainLayer {
                albedo: Some(grass),
                normal: Some(grass_n),
                color: Vec3::new(0.85, 0.95, 0.7),
                roughness: 0.95,
                tile: 3.0,
                slope: [0.0, 32.0],
                slope_fade: 6.0,
                altitude: [-1.0e6, 1.0e6],
                anti_tiling: 1.0,
                macro_tint: 0.9,
                macro_relief: 0.9,
                height_contrast: 0.4,
                ..Default::default()
            },
            TerrainLayer {
                albedo: Some(rock),
                normal: Some(rock_n),
                // Greyed: weathered stone, not the earth of the banks.
                color: Vec3::new(0.82, 0.84, 0.9),
                roughness: 0.85,
                tile: 5.0,
                // Biplanar from 20° up: the walls are sampled from the
                // side, never smeared down them from above.
                slope: [28.0, 90.0],
                slope_fade: 6.0,
                altitude: [-1.0e6, 1.0e6],
                anti_tiling: 0.5,
                macro_tint: 0.4,
                macro_relief: 0.4,
                ..Default::default()
            },
            TerrainLayer {
                albedo: Some(stone),
                normal: Some(stone_n),
                // The bed's stones, darkened and greened by the water.
                color: Vec3::new(0.62, 0.66, 0.58),
                roughness: 0.6,
                tile: 2.0,
                slope: [0.0, 90.0],
                slope_fade: 6.0,
                altitude: [-1.0e6, 1.0e6],
                anti_tiling: 1.0,
                macro_tint: 0.6,
                macro_relief: 0.6,
                ..Default::default()
            },
        ],
        height_blend: 0.6,
        ..Terrain::new(handle)
    });
    // Turf on the grass: the kit's tufts, 6 a square metre within 60 m.
    let tuft = scene.add_mesh(crate::stage::island::grass_tuft());
    let blades = scene.add_material(og_render::Material {
        base_color: [0.24, 0.42, 0.1, 1.0],
        roughness: 0.85,
        ..Default::default()
    });
    scene.world.scatters.push(og_render::ScatterDraw {
        id: 0,
        terrain: 0,
        mesh: tuft,
        material: blades,
        lod_materials: Default::default(),
        instances: None,
        scatter: crate::stage::island::grass_scatter(),
        impostor: None,
        with: None,
        lods: Default::default(),
    });
    // Pines in the meadows, clear of the banks and of the view of the
    // fall; boulders on the banks, in the pool, at the foot of the gorge's walls
    // and in a ledge across the lip, the water pouring over it.
    // A boulder's foot at the lowest ground under its base (some 0.6 of its
    // height out): its flat base then lies in the ground all round, buried
    // on the uphill side. Seated at the ground under its middle, a boulder on
    // the gorge's walls hung its downhill half out over the slope, a black
    // cave under a straight edge.
    let seat = |p: Vec2, size: f32| {
        let r = 0.6 * size;
        (0..8).fold(h(p), |low, i| {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            low.min(h(p + Vec2::new(a.cos(), a.sin()) * r))
        })
    };
    let pine = crate::stage::kit::prop(scene, "pine");
    let boulder = crate::stage::kit::boulder(scene);
    let (eye, target) = (Vec2::new(26.0, 10.0), Vec2::new(-8.0, -18.0));
    for j in 0..40 {
        for i in 0..40 {
            let n = hash2(i, j, 0x71);
            let p = Vec2::new(-120.0 + i as f32 * 6.0, -140.0 + j as f32 * 6.0)
                + Vec2::new(hash2(i, j, 0x72), hash2(i, j, 0x73)) * 4.0;
            let d = wide.at(p).map_or(f32::MAX, |at| at.across.abs() * 400.0);
            let slope =
                (h(p + Vec2::X) - h(p - Vec2::X)).abs() + (h(p + Vec2::Y) - h(p - Vec2::Y)).abs();
            let t = ((p - eye).dot(target - eye) / (target - eye).length_squared()).clamp(0.0, 1.2);
            let sight = p.distance(eye + (target - eye) * t);
            let y = h(p);
            if d > RIVER_WIDTH * 0.5 + 7.0 && n < 0.3 && slope < 1.0 && sight > 10.0 {
                pine.place(
                    scene,
                    Vec3::new(p.x, y - 0.1, p.y),
                    n * 20.0,
                    8.0 + n * 14.0,
                );
            } else if d > RIVER_WIDTH * 0.5 - 0.5 && d < RIVER_WIDTH * 0.5 + 2.0 && n < 0.18 {
                let size = 1.0 + n * 6.0;
                boulder.place(
                    scene,
                    Vec3::new(p.x, seat(p, size) - 0.3, p.y),
                    n * 30.0,
                    size,
                );
            }
        }
    }
    let lip = Vec2::new(-6.0, -15.0);
    let down = (Vec2::new(-5.0, -13.6) - lip).normalize();
    let across = Vec2::new(-down.y, down.x);
    let yaw = (-down.y).atan2(down.x);
    // The ledge: stones under the lip, their tops just under the reach's
    // surface, the outer ones standing out of it at the banks.
    for k in -2i32..=2 {
        let p = lip - down * 1.0 + across * (k as f32 * 1.8);
        let tall = if k.abs() == 2 { 2.8 } else { 1.7 };
        boulder.place(scene, Vec3::new(p.x, 2.2, p.y), yaw + k as f32, tall);
    }
    // Fallen rock at the foot of the gorge's walls, on the strip of bank
    // between the water and the wall. On the walls themselves (half way up
    // their faces and on their rims) they hung out over the drop, black
    // hollows under them.
    for k in 0..12 {
        let along = -8.0 + (k / 2) as f32 * 3.6;
        // None in the notch, where the wall itself holds the sheet.
        if (-3.0..7.5).contains(&along) {
            continue;
        }
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let out = if (k / 2) % 2 == 0 { 1.2 } else { 1.9 };
        let p = lip + down * along + across * side * (RIVER_WIDTH * 0.5 + out);
        let s = 1.6 + (k % 3) as f32 * 0.5;
        boulder.place(
            scene,
            Vec3::new(p.x, seat(p, s) - s * 0.15, p.y),
            k as f32 * 1.3,
            s,
        );
    }
    for (x, z, s) in [
        (-1.0f32, -11.0f32, 1.6f32),
        (-6.5, -10.5, 2.2),
        (-9.5, -16.0, 2.8),
        (-1.5, -17.0, 2.4),
        (3.5, -5.5, 1.3),
        (1.4, 5.8, 3.4),
        (13.3, 1.5, 3.0),
    ] {
        boulder.place(scene, Vec3::new(x, seat(Vec2::new(x, z), s) - 0.4, z), x, s);
    }
    scene.world.water.push(forms::river(course));
    // From the lower reach's bank, up the gorge to the fall and the reach
    // above it.
    scene.frame.camera = Camera {
        position: Vec3::new(eye.x, 9.0, eye.y),
        target: Vec3::new(target.x, 3.0, target.y),
        far: 3000.0,
        ..Default::default()
    };
    Ok(())
}

/// `water-river@flow`: the lower reach's bend from 12 m over its outer
/// bank: the waves carried along the current and stretched with it, the
/// water slower and calmer towards the banks, the pool's foam drawn out
/// downstream.
pub fn flow(g: &mut GfxScene) -> Result<(), String> {
    g.scene.frame.camera = Camera {
        position: Vec3::new(-4.0, 12.0, 24.0),
        target: Vec3::new(14.0, 0.0, 22.0),
        far: 3000.0,
        ..Default::default()
    };
    Ok(())
}

/// `water-river@fall`: the fall from its pool, 14 m downstream: the curtain
/// pouring over the ledge, white where it has taken in air, the pool
/// churning under it, its mist and spray.
pub fn fall(g: &mut GfxScene) -> Result<(), String> {
    g.scene.frame.camera = Camera {
        position: Vec3::new(6.0, 4.5, -2.0),
        target: Vec3::new(-5.0, 2.0, -14.0),
        far: 3000.0,
        ..Default::default()
    };
    Ok(())
}
