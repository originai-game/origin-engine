//! The sea: og.Water's FFT ocean (`Water.wind` with `endless`, its clipmap
//! about the camera out to the horizon) under the physical sky, in a breeze
//! (`water-ocean`, with `@night` and `@sunset`), a gale under rain
//! (`water-ocean-storm`), rolling in on a beach (`water-shore`), over a
//! white slope through clear water (`water-shallows`), and cut by a boat's
//! wake (`water-wake`, with `@lake`).

use crate::registry::GfxScene;
use crate::sky_scenes::physical_light;
use glam::{Mat4, Vec2, Vec3};
use og_render::{Camera, PhysicalAtmosphere, RenderScene, StandardMaterial, Water, shapes};

/// The sea's tick (a minute and a half in, at 60 a second).
const TICK: u64 = 5400;

/// The sea's clock: [`TICK`] at 60 ticks a second, which its waves run on.
fn clock(scene: &mut RenderScene) {
    scene.frame.tick = TICK;
    scene.frame.tick_rate = 60.0;
}

/// The breeze's wind (m/s, xz): 9 m/s, away from the camera and to the left.
const BREEZE: Vec2 = Vec2::new(-3.0, -8.5);

/// An endless sea (its clipmap about the camera, out to the horizon)
/// under `wind`, at the world's zero (its waves are the world's: the camera
/// at x = z = 0 sees the same ones wherever the origin is). The sea's own
/// waves reach down to centimetres, so the detail ripples are off.
fn sea(wind: Vec2, choppiness: f32) -> Water {
    Water {
        size: Vec2::splat(SEA),
        segments: 256,
        wind,
        choppiness,
        endless: true,
        // Open water: no shore to foam at, nothing below to colour by.
        foam_width: 0.0,
        deep: Vec3::new(0.01, 0.06, 0.09),
        shallow: Vec3::new(0.2, 0.5, 0.55),
        depth_fade: 30.0,
        wave_strength: 0.0,
        ..Default::default()
    }
}

/// The sea's extent: its edge 3 km out, a pixel under the horizon from a
/// few metres up.
const SEA: f32 = 6000.0;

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

/// `water-ocean`: the FFT sea, endless to the horizon, in a fresh breeze
/// (9 m/s: waves about 65 m long, 1.7 m significant height) running away
/// from the camera and to the left, seen from 4 m up under the afternoon
/// sun ahead to the left (some 47° off the view, 40° up): its glitter on
/// the frame's lower left, the swell's crests and troughs to the horizon,
/// where the sea meets the sky in one line.
pub fn ocean(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    clock(scene);
    physical_light(scene, 15.0, PhysicalAtmosphere::EARTH);
    scene.world.water.push(sea(BREEZE, 0.6));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 4.0, 0.0),
        target: Vec3::new(0.0, 1.5, -60.0),
        far: 5000.0,
        ..Default::default()
    };
    Ok(())
}

/// `water-ocean@night`: the breeze's sea at night under a clear, starry
/// sky: dark water, the moonlight on it faint.
pub fn night(g: &mut GfxScene) -> Result<(), String> {
    physical_light(&mut g.scene, 22.3, PhysicalAtmosphere::EARTH);
    Ok(())
}

/// `water-ocean@sunset`: a light breeze (6 m/s) at sunset, looking into the
/// low sun: the glitter path of its highlight on every wave facing it, the
/// coast's islet in silhouette off the path against the glow.
pub fn sunset(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    let look = physical_light(scene, 17.85, PhysicalAtmosphere::EARTH);
    scene.world.water[0] = sea(Vec2::new(4.0, -4.5), 0.5);
    let s = look.sun_direction;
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
/// game's og.Wind, og.Weather and og.Water compose them: the same sea and
/// afternoon as `water-ocean` in a 20 m/s wind (waves some 330 m long, a
/// significant height near 9 m) seen from a deck 10 m up, the coast's islet
/// standing in it. The rain on the same wind fills the view over
/// [`WEATHER_FRAMES`](crate::atmo_scenes::WEATHER_FRAMES): the weather
/// closes the sky and dims the light, the sea takes both from the frame and
/// draws the drops' rings on its surface (nothing on the water is set for
/// it), and the crests break white.
pub fn storm(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    clock(scene);
    physical_light(scene, 15.0, PhysicalAtmosphere::EARTH);
    scene.world.water.push(sea(GALE, 0.6));
    islet(scene, Vec2::new(-95.0, -240.0), 48.0);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 10.0, 0.0),
        target: Vec3::new(0.0, 7.5, -60.0),
        far: 5000.0,
        ..Default::default()
    };
    crate::atmo_scenes::add_weather(
        scene,
        og_render::WEATHER_RAIN,
        1.5,
        Vec3::new(GALE.x, 0.0, GALE.y),
        40.0,
    );
    g.frames = crate::atmo_scenes::WEATHER_FRAMES;
    g.update = Some(crate::fx_scenes::tick_update);
    Ok(())
}

/// `water-shore`: `Water.shore` (og_env::ocean's seabed field and shore
/// trains: the swell shoaling and breaking where it shallows, the shore's
/// foam) over a terrain beach. A breeze's sea rolls in on a 1:20 sandy
/// beach, seen from the water 160 m out: the swell fading in the
/// shallows, the trains breaking parallel to the beach into surf, palms
/// along the strand, a watchtower behind it and the coast's islet off the
/// cove.
pub fn shore(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    clock(scene);
    physical_light(scene, 15.0, PhysicalAtmosphere::EARTH);
    beach(scene, sea(Vec2::new(1.5, -8.0), 0.6));
    strand(scene);
    islet(scene, Vec2::new(62.0, -52.0), 40.0);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 6.0, 60.0),
        target: Vec3::new(0.0, 0.0, -100.0),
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
        depth: WAKE_DRAFT,
        speed: 0.0,
    }
}

/// `water-wake`'s update: the tick, the boat's hull and the cuts of the
/// last two ticks.
pub fn wake_update(scene: &mut RenderScene, frame: u32) {
    scene.frame.tick = TICK + u64::from(frame);
    let at = wake_boat(frame);
    if let Some(boat) = scene.objects.instances.first_mut() {
        boat.transform = Mat4::from_translation(Vec3::new(at.x, WAKE_HALF.y - WAKE_DRAFT, at.y));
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
        }));
    }
}

/// `water-wake`: `Water.wakes` on the FFT sea (sea_wakes.rs: the hull's
/// footprint calms the chop under it and raises a bow wave and a Kelvin
/// wake). A boat runs at 5 m/s over a light breeze's sea for 300 ticks
/// ([`wake_update`] moves it and records the cuts of its last two ticks),
/// seen from behind and above: its bow wave, the wake's arms spreading
/// behind it and the foam along its sides.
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
    scene.world.water.push(sea(Vec2::new(-1.2, -2.6), 0.4));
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

/// `water-wake@lake`: the same boat on a windless lake 400 m across, a
/// height field (`Water.heights`, an og.WaterSurface's: here level) 64 m
/// square round its run, the only frame of `water_ripples.rs`'s compute ripples: the
/// bodies that cut a height field's water stir a finer wave grid on the GPU
/// (where the device has compute; without, the field alone), so the boat's
/// wake rings out across the flat surface and bends its reflections.
pub fn wake_lake(g: &mut GfxScene) -> Result<(), String> {
    // The field round the boat's run: 64 m at 25 cm, an og.WaterSurface's
    // spacing.
    const FIELD: f32 = 64.0;
    const POINTS: u32 = 257;
    g.scene.world.water[0] = Water {
        size: Vec2::splat(400.0),
        heights: Some(og_render::WaterHeights {
            resolution: POINTS,
            size: FIELD,
            heights: std::sync::Arc::from(vec![0.0; (POINTS * POINTS) as usize]),
        }),
        deep: Vec3::new(0.01, 0.06, 0.09),
        shallow: Vec3::new(0.2, 0.5, 0.55),
        depth_fade: 30.0,
        ..Default::default()
    };
    wake_update(&mut g.scene, 0);
    Ok(())
}

/// Half the width of `water-shallows`' slope across the frame (m).
const SHALLOWS_HALF: f32 = 12.0;

/// `water-shallows`: the physical water body (`Water.absorption` and
/// `scattering`, Beer–Lambert) and the waves' caustics (`Water.caustics`)
/// on a bounded sea. Clear sea water over a white seabed sloping from the
/// waterline on the left to 20 m deep on the right, seen from 22 m above
/// in the late morning: the light through it goes from the sand's own to
/// turquoise to deep blue as the red, then the green, is absorbed on the
/// way down and back, and the waves' caustics play over the shallows.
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
    // A light breeze's sea (4 m/s) over it, not endless: its waves focus
    // the sun into caustics on the slope (the waves' own, og.Water.caustics).
    scene.world.water.push(Water {
        size: Vec2::splat(200.0),
        segments: 256,
        wind: Vec2::new(1.5, -3.7),
        choppiness: 0.5,
        caustics: 1.0,
        foam_width: 0.0,
        wave_strength: 0.0,
        // Clear ocean water: pure water's absorption (Pope & Fry 1997 at
        // about 650, 550 and 450 nm) and a little scattering by particles.
        absorption: Vec3::new(0.34, 0.057, 0.0092),
        scattering: Vec3::new(0.01, 0.015, 0.025),
        ..Default::default()
    });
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

/// The beach's seabed for a sea at y = 0, as og.Water.seabed builds it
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
/// `water`, its seabed the beach's and its trains at full strength.
fn beach(scene: &mut RenderScene, mut water: Water) {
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
        }),
        holes: None,
    });
    let layers = crate::terrain_scenes::island_layers(scene);
    scene.world.terrains.push(Terrain {
        layers,
        height_blend: 0.6,
        ..Terrain::new(handle)
    });
    let field = std::sync::Arc::new(beach_shore());
    let sea = og_env::ocean::Ocean::new(water.wind, water.swell, water.choppiness).expect("a sea");
    water.shore = Some(og_render::WaterShore {
        origin: field.origin,
        trains: og_env::ocean::ShoreTrains::new(sea.significant_height(), 1.0, 0.0),
        field,
        foam: 1.0,
    });
    // A shore to foam at, and a bed to colour by.
    water.foam_width = 0.35;
    water.depth_fade = 6.0;
    scene.world.water.push(water);
}
