//! What each kind of weather is made of, beyond its physical facts
//! (`og_env::weather::WeatherKind::facts`): the deck of cloud it falls
//! from and the stuff of its air.

use crate::CloudKind;
use glam::Vec3;
use og_env::weather::WeatherKind;

/// The deck a kind of weather closes the low layer into as its cover
/// builds ([`crate::WeatherLook::close`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Deck {
    /// Its kind of cloud.
    pub kind: CloudKind,
    /// Its base, in metres over the world's y 0: the layer's lowers to it.
    pub base: f32,
    /// The room it needs to stand in (the layer's thickness, at least).
    pub thickness: f32,
    /// Its clouds' extinction per metre, at least.
    pub density: f32,
    /// Whether a veil of altostratus thickens over it (the middle layer).
    pub veil: bool,
}

/// The stuff of a kind's air: what its fog is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Air {
    /// Its scattering albedo (linear).
    pub albedo: Vec3,
    /// Which way it scatters (Henyey-Greenstein g).
    pub phase: f32,
    /// The share of its extinction that lies low, thinning upwards over
    /// `depth` metres (fog, blown dust and sand, drifting snow).
    pub ground: f32,
    pub depth: f32,
    /// How much of the sky it covers (og-render `Fog::sky`).
    pub sky: f32,
}

/// The deck `kind` falls from: none for what hangs in the air under any
/// sky (clear air, dust, sand).
pub(crate) fn deck(kind: WeatherKind) -> Option<Deck> {
    let deck = |kind: CloudKind, base: f32, thickness: f32, density: f32, veil: bool| Deck {
        kind,
        base,
        thickness,
        density,
        veil,
    };
    Some(match kind {
        WeatherKind::Clear | WeatherKind::Dust | WeatherKind::Sandstorm => return None,
        WeatherKind::Fair => deck(CloudKind::Cumulus, 1500.0, 8000.0, 0.04, false),
        WeatherKind::Cloudy => deck(CloudKind::Stratocumulus, 1200.0, 2000.0, 0.04, false),
        // A stratus deck is dense: its few hundred metres hide the sun.
        WeatherKind::Overcast => deck(CloudKind::Stratus, 600.0, 1500.0, 0.08, false),
        WeatherKind::Fog => deck(CloudKind::Stratus, 300.0, 1500.0, 0.08, false),
        WeatherKind::Drizzle => deck(CloudKind::Stratus, 400.0, 1500.0, 0.08, false),
        WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Snow => {
            deck(CloudKind::Nimbostratus, 700.0, 3500.0, 0.04, true)
        }
        WeatherKind::Blizzard => deck(CloudKind::Nimbostratus, 500.0, 3500.0, 0.04, true),
    })
}

/// The stuff of `kind`'s air. Water droplets and ice scatter nearly all
/// they take, forward the more the larger they are; dust and sand take
/// some of the blue.
pub(crate) fn air(kind: WeatherKind) -> Air {
    let air = |albedo: Vec3, phase: f32, ground: f32, depth: f32, sky: f32| Air {
        albedo,
        phase,
        ground,
        depth,
        sky,
    };
    let haze = Vec3::new(0.9, 0.92, 0.95);
    match kind {
        WeatherKind::Clear | WeatherKind::Fair | WeatherKind::Cloudy | WeatherKind::Overcast => {
            air(haze, 0.6, 0.0, 0.0, 0.5)
        }
        // Radiation fog: the lowest tens of metres, the sky white through it.
        WeatherKind::Fog => air(Vec3::splat(0.95), 0.6, 0.85, 40.0, 0.9),
        WeatherKind::Drizzle => air(Vec3::splat(0.93), 0.7, 0.3, 80.0, 0.6),
        WeatherKind::Rain | WeatherKind::Storm => {
            air(Vec3::new(0.9, 0.91, 0.93), 0.7, 0.0, 0.0, 0.6)
        }
        WeatherKind::Snow => air(Vec3::splat(0.95), 0.5, 0.0, 0.0, 0.7),
        // Blowing snow fills the lowest metres thickest.
        WeatherKind::Blizzard => air(Vec3::splat(0.95), 0.5, 0.5, 30.0, 0.85),
        WeatherKind::Dust => air(Vec3::new(0.85, 0.7, 0.5), 0.6, 0.5, 50.0, 0.85),
        WeatherKind::Sandstorm => air(Vec3::new(0.8, 0.62, 0.42), 0.6, 0.6, 80.0, 0.95),
    }
}
