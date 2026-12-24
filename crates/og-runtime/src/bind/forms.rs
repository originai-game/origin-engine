//! og.CloudForm, og.CirrusForm and og.WeatherForm: the forms of cloud and
//! the weathers a game declares in numbers, each a component on an entity
//! of its own that og.Clouds, og.Weather or another form names in a kind's
//! place. Here they become the renderer's and the tick's
//! (`og_render::CloudForm`, `og_render::WeatherBody`,
//! `og_env::weather::WeatherForm`), and a kind's numbers become the record
//! og.atmosphere.cloudForm, cirrusForm and weatherForm answer, so a kind and
//! the form read from it draw alike. All three are lazy
//! (crate::engine::lazy): a world that never names one keeps its type table.

use crate::host::codec::Layout;
use crate::host::wire::{self, Color, FromPacked, record};
use glam::{Vec2, Vec3};
use og_ecs::{Entity, World};
use og_env::weather::{Fall, WeatherForm, WeatherKind};
use og_render::{ParticleNoise, WeatherAir, WeatherBody, WeatherDeck, WeatherFall};

pub(crate) const CLOUD: &str = "og.CloudForm";
pub(crate) const CIRRUS: &str = "og.CirrusForm";
pub(crate) const WEATHER: &str = "og.WeatherForm";

/// The form's record on entity `bits`: none for no entity (0), a dead one,
/// one without the component, or a world that never named the component.
pub(crate) fn on<T: FromPacked + Default>(
    world: &World,
    layout: Option<&Layout>,
    bits: u64,
) -> Option<T> {
    if bits == 0 {
        return None;
    }
    let layout = layout?;
    let id = world.id_by_name(&layout.schema).ok()?;
    let bytes = world.get_bytes(Entity::from_bits(bits), id).ok()?;
    layout.read(&bytes).ok()
}

/// A CloudKind as the renderer's.
pub(crate) fn cloud_kind(kind: wire::CloudKind) -> og_render::CloudKind {
    match kind {
        wire::CloudKind::Cumulus => og_render::CloudKind::Cumulus,
        wire::CloudKind::Congestus => og_render::CloudKind::Congestus,
        wire::CloudKind::Stratocumulus => og_render::CloudKind::Stratocumulus,
        wire::CloudKind::Stratus => og_render::CloudKind::Stratus,
        wire::CloudKind::Nimbostratus => og_render::CloudKind::Nimbostratus,
        wire::CloudKind::Cumulonimbus => og_render::CloudKind::Cumulonimbus,
        wire::CloudKind::Altocumulus => og_render::CloudKind::Altocumulus,
        wire::CloudKind::Altostratus => og_render::CloudKind::Altostratus,
    }
}

/// A CirrusKind as the renderer's.
pub(crate) fn cirrus_kind(kind: wire::CirrusKind) -> og_render::CirrusKind {
    match kind {
        wire::CirrusKind::Cirrus => og_render::CirrusKind::Cirrus,
        wire::CirrusKind::Cirrostratus => og_render::CirrusKind::Cirrostratus,
        wire::CirrusKind::Cirrocumulus => og_render::CirrusKind::Cirrocumulus,
    }
}

/// A WeatherKind as the tick's.
pub(crate) fn weather_kind(k: wire::WeatherKind) -> WeatherKind {
    match k {
        wire::WeatherKind::Clear => WeatherKind::Clear,
        wire::WeatherKind::Fair => WeatherKind::Fair,
        wire::WeatherKind::Cloudy => WeatherKind::Cloudy,
        wire::WeatherKind::Overcast => WeatherKind::Overcast,
        wire::WeatherKind::Fog => WeatherKind::Fog,
        wire::WeatherKind::Drizzle => WeatherKind::Drizzle,
        wire::WeatherKind::Rain => WeatherKind::Rain,
        wire::WeatherKind::Storm => WeatherKind::Storm,
        wire::WeatherKind::Snow => WeatherKind::Snow,
        wire::WeatherKind::Blizzard => WeatherKind::Blizzard,
        wire::WeatherKind::Dust => WeatherKind::Dust,
        wire::WeatherKind::Sandstorm => WeatherKind::Sandstorm,
    }
}

/// An og.CloudForm as the renderer's.
pub(crate) fn cloud(r: &record::CloudForm) -> og_render::CloudForm {
    og_render::CloudForm {
        lift: r.lift,
        height: r.height,
        vigour: r.vigour,
        foot: r.foot,
        crown: r.crown,
        girth: r.girth,
        taper: r.taper,
        anvil: r.anvil,
        decks: r.decks,
        heaps: r.heaps,
        rolls: r.rolls,
        towers: r.towers,
        edge: r.edge,
        billows: r.billows,
        density: r.density,
        billow_frequency: r.billow_frequency,
        wisps: r.wisps,
        waves: r.waves,
        cloudlets: r.cloudlets,
        life: r.life,
    }
}

/// The renderer's form of cloud as an og.CloudForm.
fn cloud_record(f: &og_render::CloudForm) -> record::CloudForm {
    record::CloudForm {
        lift: f.lift,
        height: f.height,
        vigour: f.vigour,
        foot: f.foot,
        crown: f.crown,
        girth: f.girth,
        taper: f.taper,
        anvil: f.anvil,
        decks: f.decks,
        heaps: f.heaps,
        rolls: f.rolls,
        towers: f.towers,
        edge: f.edge,
        billows: f.billows,
        density: f.density,
        billow_frequency: f.billow_frequency,
        wisps: f.wisps,
        waves: f.waves,
        cloudlets: f.cloudlets,
        life: f.life,
    }
}

/// An og.CirrusForm as the renderer's.
pub(crate) fn cirrus(r: &record::CirrusForm) -> og_render::CirrusForm {
    og_render::CirrusForm {
        fibres: r.fibres,
        veil: r.veil,
        ripples: r.ripples,
        halo: r.halo,
    }
}

/// The form of cloud a record names: the og.CloudForm on `form`, or
/// without one `kind`'s.
pub(crate) fn cloud_of(
    world: &World,
    layout: Option<&Layout>,
    form: u64,
    kind: wire::CloudKind,
) -> og_render::CloudForm {
    on::<record::CloudForm>(world, layout, form)
        .map_or_else(|| cloud_kind(kind).form(), |r| cloud(&r))
}

/// The form of high cloud a record names: the og.CirrusForm on `form`, or
/// without one `kind`'s.
pub(crate) fn cirrus_of(
    world: &World,
    layout: Option<&Layout>,
    form: u64,
    kind: wire::CirrusKind,
) -> og_render::CirrusForm {
    on::<record::CirrusForm>(world, layout, form)
        .map_or_else(|| cirrus_kind(kind).form(), |r| cirrus(&r))
}

/// An og.WeatherForm's facts and what its fall leaves, as weather `id`.
pub(crate) fn weather(r: &record::WeatherForm, id: u32) -> WeatherForm {
    let falls = r.fall_count > 0.0
        || r.fall_veil > 0.0
        || r.fall_wet > 0.0
        || r.fall_snow > 0.0
        || r.fall_dust > 0.0;
    WeatherForm {
        id,
        cover: r.cover,
        haze: r.haze,
        murk: r.murk,
        precipitation: r.precipitation,
        growth: r.precipitation_growth,
        wind: r.wind,
        gust: r.gust,
        lightning: r.lightning,
        fall: falls.then_some(Fall {
            veil: r.fall_veil,
            veil_power: r.fall_veil_growth,
            wet: r.fall_wet,
            snow: r.fall_snow,
            dust: r.fall_dust,
            speed: r.fall_speed,
            speed_power: r.fall_speed_growth,
        }),
    }
}

/// What an og.WeatherForm is made of: its deck, towers, air and particles,
/// `cloud` giving the form of cloud an entity or a kind names.
pub(crate) fn body(
    r: &record::WeatherForm,
    cloud: impl Fn(u64, wire::CloudKind) -> og_render::CloudForm,
) -> WeatherBody {
    WeatherBody {
        deck: (r.deck_thickness > 0.0).then(|| WeatherDeck {
            form: cloud(r.deck_form, r.deck_kind),
            base: r.deck_base,
            thickness: r.deck_thickness,
            density: r.deck_density,
            veil: r.veil.then(|| cloud(r.veil_form, r.veil_kind)),
        }),
        towers: Some(cloud(r.towers_form, r.towers_kind)),
        air: WeatherAir {
            albedo: Vec3::new(r.air_color.r, r.air_color.g, r.air_color.b),
            phase: r.air_anisotropy,
            ground: r.air_low,
            depth: r.air_depth,
            sky: r.air_sky,
            patches: r.air_patches,
            patch_size: r.air_patch_size,
        },
        fall: (r.fall_count > 0.0).then_some(WeatherFall {
            count: r.fall_count,
            count_power: r.fall_count_growth,
            reach: r.fall_reach,
            slab: r.fall_slab,
            drag: r.fall_drag,
            size: [r.fall_size.x, r.fall_size.y],
            size_power: r.fall_size_growth,
            color: [
                r.fall_color.r,
                r.fall_color.g,
                r.fall_color.b,
                r.fall_opacity,
            ],
            fade: [r.fall_fade_in, r.fall_fade_out],
            noise: ParticleNoise {
                strength: r.fall_turbulence,
                frequency: r.fall_turbulence_frequency,
                scroll: r.fall_turbulence_scroll,
            },
            phase: r.fall_anisotropy,
            streak: r.fall_streak,
            life: r.fall_life,
        }),
    }
}

/// The CloudKind whose form is `form` (a kind's body names its clouds by
/// their numbers; every kind's are a CloudKind's).
fn kind_of(form: &og_render::CloudForm) -> wire::CloudKind {
    wire::CloudKind::ALL
        .iter()
        .copied()
        .find(|k| cloud_kind(*k).form() == *form)
        .unwrap_or_default()
}

/// `kind` as an og.WeatherForm: the numbers that draw and simulate as it.
fn weather_record(kind: wire::WeatherKind) -> record::WeatherForm {
    let kind = weather_kind(kind);
    let form = kind.form();
    let body = WeatherBody::of(kind);
    let mut r = record::WeatherForm {
        cover: form.cover,
        haze: form.haze,
        murk: form.murk,
        precipitation: form.precipitation,
        precipitation_growth: form.growth,
        wind: form.wind,
        gust: form.gust,
        lightning: form.lightning,
        air_color: Color {
            r: body.air.albedo.x,
            g: body.air.albedo.y,
            b: body.air.albedo.z,
        },
        air_anisotropy: body.air.phase,
        air_low: body.air.ground,
        air_depth: body.air.depth,
        air_sky: body.air.sky,
        air_patches: body.air.patches,
        air_patch_size: body.air.patch_size,
        ..Default::default()
    };
    if let Some(deck) = &body.deck {
        r.deck_thickness = deck.thickness;
        r.deck_kind = kind_of(&deck.form);
        r.deck_base = deck.base;
        r.deck_density = deck.density;
        r.veil = deck.veil.is_some();
        if let Some(veil) = &deck.veil {
            r.veil_kind = kind_of(veil);
        }
    }
    if let Some(towers) = &body.towers {
        r.towers_kind = kind_of(towers);
    }
    if let Some(f) = &form.fall {
        r.fall_veil = f.veil;
        r.fall_veil_growth = f.veil_power;
        r.fall_wet = f.wet;
        r.fall_snow = f.snow;
        r.fall_dust = f.dust;
        r.fall_speed = f.speed;
        r.fall_speed_growth = f.speed_power;
    }
    if let Some(f) = &body.fall {
        r.fall_count = f.count;
        r.fall_count_growth = f.count_power;
        r.fall_reach = f.reach;
        r.fall_slab = f.slab;
        r.fall_drag = f.drag;
        r.fall_size = Vec2::new(f.size[0], f.size[1]);
        r.fall_size_growth = f.size_power;
        r.fall_color = Color {
            r: f.color[0],
            g: f.color[1],
            b: f.color[2],
        };
        r.fall_opacity = f.color[3];
        r.fall_fade_in = f.fade[0];
        r.fall_fade_out = f.fade[1];
        r.fall_turbulence = f.noise.strength;
        r.fall_turbulence_frequency = f.noise.frequency;
        r.fall_turbulence_scroll = f.noise.scroll;
        r.fall_anisotropy = f.phase;
        r.fall_streak = f.streak;
        r.fall_life = f.life;
    }
    r
}

// ── og.atmosphere.cloudForm, cirrusForm, weatherForm ────────────────────
// (A kind arrives as its name, checked where it was encoded.)

pub fn og_atmosphere_cloud_form(kind: String) -> record::CloudForm {
    cloud_record(&cloud_kind(wire::CloudKind::parse(&kind).unwrap_or_default()).form())
}

pub fn og_atmosphere_cirrus_form(kind: String) -> record::CirrusForm {
    let f = cirrus_kind(wire::CirrusKind::parse(&kind).unwrap_or_default()).form();
    record::CirrusForm {
        fibres: f.fibres,
        veil: f.veil,
        ripples: f.ripples,
        halo: f.halo,
    }
}

pub fn og_atmosphere_weather_form(kind: String) -> record::WeatherForm {
    weather_record(wire::WeatherKind::parse(&kind).unwrap_or_default())
}
