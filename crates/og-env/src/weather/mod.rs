//! The weather as one rule of the tick: what a weather is in numbers a game
//! writes ([`WeatherForm`]; the weathers the engine names, [`WeatherKind`],
//! are presets of it), its physical facts at an intensity ([`WeatherFacts`]:
//! cloud cover, visibility, precipitation, wind, gusts, lightning), the
//! weather drawn following the game's over
//! og.Weather.change ([`DrawnWeather`]), what it leaves on the ground
//! ([`step`]: wetness, puddles, lying snow, dust) and on what moves
//! ([`Worn`]), and where its lightning
//! lands and how late its thunder comes ([`disc`], [`thunder_delay`]). The
//! renderer draws the facts; nothing here holds a world.
//!
//! Plain f32 arithmetic and og-core's deterministic transcendentals only,
//! so every host computes the same bits.

mod drawn;
mod ground;
mod kind;
mod worn;

pub use drawn::*;
pub use ground::*;
pub use kind::*;
pub use worn::*;

/// The speed of sound in air at 20 °C, in m/s: what a strike's thunder
/// travels at.
pub const SOUND_SPEED: f32 = 343.0;

/// How long a strike `distance` metres away takes to be heard, in seconds.
pub fn thunder_delay(distance: f32) -> f32 {
    distance.max(0.0) / SOUND_SPEED
}

/// A strike's offset in the unit disc: rejection sampling, no trig.
pub fn disc(rng: &mut og_core::Rng) -> (f32, f32) {
    loop {
        let x = rng.range_f32(-1.0, 1.0);
        let z = rng.range_f32(-1.0, 1.0);
        if x * x + z * z <= 1.0 {
            return (x, z);
        }
    }
}
