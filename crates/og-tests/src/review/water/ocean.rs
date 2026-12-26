//! The sea: og.Water with og.Sea (`SeaForm`: the clipmap about the camera
//! out to the horizon, displaced by og_env's waves for its `SeaState` and
//! the renderer's finer waves of the same spectrum) under the physical sky,
//! in a breeze (`water-ocean`, with `@noon`, `@sunset`, `@night` and the
//! low water preset `@low`), a gale under rain (`water-ocean-storm`),
//! rolling in on a beach (`water-shore`), over a white slope through clear
//! water (`water-shallows`), and cut by a boat's wake (`water-wake`, with
//! `@lake`).
//!
//! Every body is og-runtime's for og.Water and og.Sea at their defaults
//! ([`super::forms`]: the ocean medium, caustics 1, foam 1, choppiness
//! 0.6, fully developed, no swell) but for what its form needs:
//! - every sea's wind (`SeaState::wind`): what raises it, the subject of
//!   each frame (a 9 m/s breeze, a 6 m/s light breeze at sunset, a 20 m/s
//!   gale, an 8 m/s onshore breeze on the beach, 4 m/s over the shallows,
//!   2.9 m/s under the boat);
//! - `water-shore`'s seabed (`SeaForm::shore`, og.Sea.seabed): the beach
//!   the swell shoals and breaks on;
//! - `water-shallows`' extent (`endless: false`, 200 m): the sea within the
//!   white slope's square, all the scene builds under it;
//! - `water-wake@lake`'s lake (og.Lake, 400 m) and its og.WaterSurface
//!   height field: the form that variant shows.
//!
//! The boat in `water-wake` floats on the sea the frame draws: its height
//! is og_env's for the same `SeaState` (`Ocean::of`), as og.Buoyancy's.

use super::forms::{self, wind_sea};
use crate::registry::GfxScene;
use crate::stage::light::physical_light;
use glam::{DVec2, Mat4, Vec2, Vec3};
use og_render::{
    Camera, PhysicalAtmosphere, QualityPreset, RenderScene, StandardMaterial, WaterBody, WaterForm,
    shapes,
};

/// The sea's tick (a minute and a half in, at 60 a second).
const TICK: u64 = 5400;

/// The sea's clock: [`TICK`] at 60 ticks a second, which its waves run on.
fn clock(scene: &mut RenderScene) {
    scene.frame.tick = TICK;
    scene.frame.tick_rate = 60.0;
}

/// The breeze's wind (m/s, xz): 9 m/s, away from the camera and to the left.
const BREEZE: Vec2 = Vec2::new(-3.0, -8.5);

/// An endless sea under `wind` (its clipmap about the camera, out to the
/// horizon), at the world's zero.
fn sea(wind: Vec2) -> WaterBody {
    forms::sea(wind_sea(wind))
}

/// The gale's wind (m/s, xz): 20 m/s, away from the camera and to the right.
const GALE: Vec2 = Vec2::new(7.0, -18.7);

/// The coast set's rocky islet at `at` (xz; the sea at y = 0): boulders
/// heaped `size` metres across rising out of the water, a watchtower on
/// the top of the heap and pines on its shoulders. `water-shore`,
/// `water-ocean@sunset` and `water-ocean-storm` share it.
fn islet(scene: &mut RenderScene, at: Vec2, size: f32) {
    use crate::stage::kit;
    let foot = |x: f32, y: f32, z: f32| Vec3::new(at.x + x * size, y * size, at.y + z * size);
    let boulder = kit::boulder(scene);
    boulder.place(scene, foot(0.0, -0.2, 0.0), 0.4, size * 0.55);
    for k in 0..7 {
        let a = k as f32 * std::f32::consts::TAU / 7.0 + 0.3;
        let r = 0.3 + 0.08 * ((k * 5 % 3) as f32);
        boulder.place(
            scene,
            foot(a.cos() * r, -0.12, a.sin() * r),
            a * 2.3,
            size * (0.24 + 0.05 * ((k * 3 % 4) as f32)),
        );
    }
    kit::prop(scene, "watchtower").place(scene, foot(0.02, 0.26, 0.0), 0.6, size * 0.42);
    let pine = kit::prop(scene, "pine");
    for (x, z, h) in [(-0.28, 0.12, 0.2), (0.24, -0.16, 0.24), (0.3, 0.14, 0.17)] {
        pine.place(scene, foot(x, 0.12, z), x * 9.0, size * h);
    }
}

/// `water-ocean`: the sea to the horizon in a fresh breeze (9 m/s: waves
/// about 65 m long, 1.7 m significant height) running away from the camera
/// and to the left, seen from 4 m up under the afternoon sun ahead to the
/// left (some 47° off the view, 40° up): its glitter on the frame's lower
/// left, the crests and troughs to the horizon, where the sea meets the
/// sky in one line.
pub fn ocean(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    clock(scene);
    physical_light(scene, 15.0, PhysicalAtmosphere::EARTH);
    scene.world.water.push(sea(BREEZE));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 4.0, 0.0),
        target: Vec3::new(0.0, 1.5, -60.0),
        far: 5000.0,
        ..Default::default()
    };
    Ok(())
}

/// `water-ocean@noon`: the breeze's sea under the noon sun, high behind
/// the view's left: the water's own colour from above, the sky's
/// reflection towards the horizon, no glitter in view.
pub fn noon(g: &mut GfxScene) -> Result<(), String> {
    physical_light(&mut g.scene, 12.0, PhysicalAtmosphere::EARTH);
    Ok(())
}

/// `water-ocean@night`: the breeze's sea at night under a clear, starry
/// sky: dark water, the moonlight on it faint.
pub fn night(g: &mut GfxScene) -> Result<(), String> {
    physical_light(&mut g.scene, 22.3, PhysicalAtmosphere::EARTH);
    Ok(())
}

/// `water-ocean@low`: the breeze's sea at the low water preset
/// (`RenderQuality::water`): the coarser clipmap and wave grids, no FFT
/// displacement, one foam level, no caustics or disturbance.
pub fn low(g: &mut GfxScene) -> Result<(), String> {
    g.scene.frame.quality.water = QualityPreset::Low;
    Ok(())
}

/// `water-ocean@sunset`: a light breeze (6 m/s) at sunset, looking into the
/// low sun: the glitter path of its highlight on every wave facing it, the
/// coast's islet in silhouette off the path against the glow.
pub fn sunset(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    let s = physical_light(scene, 17.85, PhysicalAtmosphere::EARTH);
    scene.world.water[0] = sea(Vec2::new(4.0, -4.5));
    let bearing = Vec3::new(s.x, 0.0, s.z).normalize_or(Vec3::NEG_Z);
    let side = Vec3::new(-bearing.z, 0.0, bearing.x);
    let rock = bearing * 520.0 + side * 150.0;
    islet(scene, Vec2::new(rock.x, rock.z), 70.0);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 3.0, 0.0),
        target: Vec3::new(0.0, 3.0, 0.0) + bearing * 60.0 + Vec3::Y * 2.5,
        far: 5000.0,
        ..Default::default()
    };
    Ok(())
}

/// `water-ocean-storm`: the sea in a gale under the world's rain, as a
/// game's og.Wind, og.Weather and og.Sea compose them: the same sea and
/// afternoon as `water-ocean` in a 20 m/s wind (waves some 330 m long, a
/// significant height near 9 m) seen from a deck 10 m up, the coast's islet
/// standing in it. The rain on the same wind fills the view over
/// [`WEATHER_FRAMES`](crate::stage::sky::WEATHER_FRAMES): the weather
/// closes the sky and dims the light, the sea takes both from the frame and
/// draws the drops on its surface (nothing on the water is set for it), and
/// the crests break white.
pub fn storm(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    clock(scene);
    physical_light(scene, 15.0, PhysicalAtmosphere::EARTH);
    scene.world.water.push(sea(GALE));
    islet(scene, Vec2::new(-95.0, -240.0), 48.0);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 10.0, 0.0),
        target: Vec3::new(0.0, 7.5, -60.0),
        far: 5000.0,
        ..Default::default()
    };
    crate::stage::sky::add_weather(
        scene,
        og_render::WeatherKind::Rain,
        1.5,
        Vec3::new(GALE.x, 0.0, GALE.y),
        40.0,
    );
    g.frames = crate::stage::sky::WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}

/// `water-shore`: og.Sea.seabed (og_env's seabed field and shore trains:
/// the waves shoaling and breaking where it shallows, the swash running up
/// the beach, the foam of the surf, the wet sand it leaves) over a terrain
/// beach. An onshore breeze's sea rolls in on a 1:20 sandy beach, seen
/// from the surf some 30 m out, 4 m up, looking obliquely in along the
/// strand: the waves steepening and pitching forward in the shallows, the
/// trains breaking parallel to the beach into surf, the swash running up
/// the sand and back over the dark wet band, palms along the strand, a
/// watchtower behind it and the coast's islet off the cove.
pub fn shore(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    clock(scene);
    physical_light(scene, 15.0, PhysicalAtmosphere::EARTH);
    beach(scene, sea(Vec2::new(1.5, -8.0)));
    strand(scene);
    islet(scene, Vec2::new(62.0, -52.0), 40.0);
    scene.frame.camera = Camera {
        position: Vec3::new(-15.0, 4.0, -55.0),
        target: Vec3::new(20.0, 0.0, -95.0),
        far: 5000.0,
        ..Default::default()
    };
    Ok(())
}

/// `water-wake`'s boat: its half extents (m; a 2.4 by 6 m hull, 1 m
/// deep), its draft, its speed along -z (m/s) and the frames it runs (one
/// tick each: 5 s).
const WAKE_HALF: Vec3 = Vec3::new(1.2, 0.5, 3.0);
const WAKE_DRAFT: f32 = 0.5;
const WAKE_SPEED: f32 = 5.0;
const WAKE_FRAMES: u32 = 300;

/// Where `water-wake`'s boat is `frame` ticks in (its centre, frame xz):
/// from z = 10 towards -z at [`WAKE_SPEED`].
fn wake_boat(frame: u32) -> Vec2 {
    Vec2::new(0.0, 10.0 - WAKE_SPEED * frame as f32 / 60.0)
}

/// The boat's footprint `frame` ticks in, as og.Buoyancy's step records it.
fn wake_cut(frame: u32) -> og_render::WaterCut {
    let centre = wake_boat(frame);
    let half = Vec2::new(WAKE_HALF.x, WAKE_HALF.z);
    og_render::WaterCut {
        entity: 1,
        min: centre - half,
        max: centre + half,
        centre,
        half,
        axis: Vec2::X,
        draft: og_env::draft::Draft::even(2.0 * half, WAKE_DRAFT),
        speed: 0.0,
        part: 0,
        through: -Vec2::Y * WAKE_SPEED,
        rim: 0.0,
        level: 0.0,
        stir: None,
    }
}

/// The water's height under `at` (frame xz) at the scene's tick: og_env's
/// sea for a sea's state (what og.Buoyancy floats a body on), the rest
/// level of anything else.
fn water_height(scene: &RenderScene, at: Vec2) -> f32 {
    let Some(body) = scene.world.water.first() else {
        return 0.0;
    };
    let rest = body.transform.w_axis.y;
    match &body.form {
        WaterForm::Sea(sea) => og_env::ocean::Ocean::of(&sea.state).map_or(rest, |o| {
            let seconds = scene.frame.tick as f64 / f64::from(scene.frame.tick_rate.max(1.0));
            rest + o.height(DVec2::new(f64::from(at.x), f64::from(at.y)), seconds)
        }),
        _ => rest,
    }
}

/// `water-wake`'s update: the tick, the boat's hull riding the water and
/// the cuts of the last two ticks.
pub fn wake_update(scene: &mut RenderScene, frame: u32) {
    scene.frame.tick = TICK + u64::from(frame);
    let at = wake_boat(frame);
    let y = water_height(scene, at) + WAKE_HALF.y - WAKE_DRAFT;
    if let Some(boat) = scene.objects.instances.first_mut() {
        boat.transform = Mat4::from_translation(Vec3::new(at.x, y, at.y));
    }
    let ticks = (frame.saturating_sub(1)..=frame)
        .map(|f| (TICK + u64::from(f), vec![wake_cut(f)]))
        .collect();
    if let Some(w) = scene.world.water.first_mut() {
        // As og-physics records them for a default og.WaterSurface: its
        // waves at 3 m/s, damped 0.9 a second, splash 1.
        let dt = 1.0 / 60.0;
        w.wakes = Some(std::sync::Arc::new(og_render::WaterWakes {
            epoch: 1,
            wave_speed: 3.0,
            keep: og_core::math::damping_keep(0.9, dt),
            splash: 1.0,
            dt,
            ticks,
            ..Default::default()
        }));
    }
}

/// `water-wake`: the disturbance (`WaterBody::wakes`, the bodies cutting
/// the water in its last ticks: the hull's footprint calms the waves under
/// it and leaves foam; the waves a hull raises are og-physics', which no review
/// scene runs). A boat runs at 5 m/s
/// over a light air's sea (2.9 m/s) for 300 ticks ([`wake_update`] moves it
/// on the sea's waves and records the cuts of its last two ticks), seen
/// from behind and above: the foam behind it and along its sides.
pub fn wake(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    clock(scene);
    physical_light(scene, 14.0, PhysicalAtmosphere::EARTH);
    let hull = scene.add_mesh(shapes::cuboid(WAKE_HALF * 2.0));
    let paint = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.55, 0.12, 0.08),
        roughness: 0.6,
        ..Default::default()
    });
    scene.add_instance(hull, paint, Mat4::IDENTITY);
    scene.world.water.push(sea(Vec2::new(-1.2, -2.6)));
    scene.frame.camera = Camera {
        position: Vec3::new(9.0, 16.0, 22.0),
        target: Vec3::new(0.0, 0.0, -6.0),
        far: 5000.0,
        ..Default::default()
    };
    wake_update(scene, 0);
    g.frames = WAKE_FRAMES;
    g.update = Some(wake_update);
    Ok(())
}

/// `water-wake@lake`: the same boat on a lake 400 m across (og.Lake) with
/// an og.WaterSurface's height field (here level) 64 m square round its
/// run, the field drawn as its surface's displacement, with the boat's foam.
pub fn wake_lake(g: &mut GfxScene) -> Result<(), String> {
    // The field round the boat's run: 64 m at 25 cm, an og.WaterSurface's
    // spacing.
    const FIELD: f32 = 64.0;
    const POINTS: u32 = 257;
    g.scene.world.water[0] = WaterBody {
        heights: Some(og_render::WaterHeights {
            resolution: POINTS,
            size: FIELD,
            heights: std::sync::Arc::from(vec![0.0; (POINTS * POINTS) as usize]),
        }),
        ..forms::lake(Vec3::ZERO, Vec2::splat(400.0))
    };
    wake_update(&mut g.scene, 0);
    Ok(())
}

/// Half the width of `water-shallows`' slope across the frame (m).
const SHALLOWS_HALF: f32 = 12.0;

/// `water-shallows`: the medium (the ocean's absorption and scattering:
/// Beer–Lambert down to the bed and back, single scattering) and the
/// waves' caustics on what lies under them, on a bounded sea. A light
/// breeze's sea (4 m/s) over a white seabed sloping from the waterline on
/// the left to 20 m deep on the right, seen from 22 m above in the late
/// morning: the light through it goes from the sand's own to turquoise to
/// deep blue as the red, then the green, is absorbed on the way down and
/// back, and the waves' caustics play over the shallows.
pub fn shallows(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    clock(scene);
    physical_light(scene, 10.5, PhysicalAtmosphere::EARTH);
    let slope = (20.0f32 / (2.0 * SHALLOWS_HALF)).atan();
    let bed = scene.add_mesh(shapes::plane(200.0, 1.0));
    let white = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.8),
        roughness: 0.95,
        ..Default::default()
    });
    // Tilted about z, down to the right; its height at x = 0 is -10 m.
    scene.add_instance(
        bed,
        white,
        Mat4::from_translation(Vec3::new(0.0, -10.0, 0.0)) * Mat4::from_rotation_z(-slope),
    );
    let mut water = sea(Vec2::new(1.5, -3.7));
    if let WaterForm::Sea(s) = &mut water.form {
        s.endless = false;
        s.size = Vec2::splat(200.0);
    }
    scene.world.water.push(water);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 22.0, 0.5),
        target: Vec3::ZERO,
        far: 1000.0,
        ..Default::default()
    };
    Ok(())
}

/// The beach's extent (m) and samples a side (2 m apart).
const BEACH: f32 = 600.0;
const BEACH_SAMPLES: u32 = 301;
/// Where the waterline crosses x = 0 (z, m).
const BEACH_LINE: f32 = -100.0;

/// The beach's height at (x, z): a 1:20 slope rising towards -z, its
/// waterline at z = [`BEACH_LINE`] bowed by a cove of 15 m along x, the sea
/// floor levelling at 30 m down.
fn beach_height(x: f32, z: f32) -> f32 {
    let cove = 15.0 * (x / 140.0).cos();
    ((BEACH_LINE + cove - z) / 20.0).max(-30.0)
}

/// The beach's seabed for a sea at y = 0, as og.Sea.seabed builds it
/// (og-runtime seabed.rs: the terrain's heights on its own grid).
fn beach_shore() -> og_env::ocean::Shore {
    let n = BEACH_SAMPLES;
    let cell = BEACH / (n - 1) as f32;
    let depth: Vec<f32> = (0..n * n)
        .map(|i| {
            let (x, z) = (
                -BEACH * 0.5 + (i % n) as f32 * cell,
                -BEACH * 0.5 + (i / n) as f32 * cell,
            );
            -beach_height(x, z)
        })
        .collect();
    og_env::ocean::Shore::new(Vec2::splat(-BEACH * 0.5), cell, n, n, &depth).expect("a shore")
}

/// Palms along `water-shore`'s strand above the waterline and a
/// watchtower on the dunes behind them.
fn strand(scene: &mut RenderScene) {
    use crate::stage::kit;
    let palm = kit::prop(scene, "palm");
    for k in 0..11 {
        let x = -130.0 + k as f32 * 24.0 + 7.0 * ((k * 7 % 5) as f32 - 2.0);
        let z = -122.0 - 6.0 * ((k * 3 % 4) as f32);
        palm.place(
            scene,
            Vec3::new(x, beach_height(x, z), z),
            k as f32 * 1.7,
            9.0 + ((k * 5 % 4) as f32),
        );
    }
    let (x, z) = (-55.0, -150.0);
    kit::prop(scene, "watchtower").place(scene, Vec3::new(x, beach_height(x, z), z), 0.4, 16.0);
}

/// The beach in `scene` (its terrain, sand and rock by slope) under the sea
/// `water`, its seabed the beach's.
fn beach(scene: &mut RenderScene, water: WaterBody) {
    use og_render::{Terrain, TerrainControl, TerrainData};
    use std::sync::Arc;
    let n = BEACH_SAMPLES;
    let cell = BEACH / (n - 1) as f32;
    let heights: Vec<f32> = (0..n * n)
        .map(|i| {
            beach_height(
                -BEACH * 0.5 + (i % n) as f32 * cell,
                -BEACH * 0.5 + (i / n) as f32 * cell,
            )
        })
        .collect();
    let handle = scene.add_terrain(TerrainData {
        size: Vec2::splat(BEACH),
        columns: n,
        rows: n,
        heights: Arc::from(heights),
        // Sand (blue) with rock (green) left to its slope rule.
        control: Some(TerrainControl {
            width: 2,
            height: 2,
            rgba: Arc::from([0u8, 255, 255, 0].repeat(4)),
            tracks: false,
        }),
        holes: None,
        halo: None,
        start: [0, 0],
    });
    let layers = crate::stage::island::island_layers(scene);
    scene.world.terrains.push(Terrain {
        layers,
        height_blend: 0.6,
        ..Terrain::new(handle)
    });
    scene
        .world
        .water
        .push(forms::with_shore(water, beach_shore()));
}
