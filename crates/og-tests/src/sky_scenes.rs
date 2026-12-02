//! The physical sky's lighting the review scenes share, the clouds they
//! set over it, and the weather scenes' market stall and storm: the
//! colonnade under Earth's physical sky at an hour; a scene lit by the
//! physical day-night look at an hour or under a sun; a low layer alone, a
//! deck of stratocumulus, a scene under clouds; the stall whose roof keeps
//! the rain and the snow off the ground under it; the colonnade in the rain
//! at night as lightning strikes.

use crate::atmo_scenes::{colonnade, colonnade_camera};
use glam::{Mat4, Quat, Vec3};
use og_render::{
    Background, CirrusLayer, CloudKind, CloudLayer, Clouds, Environment, PhysicalAtmosphere,
    ProceduralSky, RenderScene, SurfaceWeather, day_night,
};

/// The colonnade at `hours` under the physical sky of `air`, lit by the
/// day-night look made physical (`DayNightLook::with_atmosphere`), the
/// sky's own air fading the distance. `into_sun`: the camera turns to face
/// the sun's bearing.
pub fn physical_sky_scene(hours: f32, air: PhysicalAtmosphere, into_sun: bool) -> RenderScene {
    let mut scene = RenderScene::new();
    colonnade(&mut scene);
    let look = physical_light(&mut scene, hours, air);
    scene.frame.camera = colonnade_camera();
    if into_sun {
        let s = look.sun_direction;
        let bearing = Vec3::new(s.x, 0.0, s.z).normalize_or(Vec3::NEG_Z);
        // Tilted up with the sun (a 15° pitch at most), so a sun up to
        // about 40° high stands in the frame with its glow.
        let lift = (s.y.max(0.0).asin() - 0.05).clamp(0.07, 0.26).tan();
        scene.frame.camera.target =
            scene.frame.camera.position + bearing * 40.0 + Vec3::Y * 40.0 * lift;
    }
    scene
}

/// `scene` lit at `hours` under the physical sky of `air` as
/// [`physical_sky_scene`] lights the colonnade: the light, the sky and its
/// ambient. Returns the look.
pub fn physical_light(
    scene: &mut RenderScene,
    hours: f32,
    air: PhysicalAtmosphere,
) -> og_render::DayNightLook {
    physical_look(scene, day_night(hours, 25.0, 70.0).with_atmosphere(&air))
}

/// [`physical_light`] with the sun at `sun` (towards it) over Earth's air:
/// for a shot that aims its sun.
pub fn physical_light_under(scene: &mut RenderScene, sun: Vec3) -> og_render::DayNightLook {
    let look =
        og_render::day_night_under(sun.normalize()).with_atmosphere(&PhysicalAtmosphere::EARTH);
    physical_look(scene, look)
}

/// `scene` lit by `look`: its key light, its sky drawn and lighting the
/// land at its ambient, the eye's adaptation. Returns the look.
pub(crate) fn physical_look(
    scene: &mut RenderScene,
    look: og_render::DayNightLook,
) -> og_render::DayNightLook {
    scene.lighting.light = look.key();
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
            look: Some(look.sky),
        },
        intensity: look.ambient,
        background: Background::Procedural {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
        },
        ..Environment::default()
    };
    scene.atmosphere.adaptation = look.adaptation;
    look
}

/// Clouds of the one low layer `low`, nothing over it.
pub fn low_clouds(low: CloudLayer) -> Clouds {
    Clouds {
        low,
        middle: CloudLayer {
            coverage: 0.0,
            ..CloudLayer::middle()
        },
        high: CirrusLayer {
            coverage: 0.0,
            ..CirrusLayer::default()
        },
        ..Clouds::default()
    }
}

/// A deck of stratocumulus `coverage` over the sky, its base `base` metres
/// up: dark cores and light seams under it.
pub fn deck_of(coverage: f32, base: f32) -> Clouds {
    low_clouds(CloudLayer {
        kind: CloudKind::Stratocumulus,
        mix: 0.0,
        coverage,
        base,
        ..CloudLayer::default()
    })
}

/// `scene` under `clouds`, the light dimmed by their cover as the runtime
/// does, the camera tilted up to the sky.
pub(crate) fn clouded(mut scene: RenderScene, clouds: Clouds) -> RenderScene {
    clouds.light_scene(&mut scene);
    scene.atmosphere.clouds = Some(clouds);
    scene.frame.camera.target += Vec3::Y * 14.0;
    scene
}

/// A market stall: its flat plank roof 8 m wide (x -4 to 4) and 6 m deep
/// (z -9 to -3), its underside 3 m up, on four posts, striped canvas
/// hung from its edges, a counter of produce along its back, crates and
/// barrels by it: in front of a camera low on the road at (1.5, 1.6, 4)
/// looking down it, which sees the ground under it.
/// `clustered`: its slab and posts are clustered meshes, drawn through
/// the meshlet path (one level, a cluster per 64 triangles).
pub fn canopy(scene: &mut RenderScene, clustered: bool) {
    use crate::stage::kit;
    let mesh = |scene: &mut RenderScene, data: og_render::MeshData| {
        let clusters = clustered.then(|| one_level(&data));
        let m = scene.add_mesh(data);
        if clusters.is_some() {
            scene.set_mesh_clusters(m, clusters);
        }
        m
    };
    // A plank roof and posts (the kit's planks).
    let wood = kit::surface(scene, "planks");
    let slab = mesh(
        scene,
        kit::block(Vec3::new(-4.0, 3.0, -9.0), Vec3::new(4.0, 3.2, -3.0), 1.5),
    );
    scene.add_instance(slab, wood, Mat4::IDENTITY);
    for x in [-3.8f32, 3.8] {
        for z in [-8.8f32, -3.2] {
            let post = mesh(
                scene,
                kit::block(
                    Vec3::new(x - 0.1, 0.0, z - 0.1),
                    Vec3::new(x + 0.1, 3.0, z + 0.1),
                    1.5,
                ),
            );
            scene.add_instance(post, wood, Mat4::IDENTITY);
        }
    }
    // Striped canvas hung under the roof's front and sides.
    let (front, canvas) = crate::weather_scenes::valance(scene, 8.0, 0.55);
    scene.add_instance(
        front,
        canvas,
        Mat4::from_translation(Vec3::new(0.0, 2.45, -2.98)),
    );
    let (side, canvas) = crate::weather_scenes::valance(scene, 6.0, 0.55);
    for x in [-3.98f32, 3.98] {
        scene.add_instance(
            side,
            canvas,
            Mat4::from_rotation_translation(
                Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                Vec3::new(x, 2.45, -6.0),
            ),
        );
    }
    // The stall's counter of produce along its back, clear of the dry
    // ground before it; crates stacked by its posts and barrels beside.
    let counter = kit::prop(scene, "counter");
    counter.place(scene, Vec3::new(-1.9, 0.0, -8.3), 0.0, 1.35);
    counter.place(scene, Vec3::new(1.9, 0.0, -8.3), 0.08, 1.35);
    let crate_ = kit::prop(scene, "crate");
    let barrel = kit::prop(scene, "barrel");
    for (x, z, y, yaw) in [
        (-4.9f32, -4.0f32, 0.0f32, 0.2f32),
        (-4.95, -4.05, 0.55, 0.5),
        (-5.0, -5.3, 0.0, -0.3),
        (5.0, -8.0, 0.0, 0.4),
    ] {
        crate_.place(scene, Vec3::new(x, y, z), yaw, 0.55);
    }
    barrel.place(scene, Vec3::new(4.9, 0.0, -3.4), 0.0, 1.0);
    barrel.place(scene, Vec3::new(5.4, 0.0, -4.4), 1.2, 1.0);
}

/// `data` as one level of clusters, each of up to 64 of its triangles in
/// order (their bounds from their vertices; a cone that never culls).
fn one_level(data: &og_render::MeshData) -> og_render::meshlet::MeshClusters {
    use og_render::meshlet::{CLUSTER_TRIANGLES, Cluster, ClusterLevel, MeshClusters};
    let pos = |i: &u32| Vec3::from(data.vertices[*i as usize].position);
    let clusters: Vec<Cluster> = data
        .indices
        .chunks(CLUSTER_TRIANGLES * 3)
        .enumerate()
        .map(|(k, ix)| {
            let (lo, hi) = ix
                .iter()
                .map(pos)
                .fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
            let center = (lo + hi) * 0.5;
            Cluster {
                first: (k * CLUSTER_TRIANGLES * 3) as u32,
                triangles: (ix.len() / 3) as u32,
                center,
                radius: ix
                    .iter()
                    .map(|i| pos(i).distance(center))
                    .fold(0.0, f32::max),
                cone_axis: Vec3::Y,
                cone_cutoff: 1.0,
                error_center: center,
                error_radius: 1.0,
                ..Default::default()
            }
        })
        .collect();
    MeshClusters {
        levels: vec![ClusterLevel {
            first: 0,
            count: data.indices.len() as u32,
            error: 0.0,
            clusters: 0..clusters.len() as u32,
        }],
        clusters,
        indices: data.indices.clone(),
    }
}

/// The wet colonnade in the rain at 22:30 under a closed deck, as
/// og.Weather and og.WeatherState compose it
/// ([`crate::atmo_scenes::add_weather`]: the rain in the air, the dimmed
/// light, the drops on the puddles over half the ground), the camera low on
/// the road looking down the vista, 0.03 s after a strike 300 m down the
/// way.
pub fn storm() -> RenderScene {
    let mut scene = physical_sky_scene(22.5, PhysicalAtmosphere::EARTH, false);
    scene.atmosphere.clouds = Some(deck_of(0.9, 900.0));
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        wetness: 1.0,
        puddles: 0.5,
        ..SurfaceWeather::default()
    });
    scene.frame.camera.position = Vec3::new(1.5, 1.6, 4.0);
    scene.frame.camera.target = Vec3::new(-1.0, 0.2, -30.0);
    crate::atmo_scenes::add_weather(&mut scene, og_render::WEATHER_RAIN, 1.0, Vec3::ZERO, 18.0);
    scene.frame.camera.target = Vec3::new(-1.0, 8.0, -30.0);
    // 300 m down the way, over the arch at its end: near enough that the
    // flash's light (its point light hangs over the root with a 600 m
    // reach) falls on the colonnade's faces towards the camera, so the
    // stone reads in the flash, and the bolt stands in the vista between
    // the rows. The bolt is a ribbon in the scene: past the default 1 km
    // far plane it would be clipped.
    scene.frame.camera.far = 4000.0;
    let _ = UNSTRUCK.set(Unstruck {
        environment: scene.lighting.environment.intensity,
        light: scene.lighting.light,
        clouds: scene.atmosphere.clouds.as_ref().map(|c| c.flash),
        lights: scene.lighting.lights.len(),
        ribbons: scene.effects.ribbons.len(),
    });
    og_render::add_lightning(&mut scene, STRIKE_AT, STRIKE_TOP, 3, STRIKE_SECONDS);
    scene
}

/// The storm's strike: 300 m down the way, over the arch at its end, from
/// a cloud base 900 m up, drawn `STRIKE_SECONDS` after it struck.
const STRIKE_AT: Vec3 = Vec3::new(-20.0, 0.0, -300.0);
const STRIKE_TOP: f32 = 900.0;
const STRIKE_SECONDS: f32 = 0.03;
/// Seconds between the storm's strikes after its frame: a flash lasts
/// 0.6 s and the storm's night without one is unlit, so they come close,
/// three in two seconds (a two-second clip loops on the same strike's age).
const STRIKE_EVERY: f32 = 2.0 / 3.0;

/// What a strike changes in the storm, as it stood before its strike.
struct Unstruck {
    environment: f32,
    light: og_render::DirectionalLight,
    clouds: Option<glam::Vec4>,
    lights: usize,
    ribbons: usize,
}

/// The storm before its strike (the same for every build of it).
static UNSTRUCK: std::sync::OnceLock<Unstruck> = std::sync::OnceLock::new();

/// `weather-lightning`'s frames: the rain's ticks, and after the scene's
/// own frames (its strike as drawn, `STRIKE_SECONDS` in) the strike going
/// on a 60th of a second a frame, the double flash and the bolt dying,
/// another strike (the next bolt) every `STRIKE_EVERY` seconds.
pub fn storm_update(scene: &mut RenderScene, frame: u32) {
    crate::fx_scenes::tick_update(scene, frame);
    let settled = crate::atmo_scenes::WEATHER_FRAMES - 1;
    let Some(base) = UNSTRUCK.get().filter(|_| frame > settled) else {
        return;
    };
    scene.lighting.environment.intensity = base.environment;
    scene.lighting.light = base.light;
    if let (Some(c), Some(flash)) = (scene.atmosphere.clouds.as_mut(), base.clouds) {
        c.flash = flash;
    }
    scene.lighting.lights.truncate(base.lights);
    scene.effects.ribbons.truncate(base.ribbons);
    let t = STRIKE_SECONDS + (frame - settled) as f32 / scene.frame.tick_rate.max(1.0);
    let n = (t / STRIKE_EVERY).floor();
    og_render::add_lightning(
        scene,
        STRIKE_AT,
        STRIKE_TOP,
        3 + n as u32,
        t - n * STRIKE_EVERY,
    );
}
