//! What a weather is made of, beyond its physical facts
//! (`og_env::weather::WeatherForm`): the deck of cloud it falls from, the
//! towers its lightning builds, the stuff of its air and what falls in it
//! as particles ([`WeatherBody`]: numbers a scene writes), and the bodies
//! of the weathers the engine names ([`WeatherBody::of`]).

use crate::{CloudForm, CloudKind, ParticleNoise};
use glam::Vec3;
use og_env::weather::WeatherKind;

/// The deck a weather closes the low layer into as its cover builds
/// ([`crate::WeatherLook::close`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deck {
    /// Its form of cloud.
    pub form: CloudForm,
    /// Its base, in metres over the world's y 0: the layer's lowers to it.
    pub base: f32,
    /// The room it needs to stand in (the layer's thickness, at least).
    pub thickness: f32,
    /// Its clouds' extinction per metre, at least.
    pub density: f32,
    /// The form of the veil that thickens over it in the middle layer;
    /// none: the middle layer stays as it is.
    pub veil: Option<CloudForm>,
}

impl Deck {
    /// This deck sinking, thinning and turning into `to` by `share`: one
    /// weather's deck becoming the next one's. How far its veil has gone is
    /// the caller's ([`crate::WeatherLook::close`]).
    pub(super) fn turned(&self, to: &Deck, share: f32) -> Deck {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Deck {
            form: self.form.turned(&to.form, share),
            base: mix(self.base, to.base),
            thickness: mix(self.thickness, to.thickness),
            density: mix(self.density, to.density),
            veil: match (self.veil, to.veil) {
                (Some(a), Some(b)) => Some(a.turned(&b, share)),
                (a, b) => a.or(b),
            },
        }
    }
}

/// The stuff of a weather's air: what its fog is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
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
    /// How unevenly it lies, and the size of its patches in metres
    /// ([`crate::FogPatches`]): banks of mist, a shower's curtains, a
    /// sandstorm's billows.
    pub patches: f32,
    pub patch_size: f32,
}

/// What falls or blows in a weather, as particles: how they look and move
/// at the weather's intensity 1, and how they grow with what falls (the
/// amount drawn over the amount at intensity 1,
/// `og_env::weather::WeatherForm::amount`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fall {
    /// Particles a cubic metre, and the power of the amount they multiply
    /// by (rain's 0.7: its cross-section grows as its extinction does).
    pub count: f32,
    pub count_power: f32,
    /// How far from the camera they are drawn at most, in metres: farther,
    /// they are thinner than a pixel and the weather's fog draws them (0:
    /// as far as the weather's region).
    pub reach: f32,
    /// How fast they fall (m/s) and the power of the amount it grows by. 0:
    /// they blow level in a slab over the ground, `slab` metres its half
    /// height.
    pub speed: f32,
    pub speed_power: f32,
    pub slab: f32,
    /// Their drag: how soon they take the wind's speed.
    pub drag: f32,
    /// Their width (m), as a range, and the power of the amount it grows
    /// by.
    pub size: [f32; 2],
    pub size_power: f32,
    /// Their colour and opacity.
    pub color: [f32; 4],
    /// The shares of a particle's life it fades in over and fades out from.
    pub fade: [f32; 2],
    /// How the air's eddies carry them.
    pub noise: ParticleNoise,
    /// Which way they scatter the light they stand in (Henyey-Greenstein g).
    pub phase: f32,
    /// The streak a camera's exposure draws of each (s; 0: a round
    /// particle, turning as it falls).
    pub streak: f32,
    /// How long one lives at most (s).
    pub life: f32,
}

/// What a weather is made of. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherBody {
    /// The deck it falls from: none for what hangs in the air under any
    /// sky (clear air, dust, sand).
    pub deck: Option<Deck>,
    /// The form of the towers its lightning builds into the low layer
    /// ([`crate::Clouds::storm`]); none: its lightning comes from the
    /// clouds as they are.
    pub towers: Option<CloudForm>,
    pub air: Air,
    /// What falls in it (a weather whose `og_env::weather::WeatherForm` has
    /// a fall).
    pub fall: Option<Fall>,
}

/// Rain at `rate` mm an hour: its median drop's diameter in millimetres
/// (Marshall and Palmer, 1948) and that drop's terminal speed in m/s
/// (Atlas, Srivastava and Sekhon, 1973): 1.2 mm falling 4.7 m/s at 4 mm an
/// hour, 1.6 mm falling 6 m/s at 16.
fn raindrop(rate: f32) -> (f32, f32) {
    let d = 0.89 * rate.max(0.1).powf(0.21);
    (d, (9.65 - 10.3 * (-0.6 * d).exp()).max(2.0))
}

/// Raindrops' streaks a cubic metre in a rain of 25 mm an hour. Each
/// stands for many drops and carries their cross-section (a streak 2 mm
/// wide, a quarter metre long, about two thirds of it opaque: 3.4 cm²), so
/// together they carry a heavy rain's, about 14 cm² a cubic metre in
/// Marshall and Palmer's drop sizes (1948); the cross-section, as the
/// rain's extinction, grows as the rate's 0.7th power.
const RAIN_STREAKS: f32 = 4.0;

/// Rain of `rate` mm an hour at intensity 1, drawn to `reach` metres, its
/// drops' fall growing by `speed_power` of the rate: the rate's median drop
/// ([`raindrop`]), streaked by a film camera's exposure (a 180 degree
/// shutter at 24 frames a second, 1/48 s).
fn rain(rate: f32, reach: f32, speed_power: f32) -> Fall {
    let (d, speed) = raindrop(rate);
    Fall {
        count: RAIN_STREAKS * (rate / 25.0).powf(0.7),
        count_power: 0.7,
        reach,
        speed,
        speed_power,
        slab: 0.0,
        drag: 1.0,
        size: [0.0007 * d, 0.0013 * d],
        size_power: 0.21,
        // A drop is a lens onto everything round it: it shines with
        // the light it stands in (Garg and Nayar, 2006), faint
        // against a bright sky, clear against dark ground, coloured
        // by the lamps it passes at night.
        color: [0.85, 0.88, 0.95, 1.0],
        fade: [0.08, 0.9],
        noise: ParticleNoise::default(),
        phase: 0.8,
        streak: 1.0 / 48.0,
        life: 4.0,
    }
}

/// Puffs of dust low over the ground, flying with the wind: `count` a
/// cubic metre in air a kilometre thick, in a slab `slab` metres its half
/// height.
fn dust(kind: WeatherKind, count: f32, slab: f32, size: [f32; 2], color: [f32; 4]) -> Fall {
    let form = kind.form();
    Fall {
        count: count * form.amount(&form.facts(1.0)),
        count_power: 1.0,
        reach: 0.0,
        speed: 0.0,
        speed_power: 0.0,
        slab,
        drag: 0.6,
        size,
        size_power: 0.0,
        color,
        fade: [0.3, 0.3],
        noise: ParticleNoise {
            strength: 0.8,
            frequency: 0.2,
            scroll: 0.4,
        },
        phase: 0.3,
        streak: 0.0,
        life: 4.0,
    }
}

impl WeatherBody {
    /// Clear air: no deck, no towers, a haze of water droplets, nothing
    /// falling.
    pub const CLEAR: WeatherBody = WeatherBody {
        deck: None,
        towers: None,
        air: Air {
            albedo: Vec3::new(0.9, 0.92, 0.95),
            phase: 0.6,
            ground: 0.0,
            depth: 0.0,
            sky: 0.5,
            patches: 0.0,
            patch_size: 40.0,
        },
        fall: None,
    };

    /// What `kind` is made of.
    pub fn of(kind: WeatherKind) -> WeatherBody {
        WeatherBody {
            deck: deck(kind),
            // Lightning builds cumulonimbus, whatever it strikes from.
            towers: Some(CloudKind::Cumulonimbus.form()),
            air: air(kind),
            fall: fall(kind),
        }
    }
}

/// The deck `kind` falls from.
fn deck(kind: WeatherKind) -> Option<Deck> {
    let deck = |kind: CloudKind, base: f32, thickness: f32, density: f32, veil: bool| Deck {
        form: kind.form(),
        base,
        thickness,
        density,
        // Over a rain or snow deck the middle layer thickens into
        // altostratus.
        veil: veil.then(|| CloudKind::Altostratus.form()),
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
fn air(kind: WeatherKind) -> Air {
    let air =
        |albedo: Vec3, phase: f32, ground: f32, depth: f32, sky: f32, patches: [f32; 2]| Air {
            albedo,
            phase,
            ground,
            depth,
            sky,
            patches: patches[0],
            patch_size: patches[1],
        };
    match kind {
        WeatherKind::Clear | WeatherKind::Fair | WeatherKind::Cloudy | WeatherKind::Overcast => {
            WeatherBody::CLEAR.air
        }
        // Radiation fog: the lowest tens of metres, the sky white through it.
        WeatherKind::Fog => air(Vec3::splat(0.95), 0.6, 0.85, 40.0, 0.9, [0.45, 45.0]),
        WeatherKind::Drizzle => air(Vec3::splat(0.93), 0.7, 0.3, 80.0, 0.6, [0.3, 60.0]),
        WeatherKind::Rain | WeatherKind::Storm => {
            air(Vec3::new(0.9, 0.91, 0.93), 0.7, 0.0, 0.0, 0.6, [0.4, 50.0])
        }
        WeatherKind::Snow => air(Vec3::splat(0.95), 0.5, 0.0, 0.0, 0.7, [0.35, 50.0]),
        // Blowing snow fills the lowest metres thickest.
        WeatherKind::Blizzard => air(Vec3::splat(0.95), 0.5, 0.5, 30.0, 0.85, [0.6, 30.0]),
        WeatherKind::Dust => air(Vec3::new(0.85, 0.7, 0.5), 0.6, 0.5, 50.0, 0.85, [0.5, 35.0]),
        WeatherKind::Sandstorm => air(
            Vec3::new(0.8, 0.62, 0.42),
            0.6,
            0.6,
            80.0,
            0.95,
            [0.6, 45.0],
        ),
    }
}

/// What falls in `kind`, at its intensity 1.
fn fall(kind: WeatherKind) -> Option<Fall> {
    Some(match kind {
        WeatherKind::Clear
        | WeatherKind::Fair
        | WeatherKind::Cloudy
        | WeatherKind::Overcast
        | WeatherKind::Fog => return None,
        // Drops a fifth to under half a millimetre, falling 1.2 m/s
        // (Gunn and Kinzer, 1949): tens of thousands a cubic metre,
        // each streak here standing for many, seen only near (a
        // 0.3 mm drop is a hundredth of a pixel at 4 m), eddying on
        // the air as much as they fall.
        WeatherKind::Drizzle => Fall {
            count: 40.0 * 0.3 / 0.3,
            count_power: 1.0,
            reach: 4.0,
            speed: 1.2,
            speed_power: 0.0,
            slab: 0.0,
            drag: 1.0,
            size: [0.0002, 0.00045],
            size_power: 0.0,
            color: [0.85, 0.88, 0.95, 0.7],
            fade: [0.15, 0.8],
            noise: ParticleNoise {
                strength: 0.6,
                frequency: 0.8,
                scroll: 0.6,
            },
            phase: 0.8,
            streak: 1.0 / 48.0,
            life: 6.0,
        },
        // (The median drop's fall from a quarter of the rate here to four
        // times it, within a fiftieth, as a power of the rate.)
        WeatherKind::Rain => rain(4.0, 10.0, 0.164),
        // A storm's larger drops show a little farther.
        WeatherKind::Storm => rain(12.0, 12.0, 0.145),
        // Flakes falling a metre a second, larger aggregates the
        // heavier it snows (9 cm at 1 mm an hour, a quarter as wide again
        // at twice the rate), drifting on the gusts.
        WeatherKind::Snow => Fall {
            count: 0.85,
            count_power: 1.0,
            reach: 0.0,
            speed: 1.0,
            speed_power: 0.0,
            slab: 0.0,
            drag: 0.8,
            size: [0.75 * (0.06 + 0.03), 1.25 * (0.06 + 0.03)],
            size_power: 0.3,
            color: [0.95, 0.95, 0.95, 0.9],
            fade: [0.1, 0.85],
            noise: ParticleNoise {
                strength: 1.4,
                frequency: 0.35,
                scroll: 0.25,
            },
            phase: 0.3,
            streak: 0.0,
            life: 7.0,
        },
        // Fine flakes and ice broken by the gale, flying level in
        // streaks of the exposure, filling the nearest ten metres.
        WeatherKind::Blizzard => Fall {
            count: 3.0 * 1.5,
            count_power: 1.0,
            reach: 10.0,
            speed: 1.0,
            speed_power: 0.0,
            slab: 0.0,
            drag: 0.8,
            size: [0.012, 0.025],
            size_power: 0.0,
            color: [0.95, 0.95, 0.97, 0.9],
            fade: [0.1, 0.85],
            noise: ParticleNoise {
                strength: 3.0,
                frequency: 0.5,
                scroll: 1.0,
            },
            phase: 0.3,
            streak: 1.0 / 48.0,
            life: 7.0,
        },
        WeatherKind::Dust => dust(kind, 0.25, 1.5, [0.15, 0.45], [0.78, 0.62, 0.44, 0.22]),
        // A sandstorm's wall of larger, thicker puffs some ten metres deep.
        WeatherKind::Sandstorm => dust(kind, 0.06, 5.0, [0.4, 1.2], [0.8, 0.64, 0.45, 0.35]),
    })
}
