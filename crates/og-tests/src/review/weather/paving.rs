//! `weather-paving`: flat grounds with AO maps in the rain at night under lit
//! signs, and the same grounds as physical materials (`@physical`), as
//! scattered copies (`@scattered`), drying (`@drying`), and under snow and
//! dust (`@snow`, `@dust`).

use crate::registry::GfxScene;
use crate::stage::mesh::{glow, matte, put};
use crate::stage::textures::{hash2, texture, tiling_fbm};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    ColorSpace, InstanceSet, LightDesc, LightKind, RenderScene, ScatterDraw, ScatterInstances,
    StandardMaterial, SurfaceWeather, TerrainScatter, shapes,
};
use og_render_data::instances::Instance;

/// What the grounds are drawn as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Standard,
    Physical,
    Scattered,
}

/// A ground's relief: its height and its AO (0 to 1) at (u, v).
type Relief = fn(f32, f32) -> (f32, f32);

/// Asphalt: a fine aggregate, open to the sky nearly everywhere.
fn asphalt(u: f32, v: f32) -> (f32, f32) {
    let h = tiling_fbm(u, v, 96, 11);
    (h, 0.93 + 0.07 * (h * 2.0).min(1.0))
}

/// How far inside its stone (u, v) lies (in courses, 0 in the joint), of
/// stones laid `across` a repeat in `courses` running courses, with joints
/// `joint` wide, and the stone's own number.
fn laid(u: f32, v: f32, courses: i32, across: i32, joint: f32) -> (f32, f32) {
    let y = v * courses as f32;
    let row = y.floor() as i32;
    let x = u * across as f32 + 0.5 * (row & 1) as f32;
    let at = Vec2::new(x.fract(), y.fract());
    let wide = courses as f32 / across as f32;
    let edge = ((0.5 - (at.x - 0.5).abs()) * wide).min(0.5 - (at.y - 0.5).abs());
    let id = hash2((x.floor() as i32).rem_euclid(across), row, 5);
    ((edge - 0.5 * joint).max(0.0), id)
}

/// Sawn paving: level slabs 40 cm wide with 8 mm joints.
fn slabs(u: f32, v: f32) -> (f32, f32) {
    let (inside, _) = laid(u, v, 4, 2, 0.02);
    let top = (inside / 0.01).min(1.0);
    let grain = 0.03 * tiling_fbm(u, v, 128, 23);
    (top * (0.97 + grain), 0.55 + 0.42 * top + grain)
}

/// Setts: domed stones 20 cm wide standing out of wide joints.
fn setts(u: f32, v: f32) -> (f32, f32) {
    let (inside, id) = laid(u, v, 8, 6, 0.12);
    let dome = 1.0 - (1.0 - (inside / 0.3).min(1.0)).powi(3);
    let grain = tiling_fbm(u, v, 64, 31) - 0.5;
    let height = dome * (0.85 + 0.15 * id) + 0.08 * grain;
    (height, 0.3 + 0.62 * dome + 0.06 * grain)
}

/// A ground of `relief`, `depth` metres deep over a 1.6 m repeat.
fn ground(
    scene: &mut RenderScene,
    relief: Relief,
    color: [f32; 3],
    depth: f32,
    drawn: Drawn,
) -> StandardMaterial {
    const TEXELS: u32 = 512;
    let map = texture(TEXELS, ColorSpace::Srgb, |u, v| {
        let tone = 0.55 + 0.45 * relief(u, v).0 + 0.3 * (tiling_fbm(u, v, 48, 7) - 0.5);
        color.map(|c| c * tone)
    });
    let ao = texture(TEXELS, ColorSpace::Linear, |u, v| [relief(u, v).1; 3]);
    let normal = texture(TEXELS, ColorSpace::Linear, |u, v| {
        let e = 1.0 / TEXELS as f32;
        let slope = depth / (2.0 * e * 1.6);
        let dx = (relief(u + e, v).0 - relief(u - e, v).0) * slope;
        let dy = (relief(u, v + e).0 - relief(u, v - e).0) * slope;
        let n = Vec3::new(-dx, dy, 1.0).normalize() * 0.5 + 0.5;
        n.to_array()
    });
    StandardMaterial {
        map: scene.add_texture(map).slot(),
        aoMap: scene.add_texture(ao).slot(),
        normalMap: scene.add_texture(normal).slot(),
        roughness: 0.85,
        // Any lobe of the physical material draws it as one.
        ior: if drawn == Drawn::Physical { 1.49 } else { 1.5 },
        ..Default::default()
    }
}

/// Asphalt, sawn slabs and setts side by side, `drawn`, before three signs.
fn way(drawn: Drawn) -> RenderScene {
    let mut scene = RenderScene::new();
    crate::stage::light::night(&mut scene);
    let tile = shapes::plane(4.0, 2.5);
    let grounds: [(Relief, [f32; 3], f32); 3] = [
        (asphalt, [0.3, 0.3, 0.31], 0.002),
        (slabs, [0.55, 0.54, 0.52], 0.006),
        (setts, [0.46, 0.44, 0.42], 0.02),
    ];
    for (k, (relief, color, depth)) in grounds.into_iter().enumerate() {
        let material = ground(&mut scene, relief, color, depth, drawn);
        let mesh = scene.add_mesh(tile.clone());
        let material = scene.add_standard_material(material);
        let at =
            [0, 1, 2, 3].map(|row| Vec3::new(4.0 * k as f32 - 4.0, 0.0, 2.0 - 4.0 * row as f32));
        if drawn != Drawn::Scattered {
            for p in at {
                scene.add_instance(mesh, material, Mat4::from_translation(p));
            }
            continue;
        }
        let instances = at.map(|p| Instance::new(p, Quat::IDENTITY, Vec3::ONE, 0, 0));
        scene.world.instance_sets.insert(
            k,
            InstanceSet {
                origin: [0.0; 3],
                instances: instances.to_vec(),
            }
            .into(),
        );
        scene.world.scatters.push(ScatterDraw {
            id: k as u64,
            terrain: 0,
            mesh,
            material,
            scatter: TerrainScatter::default(),
            impostor: None,
            with: None,
            lods: Default::default(),
            lod_materials: Default::default(),
            instances: Some(ScatterInstances {
                set: k,
                kind: 0,
                transform: Mat4::IDENTITY,
            }),
        });
    }
    // The wall across the end, and a lit sign over each ground.
    let wall = Mat4::from_translation(Vec3::new(0.0, 3.0, -12.3));
    let plaster = matte(Vec3::splat(0.12), 0.9);
    put(
        &mut scene,
        shapes::cuboid(Vec3::new(14.0, 6.0, 0.4)),
        plaster,
        wall,
    );
    for (k, color) in [
        Vec3::new(1.0, 0.1, 0.35),
        Vec3::new(0.1, 0.75, 1.0),
        Vec3::new(1.0, 0.55, 0.12),
    ]
    .into_iter()
    .enumerate()
    {
        let at = Vec3::new(4.0 * k as f32 - 4.0, 2.3, -12.0);
        let mut lit = glow(color, 6.0);
        lit.weathering = 0.0;
        let sign = shapes::cuboid(Vec3::new(2.2, 0.9, 0.15));
        put(&mut scene, sign, lit, Mat4::from_translation(at));
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: at + Vec3::Z * 0.6,
            color,
            intensity: 14.0,
            range: 18.0,
            ..Default::default()
        });
    }
    scene.frame.camera = og_render::Camera {
        position: Vec3::new(0.0, 1.7, 5.6),
        target: Vec3::new(0.0, 0.3, -6.0),
        ..Default::default()
    };
    scene
}

fn rained(g: &mut GfxScene, drawn: Drawn) -> Result<(), String> {
    let mut scene = way(drawn);
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        wetness: 1.0,
        puddles: 0.3,
        ..SurfaceWeather::default()
    });
    crate::stage::sky::add_weather(
        &mut scene,
        og_render::WeatherKind::Rain,
        1.0,
        Vec3::ZERO,
        18.0,
    );
    g.scene = scene;
    g.frames = crate::stage::sky::WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}

/// `weather-paving`: a night's rain on asphalt, sawn slabs and domed setts,
/// each with an AO map, under three lit signs. A film of water lies over
/// the whole of the asphalt and the slabs, so each sign is drawn out down
/// them, a little broken at the slabs' joints; the setts' crowns stand out
/// of theirs, wet but dull between glossy low edges.
pub(super) fn rain(g: &mut GfxScene) -> Result<(), String> {
    rained(g, Drawn::Standard)
}

pub(super) fn physical(g: &mut GfxScene) -> Result<(), String> {
    rained(g, Drawn::Physical)
}

pub(super) fn scattered(g: &mut GfxScene) -> Result<(), String> {
    rained(g, Drawn::Scattered)
}

/// The grounds by day under `weather`, none falling.
fn lying(g: &mut GfxScene, weather: SurfaceWeather) -> Result<(), String> {
    let mut scene = way(Drawn::Standard);
    crate::stage::light::afternoon(&mut scene);
    scene.atmosphere.surface_weather = Some(weather);
    g.scene = scene;
    g.frames = crate::SSR_FRAMES;
    Ok(())
}

/// `@drying`: after the rain, the joints dark longest.
pub(super) fn drying(g: &mut GfxScene) -> Result<(), String> {
    lying(
        g,
        SurfaceWeather {
            wetness: 0.45,
            puddles: 0.3,
            ..Default::default()
        },
    )
}

/// `@snow`: a thin fall, the joints filled first.
pub(super) fn snow(g: &mut GfxScene) -> Result<(), String> {
    lying(
        g,
        SurfaceWeather {
            snow: 0.4,
            ..Default::default()
        },
    )
}

/// `@dust`: blown sand, the joints filled first.
pub(super) fn dust(g: &mut GfxScene) -> Result<(), String> {
    lying(
        g,
        SurfaceWeather {
            dust: 0.5,
            ..Default::default()
        },
    )
}
