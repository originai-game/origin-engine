//! The sky as the world declares it: og.Sky (its air, moon and stars),
//! og.DayNight (the clock that moves its sun), og.Clouds and og.Aurora into
//! the scene's sky, environment and background. The sun's light itself is
//! the key light's (`crate::present::key_light`), which the sky's sun
//! stands for.

use super::{AtmoLayouts, rgb};
use crate::bind::forms;
use crate::bind::season::Now as SeasonNow;
use crate::bind::wind::WorldWind;
use crate::engine::engine;
use crate::host::codec::Layout;
use crate::host::wire::{self, record};
use crate::present::extract::read_resource;
use glam::Vec3;
#[cfg(not(feature = "publish"))]
use og_ecs::Entity;
use og_ecs::World;
use og_render::Background;
#[cfg(not(feature = "publish"))]
use serde_json::{Value, json};
#[cfg(not(feature = "publish"))]
use std::collections::BTreeMap;

/// The DayNight clock at `time`'s tick (hours, 0..24), from its row.
fn hours(d: &record::DayNight, time: &og_core::Time) -> f64 {
    og_env::day::hours(d.start, d.speed, d.enabled, time.elapsed())
}

/// An enabled og.DayNight at the world's tick: the clock and towards the
/// sun it puts in the sky. `None` while it is absent or off. A pure
/// function of the world: extraction draws it, and the probe's `get`
/// answers it ([`derive`]), so what is read is what is drawn.
fn day_night_now(
    world: &World,
    layout: Option<&Layout>,
    season: Option<&Layout>,
) -> Option<(f64, Vec3)> {
    let d = read_resource::<record::DayNight>(world, layout)?;
    if !d.enabled {
        return None;
    }
    let time = world.time();
    let now = hours(&d, &time);
    Some((now, sun_at(&d, season_sun(world, season).as_ref(), now)))
}

/// Towards og.DayNight's sun at the world's tick, while it runs: the key
/// light's direction (`crate::present::key_light`).
pub(crate) fn day_night_sun(
    world: &World,
    layout: Option<&Layout>,
    season: Option<&Layout>,
) -> Option<Vec3> {
    day_night_now(world, layout, season).map(|(_, sun)| sun)
}

/// og.Sky as the renderer's: its defaults in a world that never names it.
pub(crate) fn sky_of(world: &World, layout: Option<&Layout>) -> og_render::Sky {
    let Some(s) = read_resource::<record::Sky>(world, layout) else {
        return og_render::Sky::default();
    };
    let earth = og_render::PhysicalAtmosphere::EARTH;
    og_render::Sky {
        air: og_render::PhysicalAtmosphere {
            rayleigh: earth.rayleigh * rgb(&s.air_color).max(Vec3::ZERO) * s.air_density.max(0.0),
            mie: earth.mie * s.haze.max(0.0),
            mie_absorption: earth.mie_absorption * s.haze.max(0.0),
            ozone: earth.ozone * s.ozone.max(0.0),
            ground_albedo: rgb(&s.ground_albedo),
            altitude: s.altitude.max(0.0),
            ..earth
        },
        moon_size: s.moon_size.max(0.0),
        moon_phase: s.moon_phase,
        moon_direction: s.moon_direction,
        stars: s.stars.max(0.0),
        ..og_render::Sky::default()
    }
}

/// An enabled og.Season that sets the sun's path (Season.sun), at the
/// world's tick.
fn season_sun(world: &World, layout: Option<&Layout>) -> Option<SeasonNow> {
    let s = read_resource::<record::Season>(world, layout)?;
    let time = world.time();
    Some(SeasonNow::of(&s, time.elapsed())).filter(|s| s.sun)
}

/// The year an enabled og.Season draws the seasonal leaves in, at the
/// world's tick: its climate's and the date as the place lives it.
fn leaf_calendar(
    world: &World,
    layout: Option<&Layout>,
) -> Option<og_render::foliage::LeafCalendar> {
    let s = read_resource::<record::Season>(world, layout)?;
    if !s.enabled {
        return None;
    }
    let time = world.time();
    let now = SeasonNow::of(&s, time.elapsed());
    Some(og_render::foliage::LeafCalendar {
        year: og_env::season::leaf_year(&now.climate),
        day: og_env::season::local(now.day, now.latitude),
    })
}

/// Towards the cycle's sun at `hours`: under the date's sun at the
/// latitude when an og.Season sets the path, else along og.DayNight's own.
/// Either way DayNight.azimuth is the heading of due east, and the noon sun
/// of the north stands a quarter turn on from it (the heading azimuth + 90,
/// the way `tilt` leans the path).
fn sun_at(d: &record::DayNight, season: Option<&SeasonNow>, hours: f64) -> Vec3 {
    // The sun's geometry is f32 arithmetic: the clock is rounded once here.
    let hours = hours as f32;
    match season {
        Some(s) => {
            let [east, up, south] = s.sun(hours);
            let turn =
                og_core::math::quat_from_axis_angle(Vec3::Y, (d.azimuth - 90.0).to_radians());
            (turn * Vec3::new(east, up, -south)).normalize_or(Vec3::Y)
        }
        None => og_render::sun_at_hour(hours, d.tilt, d.azimuth),
    }
}

/// The clouds of a natural world that never names og.Clouds: the record's,
/// where the sky is drawn and no environment map lights the scene. They
/// dim nothing (`og_render::Clouds::unasked`) and cast no shadow, so a
/// room's sunlight stays as it was lit, and dissolve
/// over the 6 degrees the sun sinks under the horizon, as heaps do without
/// its warmth: a night sky keeps its stars. A `drawn` world's are a few broad
/// soft heaps under brushed wisps, without the small ones between, whose
/// shadows lie over the land in shapes as broad.
fn fair(lighting: &og_render::SceneLighting, drawn: bool) -> Option<record::Clouds> {
    if lighting.background() != Background::Procedural || lighting.environment_map.is_some() {
        return None;
    }
    let up = lighting.environment.sky.sun_direction.y;
    let share = (1.0 + up / 0.105).clamp(0.0, 1.0);
    let mut c = record::Clouds::default();
    if drawn {
        c.detail = 0.12;
        c.scale = 20000.0;
        c.low_coverage = 0.3;
        c.low_density = 0.014;
        c.low_mix = 0.0;
        c.middle_coverage = 0.0;
    }
    (share > 0.0).then_some(record::Clouds {
        shadows: if drawn { 0.8 } else { 0.0 },
        low_coverage: c.low_coverage * share,
        middle_coverage: c.middle_coverage * share,
        high_coverage: c.high_coverage * share,
        ..c
    })
}

/// The way from the noon sun over the ground, x and z: that sun stands at
/// the heading `azimuth` + 90 ([`sun_at`]), south of the equator opposite.
fn away_from_noon(azimuth: f32, southern: bool) -> glam::Vec2 {
    let turn = og_core::math::quat_from_axis_angle(Vec3::Y, (azimuth - 90.0).to_radians());
    let away = turn * if southern { Vec3::NEG_Z } else { Vec3::Z };
    glam::Vec2::new(away.x, away.z)
}

/// The sky's clouds and aurora into `scene` (`crate::present::extract::
/// frame::lights` put the sky and its sun in place with the key light).
pub(super) fn extract(
    world: &World,
    scene: &mut og_render::RenderScene,
    layouts: &AtmoLayouts,
    world_wind: WorldWind,
    fx: &crate::present::fx::FxState,
) {
    scene.atmosphere.leaves = leaf_calendar(world, layouts.season.as_ref());
    scene.atmosphere.shade = away_from_noon(
        read_resource::<record::DayNight>(world, layouts.day_night.as_ref())
            .filter(|d| d.enabled)
            .map_or(90.0, |d| d.azimuth),
        read_resource::<record::Season>(world, layouts.season.as_ref())
            .is_some_and(|s| s.enabled && s.latitude < 0.0),
    );

    // The clouds in the sky (or over an environment map), dimming the light
    // by their cover.
    let asked = read_resource::<record::Clouds>(world, layouts.clouds.as_ref());
    let unasked = asked.is_none();
    scene.atmosphere.clouds = asked
        .or_else(|| {
            fx.natural
                .then(|| fair(&scene.lighting, !fx.lifelike))
                .flatten()
        })
        .filter(|c| c.enabled)
        .map(|c| {
            // og.Wind carries each layer the faster the higher it stands.
            let aloft = world_wind.aloft();
            let carried =
                |own: glam::Vec2, times: f32| own + glam::Vec2::new(aloft.x, aloft.z) * times;
            // Each form is the game's own (an og.CloudForm or og.CirrusForm
            // entity) or its kind's.
            let cloud = |form: u64, kind: wire::CloudKind| {
                forms::cloud_of(world, layouts.cloud_form.as_ref(), form, kind)
            };
            let cirrus = |form: u64, kind: wire::CirrusKind| {
                forms::cirrus_of(world, layouts.cirrus_form.as_ref(), form, kind)
            };
            og_render::Clouds {
                low: og_render::CloudLayer {
                    form: cloud(c.low_form, c.low_kind),
                    mix_form: cloud(c.low_mix_form, c.low_mix_kind),
                    mix: c.low_mix,
                    coverage: c.low_coverage,
                    density: c.low_density,
                    base: c.low_base,
                    thickness: c.low_thickness,
                    wind: carried(c.low_wind, 1.0),
                    shear: c.low_shear,
                    rain: c.low_rain,
                },
                middle: og_render::CloudLayer {
                    form: cloud(c.middle_form, c.middle_kind),
                    mix_form: cloud(c.middle_mix_form, c.middle_mix_kind),
                    mix: c.middle_mix,
                    coverage: c.middle_coverage,
                    density: c.middle_density,
                    base: c.middle_base,
                    thickness: c.middle_thickness,
                    wind: carried(c.middle_wind, 1.5),
                    shear: c.middle_shear,
                    rain: c.middle_rain,
                },
                high: og_render::CirrusLayer {
                    form: cirrus(c.high_form, c.high_kind),
                    mix_form: cirrus(c.high_mix_form, c.high_mix_kind),
                    mix: c.high_mix,
                    coverage: c.high_coverage,
                    opacity: c.high_opacity,
                    altitude: c.high_altitude,
                    wind: carried(c.high_wind, 2.5),
                },
                scale: c.scale,
                color: rgb(&c.color),
                detail: c.detail,
                shadows: c.shadows,
                unasked,
                lifetime: c.lifetime,
                seed: c.seed,
                // A strike's flash, set by lightning_and_surfaces.
                flash: glam::Vec4::ZERO,
            }
        });
    // The aurora, in the same procedural sky.
    scene.atmosphere.aurora = read_resource::<record::Aurora>(world, layouts.aurora.as_ref())
        .filter(|a| a.enabled)
        .map(|a| og_render::Aurora {
            intensity: a.intensity,
            activity: a.activity,
            curtains: a.curtains,
            direction: a.direction,
            distance: a.distance,
            spread: a.spread,
            energy: a.energy,
            speed: a.speed,
            seed: a.seed,
            green: rgb(&a.green_color),
            red: rgb(&a.red_color),
            nitrogen: rgb(&a.nitrogen_color),
        });
    // Clouds and the aurora over a plain colour bring the sky with them; an
    // environment map keeps its picture, the clouds drawn over it.
    if (scene.atmosphere.aurora.is_some() || scene.atmosphere.clouds.is_some())
        && matches!(scene.lighting.background(), Background::Color(_))
    {
        scene.lighting.environment.background = Background::Procedural;
    }
}

#[cfg(not(feature = "publish"))]
fn xyz(v: Vec3) -> Value {
    json!([v.x, v.y, v.z])
}

/// What the probe's `get` answers for records the sky drives (the
/// `og_probe::DeriveFn` the runtime installs): og.DayNight gains the clock
/// (`hours`, `toSun`) and the light drawn (`toLight`, `lightColor`,
/// `lightIntensity`: the key light, `crate::present::key_light`, of which
/// the sky's sun and moon are candidates); the og.DirectionalLight the
/// sky's sun stands for is answered with the colour and intensity it is
/// drawn with (after the air), `toLight` (the unit vector towards the light
/// drawn, which replaces the entity's -Z) and `drivenBy`; every og.DirectionalLight gains `keyShare`, its share of
/// the light drawn (1 drawn alone, between 0 and 1 while two hand over, 0
/// left out); og.Season is answered with og.atmosphere.season's fields,
/// its `day` the date drawn and the air's temperature now as
/// `temperatureNow` (og.Season.temperature is the year's mean). Reads
/// only; the world is never written. A publish build has no `get`, so no
/// derive.
#[cfg(not(feature = "publish"))]
pub(crate) fn derive(
    world: &World,
    layouts: &BTreeMap<String, Layout>,
    baked: &crate::present::baked::BakedState,
    entity: Option<Entity>,
    name: &str,
    fields: &mut serde_json::Map<String, Value>,
) {
    if let (crate::bind::season::STATE, None) = (name, entity) {
        use crate::host::wire::ToJson;
        if let Some(info) = crate::bind::season::of_world(world, layouts)
            && let Value::Object(info) = info.to_json()
        {
            fields.extend(info.into_iter().map(|(k, v)| match k.as_str() {
                "temperature" => ("temperatureNow".into(), v),
                _ => (k, v),
            }));
        }
        return;
    }
    if !matches!(
        (name, entity),
        ("og.DayNight", None) | ("og.DirectionalLight", Some(_))
    ) {
        return;
    }
    let now = day_night_now(
        world,
        layouts.get("og.DayNight"),
        layouts.get(crate::bind::season::STATE),
    );
    if now.is_none() && entity.is_none() {
        return;
    }
    let stage = crate::present::key_light::Layouts {
        directional: layouts.get("og.DirectionalLight"),
        day_night: layouts.get("og.DayNight"),
        sky: layouts.get("og.Sky"),
        season: layouts.get(crate::bind::season::STATE),
    };
    // Whether the world draws its sky (RenderSettings.sky; a world that
    // never sets it, the 3D default).
    let sky = read_resource::<record::RenderSettings>(world, layouts.get("og.RenderSettings"))
        .is_none_or(|r| r.sky);
    let mut h = crate::present::extract::Hierarchy::of(world);
    let Some(key) = crate::present::key_light::key(
        world,
        stage,
        &mut |e| h.world_of(e),
        og_render::DirectionalLight::default(),
        baked,
        sky,
    ) else {
        return;
    };
    let light = key.light;
    let to_light = light.direction_to_light.normalize_or_zero();
    match entity {
        Some(e) => {
            fields.insert("keyShare".into(), json!(key.share_of(e.to_bits())));
            if key.driven != Some(e.to_bits()) {
                return;
            }
            // The stored colour's lanes (a fourth, if any, kept).
            let mut color = fields.get("color").cloned().unwrap_or(json!([1, 1, 1]));
            if let Some(lanes) = color.as_array_mut() {
                for (i, v) in light.color.to_array().into_iter().enumerate() {
                    if let Some(slot) = lanes.get_mut(i) {
                        *slot = json!(v);
                    }
                }
            }
            fields.insert("color".into(), color);
            fields.insert("intensity".into(), json!(light.intensity));
            fields.insert("toLight".into(), xyz(to_light));
            fields.insert("drivenBy".into(), json!("og.Sky"));
        }
        None => {
            let Some((hours, sun)) = now else { return };
            fields.insert("hours".into(), json!(hours));
            fields.insert("toSun".into(), xyz(sun));
            fields.insert("toLight".into(), xyz(to_light));
            fields.insert("lightColor".into(), xyz(light.color));
            fields.insert("lightIntensity".into(), json!(light.intensity));
        }
    }
}

// ── og.atmosphere.timeOfDay ─────────────────────────────────────────────

pub fn og_atmosphere_time_of_day(world: u32) -> f64 {
    let Ok(eng) = engine(world) else {
        return 0.0;
    };
    let Some(layout) = eng.state.borrow().layouts.get("og.DayNight").cloned() else {
        return 9.0;
    };
    // Inside a system, through its context (og.DayNight declared among its
    // reads; undeclared, refused and logged once: NaN, never a made-up
    // hour); between ticks, from the world.
    if let Some(frame) = crate::engine::running(world) {
        // SAFETY: the frame is published while this system runs.
        let ctx = unsafe { frame.ctx() };
        let time = ctx.time();
        let Ok((l, id)) = crate::host::api::running_record(
            &eng,
            "og.DayNight",
            crate::host::codec::RecordKind::Resource,
        ) else {
            return 9.0;
        };
        let d = match ctx.resource_bytes(id) {
            Ok(bytes) => l.read::<record::DayNight>(&bytes).ok(),
            Err(e) if e.kind() == og_core::ErrorKind::Access => {
                crate::host::api::undeclared(&eng, frame.system, "read", "og.DayNight");
                return f64::NAN;
            }
            Err(_) => None,
        };
        return d.map_or(9.0, |d| hours(&d, &time));
    }
    let Ok(w) = eng.world_ref() else {
        return 0.0;
    };
    let time = w.time();
    read_resource::<record::DayNight>(&w, Some(&layout)).map_or(9.0, |d| hours(&d, &time))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Moss on the sunny side is the mistake: the shaded side is judged by
    /// the sun's own path, on any heading of it.
    #[test]
    fn the_shaded_side_faces_away_from_the_noon_sun() {
        for azimuth in [90.0, 0.0, 285.0] {
            let noon = og_render::sun_at_hour(12.0, 40.0, azimuth);
            let noon = glam::Vec2::new(noon.x, noon.z).normalize();
            let north = noon.dot(away_from_noon(azimuth, false));
            let south = noon.dot(away_from_noon(azimuth, true));
            assert!(north < -0.99 && south > 0.99, "{azimuth}: {north}, {south}");
        }
    }
}
