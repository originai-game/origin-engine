//! A terrain layer's displacement close up (`TerrainLayer.displacement`,
//! `cell_variation`): `terrain-displaced`, with `@rain`.

use super::island::camera_at;
use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::fair_sky;
use crate::stage::textures::texture;
use crate::stage::textures::{hash2, noise2, tiling_fbm};
use glam::{Vec2, Vec3};
use og_render::{
    ColorSpace, DirectionalLight, RenderScene, SurfaceWeather, Terrain, TerrainData, TerrainLayer,
};
use std::sync::{Arc, OnceLock};

const DISPLACED_CREST: f32 = -12.0;
const DISPLACED_FALL: f32 = 0.04;
/// The setts' displacement in `terrain-displaced` (m).
const DISPLACED_RELIEF: f32 = 0.1;

/// The ground's height in `terrain-displaced` at z.
fn displaced_height(z: f32) -> f32 {
    -DISPLACED_FALL * (z - DISPLACED_CREST) * (z - DISPLACED_CREST)
}

/// `terrain-displaced`'s setts: metres per repeat of the texture, courses
/// per repeat (20 cm each), stones per course (25 cm), texels a side (a
/// millimetre each, so an arris and a pick's pit are drawn), and in
/// courses (2 cm each): the joint's width, the arris's chamfer and the
/// stone's wall (a texel: the side stands vertical).
const COBBLE_TILE: f32 = 1.0;
const COBBLE_COURSES: i32 = 5;
const COBBLE_PER_COURSE: i32 = 4;
const COBBLE_TEXELS: u32 = 1024;
const COBBLE_JOINT: f32 = 0.1;
const COBBLE_ARRIS: f32 = 0.025;
const COBBLE_WALL: f32 = 0.005;
/// The heights (0 to 1 of the displacement) of the mortar's fill, the
/// lowest and highest stone's top, and how far the arris's chamfer drops
/// below a top (45° over `COBBLE_ARRIS`: 5 mm of 10 cm).
const COBBLE_MORTAR: f32 = 0.3;
const COBBLE_TOP: [f32; 2] = [0.55, 0.75];
const COBBLE_CHAMFER: f32 = 0.05;

/// A point of the sett texture: its height (the mortar's fill in the
/// joints, each stone flat on top at its own height and tilt, pitted by
/// the dressing pick, its arris chamfered over a vertical side), how
/// much of it is stone, how deep a pit it lies in (0 to 1) and its
/// stone's id (0 to 1).
#[derive(Clone, Copy)]
struct Cobble {
    height: f32,
    stone: f32,
    pit: f32,
    id: f32,
}

/// The setts at texture coordinates (u, v), repeating: dressed stones
/// laid in courses along u, each course's joints moved along by its own
/// hash (so they never line up course to course) and each joint by a
/// little more, each stone a rounded rectangle (its signed distance,
/// Quílez's 2D box with rounded corners) whose edges a little noise
/// breaks, as hand-dressed edges are. A dressed sett's top is flat and
/// worked with a pick: pits a millimetre or two deep and 2 to 5 mm across
/// over a fine grain; its arris is a narrow chamfer that catches the light
/// over a near-vertical side, and the pits chip it here and there.
fn cobble(u: f32, v: f32) -> Cobble {
    let (n, k) = (COBBLE_COURSES, COBBLE_PER_COURSE);
    // Course units: a course is 1 tall; along it, k stones fill n units.
    let (x, y) = (u * n as f32, v * n as f32);
    let row = (y.floor() as i32).rem_euclid(n);
    let span = n as f32 / k as f32;
    let shift = hash2(row, 0, 91) * span;
    // The joints of this course, each moved by up to a fifth of a stone.
    let joint = |j: i32| {
        let w = j.rem_euclid(k);
        let wrap = (j - w) / k;
        (w as f32 + 0.4 * (hash2(row, w, 93) - 0.5)) * span + shift + (wrap * n) as f32
    };
    let mut j = ((x - shift) / span).floor() as i32 - 1;
    while joint(j + 1) <= x {
        j += 1;
    }
    while joint(j) > x {
        j -= 1;
    }
    let (x0, x1) = (joint(j), joint(j + 1));
    let stone_key = j.rem_euclid(k);
    let id = hash2(row, stone_key, 79);
    // The stone's rounded rectangle, the joint's half taken off each side.
    let centre = Vec2::new((x0 + x1) * 0.5, y.floor() + 0.5);
    let half = Vec2::new((x1 - x0) * 0.5, 0.5) - COBBLE_JOINT * 0.5;
    let r = 0.12;
    let q = (Vec2::new(x, y) - centre).abs() - half + r;
    let rough = 0.02 * (tiling_fbm(u, v, 32, 95) - 0.5);
    let d = q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - r + rough;
    let inside = (-d).max(0.0);
    let tilt = Vec2::new(hash2(row, stone_key, 97), hash2(row, stone_key, 99)) - 0.5;
    let lean = 0.08 * tilt.dot((Vec2::new(x, y) - centre) / half.max(Vec2::splat(0.1)));
    let top = COBBLE_TOP[0] + (COBBLE_TOP[1] - COBBLE_TOP[0]) * id + lean;
    // The pick's pits: one possible pit per 6 mm cell (0.03 courses), each
    // at its own place and size, about one in seven struck (a third read as
    // pumice).
    let pit_cell = 0.03;
    let (px, py) = (x / pit_cell, y / pit_cell);
    let mut pit: f32 = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (px.floor() as i32 + dx, py.floor() as i32 + dy);
            // (The cells wrap with the texture: n / pit_cell cells a repeat.)
            let period = (n as f32 / pit_cell).round() as i32;
            let (wx, wy) = (cx.rem_euclid(period), cy.rem_euclid(period));
            if hash2(wx, wy, 211) > 0.15 {
                continue;
            }
            let at = Vec2::new(
                cx as f32 + hash2(wx, wy, 223),
                cy as f32 + hash2(wx, wy, 227),
            );
            let radius = 0.15 + 0.2 * hash2(wx, wy, 229);
            let t = (Vec2::new(px, py) - at).length() / radius;
            if t < 1.0 {
                pit = pit.max((1.0 - t * t) * (0.5 + 0.5 * hash2(wx, wy, 233)));
            }
        }
    }
    // A fine grain over the worked face (a few tenths of a millimetre).
    let grain = tiling_fbm(u, v, 160, 241) - 0.5;
    // Flat on top, the arris a 45° chamfer (rounded a little where it meets
    // the top) over a side that stands vertical down to the mortar.
    let t = (inside / COBBLE_ARRIS).min(1.0);
    let chamfer = COBBLE_CHAMFER * (1.0 - t) * (1.0 - t * 0.35);
    let face = top - chamfer - 0.014 * pit + 0.006 * grain;
    // The mortar: a sandy fill lying a little higher against each stone.
    let edge = (COBBLE_JOINT * 0.5 - d.max(0.0)).max(0.0) / (COBBLE_JOINT * 0.5);
    let mortar = COBBLE_MORTAR - 0.03 * edge + 0.01 * (tiling_fbm(u, v, 96, 251) - 0.5);
    let wall = (inside / COBBLE_WALL).min(1.0);
    Cobble {
        height: mortar + (face - mortar) * wall,
        stone: wall,
        pit,
        id,
    }
}

/// `cobble` at every texel of the texture, row by row (made once).
fn cobbles() -> &'static [Cobble] {
    static GRID: OnceLock<Vec<Cobble>> = OnceLock::new();
    GRID.get_or_init(|| {
        let n = COBBLE_TEXELS;
        (0..n * n)
            .map(|i| {
                let (x, y) = (i % n, i / n);
                cobble((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32)
            })
            .collect()
    })
}

/// The sett texture's texel at (u, v) (texel centres, wrapping).
fn cobble_at(u: f32, v: f32) -> Cobble {
    let n = COBBLE_TEXELS as i32;
    let x = ((u * n as f32).floor() as i32).rem_euclid(n);
    let y = ((v * n as f32).floor() as i32).rem_euclid(n);
    cobbles()[(y * n + x) as usize]
}

/// A 128 m terrain sampled every 50 cm, a gentle crest running along x at
/// z -12 (the ground falls away from it on both sides), one layer of
/// dressed setts 25 × 20 cm laid in courses with mortar joints (`cobble`):
/// its albedo, its height in the albedo's alpha, [`DISPLACED_RELIEF`]
/// metres of it, and the normal map of that relief, each stone its own
/// tone (`cell_variation`); the old paved way's set on and past the crest.
fn displaced_way() -> RenderScene {
    let displacement = DISPLACED_RELIEF;
    let mut scene = RenderScene::new();
    let (n, size) = (257u32, 128.0f32);
    let cell = size / (n - 1) as f32;
    let mut heights = Vec::with_capacity((n * n) as usize);
    for r in 0..n {
        let z = r as f32 * cell - size * 0.5;
        for _ in 0..n {
            heights.push(displaced_height(z));
        }
    }
    let handle = scene.add_terrain(TerrainData {
        size: Vec2::splat(size),
        columns: n,
        rows: n,
        heights: Arc::from(heights),
        control: None,
        holes: None,
        halo: None,
        start: [0, 0],
    });
    let albedo = scene.add_texture(texture(COBBLE_TEXELS, ColorSpace::Srgb, |u, v| {
        let c = cobble_at(u, v);
        // Each stone its own granite, grey to warm grey, speckled as granite
        // is at a millimetre (dark mica, pale quartz and feldspar), not
        // clouded; the pits hold a little grime. The mortar a sandy grey.
        let tone = [
            Vec3::new(0.29, 0.26, 0.23),
            Vec3::new(0.24, 0.235, 0.23),
            Vec3::new(0.31, 0.27, 0.235),
            Vec3::new(0.26, 0.24, 0.22),
            Vec3::new(0.21, 0.21, 0.215),
        ][(c.id * 5.0) as usize % 5];
        let n = COBBLE_TEXELS as f32;
        let fleck = noise2(u * n * 0.6, v * n * 0.6, 263);
        let speck = if fleck < 0.18 {
            0.55
        } else if fleck > 0.8 {
            1.35
        } else {
            0.92 + 0.16 * noise2(u * n * 0.25, v * n * 0.25, 269)
        };
        let worn = 0.95 + 0.1 * tiling_fbm(u, v, 8, 271);
        let stone = tone * speck * worn * (1.0 - 0.2 * c.pit);
        let sand = 0.85 + 0.3 * noise2(u * n * 0.4, v * n * 0.4, 277);
        let joint = Vec3::new(0.13, 0.115, 0.095) * sand;
        let col = joint.lerp(stone, c.stone);
        let srgb = |x: f32| (x.max(0.0).powf(1.0 / 2.2) * 255.0).min(255.0) as u8;
        [
            srgb(col.x),
            srgb(col.y),
            srgb(col.z),
            (c.height.clamp(0.0, 1.0) * 255.0) as u8,
        ]
    }));
    // The same relief as the height in alpha, for `displacement` metres of
    // it, differenced over a texel; its alpha the stone's id (the joint's
    // the stone it runs beside), for the layer's `cell_variation`.
    let normal = scene.add_texture(texture(COBBLE_TEXELS, ColorSpace::Linear, |u, v| {
        let e = 1.0 / COBBLE_TEXELS as f32;
        let per_metre = displacement / (2.0 * e * COBBLE_TILE);
        let dx = (cobble_at(u + e, v).height - cobble_at(u - e, v).height) * per_metre;
        let dy = (cobble_at(u, v + e).height - cobble_at(u, v - e).height) * per_metre;
        let n = Vec3::new(-dx, -dy, 1.0).normalize();
        [
            ((n.x * 0.5 + 0.5) * 255.0) as u8,
            ((n.y * 0.5 + 0.5) * 255.0) as u8,
            ((n.z * 0.5 + 0.5) * 255.0) as u8,
            (cobble_at(u, v).id * 255.0) as u8,
        ]
    }));
    scene.world.terrains.push(Terrain {
        layers: vec![TerrainLayer {
            albedo: Some(albedo),
            normal: Some(normal),
            color: Vec3::ONE,
            roughness: 0.85,
            tile: COBBLE_TILE,
            displacement,
            cell_variation: 1.0,
            ..Default::default()
        }],
        ..Terrain::new(handle)
    });
    // A low sun from the side, 20° up: the setts throw their shadows
    // towards the camera's right.
    scene.lighting.light = DirectionalLight {
        direction_to_light: Vec3::new(-0.9, 0.35, 0.25),
        max_shadow_distance: 60.0,
        ..Default::default()
    };

    // The crest as a place: an old paved way over a hill in the morning,
    // the stumps and columns of a colonnade either side of it on the crest,
    // and past the crest (the ground falls away at once) the top of a
    // watchtower, the tips of pines and far hills. The setts before the
    // camera and the skyline they make are left clear: nothing stands or
    // throws its shadow there.
    let ground = |x: f32, z: f32| Vec3::new(x, displaced_height(z), z);
    let broken = kit::prop(&mut scene, "column_broken");
    let column = kit::prop(&mut scene, "column");
    let crest = DISPLACED_CREST;
    for (x, dz, height, standing) in [
        (-2.7f32, 0.6f32, 1.25f32, false),
        (3.0, 0.2, 1.0, false),
        (-6.4, -0.9, 3.3, true),
        (7.2, -1.4, 3.3, true),
        (-11.5, -2.2, 1.6, false),
        (12.4, -2.6, 3.3, true),
    ] {
        let prop = if standing { &column } else { &broken };
        prop.place(
            &mut scene,
            ground(x, crest + dz) - Vec3::Y * 0.05,
            x,
            height,
        );
    }
    let boulder = kit::boulder(&mut scene);
    boulder.place(
        &mut scene,
        ground(-4.6, crest - 2.4) - Vec3::Y * 0.2,
        1.3,
        0.9,
    );
    boulder.place(
        &mut scene,
        ground(5.3, crest - 3.4) - Vec3::Y * 0.2,
        4.1,
        0.7,
    );
    // Past the crest: what stands tall enough shows its top over it.
    let tower = kit::prop(&mut scene, "watchtower");
    tower.place(
        &mut scene,
        ground(4.5, crest - 16.0) - Vec3::Y * 0.5,
        0.6,
        18.0,
    );
    let pine = kit::prop(&mut scene, "pine");
    for k in 0..34 {
        let h = |i: i32| hash2(k, i, 0xd15b);
        let x = -40.0 + 80.0 * h(0);
        let z = crest - 9.0 - 12.0 * h(1);
        // The way's own line stays open to the hills.
        if x > -5.0 && x < 10.0 {
            continue;
        }
        pine.place(
            &mut scene,
            ground(x, z) - Vec3::Y * 0.3,
            6.3 * h(2),
            8.0 + 6.0 * h(3),
        );
    }
    kit::hills(&mut scene, None);
    fair_sky(&mut scene, 7.37);
    scene
}

/// `terrain-displaced`: a terrain layer's displacement
/// (`TerrainLayer.displacement`, the albedo's alpha as height) close up,
/// with `cell_variation`. The paved way seen from 4 m before its crest,
/// 30 cm over the ground (34 cm under the crest), under a low sun from the
/// side: the crest is the skyline, and the skyline and the ground near it
/// carry the setts' relief and their shadows.
pub fn displaced(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = displaced_way();
    let eye_z = DISPLACED_CREST + 4.0;
    scene.frame.camera = camera_at(
        Vec3::new(0.0, displaced_height(eye_z) + 0.3, eye_z),
        Vec3::new(
            0.0,
            displaced_height(DISPLACED_CREST) - 0.2,
            DISPLACED_CREST,
        ),
    );
    g.scene = scene;
    Ok(())
}

/// `terrain-displaced@rain`: the weather's surface layer on a terrain
/// (`SurfaceWeather` through the terrain's shading) under the world's rain,
/// which fills the view over
/// [`WEATHER_FRAMES`](crate::stage::sky::WEATHER_FRAMES). On the level
/// crest looking along the way (water stands only where the ground is
/// level; on the rise it runs off): the mortar joints, the layer's low
/// relief, fill with water first and mirror the sky and the colonnade
/// between the stones, whose tops stay dark and wet under the running
/// film, the drops splashing on them.
pub fn rain(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        wetness: 1.0,
        puddles: 0.55,
        puddle_size: 1.5,
        ..SurfaceWeather::default()
    });
    let camera = &mut scene.frame.camera;
    camera.position = Vec3::new(0.3, displaced_height(-9.6) + 1.6, -9.6);
    camera.target = Vec3::new(-0.2, displaced_height(-12.6) - 0.5, -12.6);
    crate::stage::sky::add_weather(scene, og_render::WeatherKind::Rain, 1.0, Vec3::ZERO, 18.0);
    g.frames = crate::stage::sky::WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}
