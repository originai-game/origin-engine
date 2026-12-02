//! The aurora (og.Aurora): curtains of emission in the upper atmosphere,
//! drawn by the sky pass over the procedural sky and under the clouds.
//!
//! After Lawlor & Genetti, "Interactive Volume Rendering Aurora on the
//! GPU" (Journal of WSCG 19, 2011, pp. 25–32): the display is emissive and
//! factors into the electron flux into each curtain's sheet and a
//! height-dependent energy deposition function. Here, as there:
//! - the curtains' paths are curves along the auroral oval (the paper's
//!   splines), folded by travelling waves ([`curtains`]);
//! - their small-scale complexity comes from a 2D Stam stable-fluids
//!   simulation of the Kelvin–Helmholtz instability of a thin sheared
//!   sheet, run in a long periodic strip and wrapped along each curve
//!   (the paper's section 2), whose early steps give quiet arcs and later
//!   ones the curls of an active display ([`Aurora::activity`]);
//! - the deposition is the Lazarev model (Lummerzheim 1992, as the paper
//!   uses it) over the U.S. Standard Atmosphere 1976 (public domain),
//!   pre-evaluated into a table by altitude and the precipitation's
//!   characteristic energy (section 2.1), summed over the spectrum.
//!
//! Unlike the paper the flux is never rasterised into a footprint image:
//! it lives in curtain space (along the curve, across its sheet). A view
//! ray's ground track, in the azimuthal equidistant map about the viewer,
//! is the straight line out from the viewer at the ray's azimuth, so the
//! sky's shader (`sky_aurora.wgsl`) meets each curtain's curve exactly
//! where that line crosses it and integrates the sheet there: the strip
//! read along and across the sheet, field-aligned rays a few hundred
//! metres apart drawn from the arc length, the table summed over the
//! heights the ray passes. Nothing is finer or coarser than the pixel
//! asks. The curves (quadratic B-splines) and, per azimuth, the segments
//! a ray may meet are made on the CPU each frame ([`map`]).
//!
//! The emission lines and their heights follow Whiter, Partamies,
//! Gustavsson & Kauristie, "The altitude of green OI 557.7 nm and blue
//! N₂⁺ 427.8 nm aurora", Ann. Geophys. 41, 1–12, 2023 (CC BY 4.0): both
//! peak at about 114 km; the prompt nitrogen bands (427.8 nm and the red
//! first positive band) follow the ionisation and light the lower border;
//! the green line is quenched below about 95 km; the red 630.0 nm line,
//! long-lived and quenched by collisions lower down, glows above 200 km
//! and is spread across the curtain by the time its atoms take to emit.
//! The lines' colours are their CIE 1931 2° colour matching values in
//! linear sRGB, desaturated into the gamut.
//!
//! Everything is a function of the frame's clock and the seed, so the
//! display is the same on every run and after a restore. Nothing in the
//! simulation reads it. Its texture is made the first frame with an
//! aurora: skies without one keep a 1×1 placeholder.

use glam::{Vec2, Vec3};

mod bins;
mod curtains;
mod emission;
mod light;
mod map;
mod strip;

use crate::QualityPreset;
use emission::{columns, cumulative, line_colors, table};
pub(crate) use map::AuroraMap;
use strip::{kh_strip, strip_atlas, strip_mean};

/// The vec4s of the frame uniform's aurora block (`frame.aurora`).
pub(crate) const AURORA_VEC4S: usize = 5;
/// The deposition table's rows (characteristic energies).
pub(crate) const TABLE_ROWS: u32 = 8;
/// The most curtains.
pub(crate) const MAX_CURTAINS: usize = 6;
/// How far out the curtains are drawn about the viewer, km: the top of a
/// curtain at 400 km is above the horizon out to about 2260 km.
const CURTAIN_REACH: f64 = 2300.0;
/// The table's altitude range, km.
const TABLE_BOTTOM: f64 = 80.0;
const TABLE_TOP: f64 = 400.0;
/// The table's first row's characteristic energy (keV) and the step
/// between rows in octaves.
const TABLE_E0: f64 = 0.5;
const TABLE_OCTAVES: f64 = 0.67;
/// The soft electrons' share of the energy flux and their characteristic
/// energy (keV), beside the primaries ([`emission::emission_rows_of`]).
const SOFT_SHARE: f64 = 0.1;
const SOFT_E0: f64 = 0.25;
/// The primaries' accelerating potential in units of the characteristic
/// energy at keV energies, the kappa index of their source and the scale
/// of its temperature that keeps their mean energy 2 e0
/// ([`emission::emission_rows_of`]).
const ACCELERATION: f64 = 1.6;
const KAPPA: f64 = 4.0;
const KAPPA_TEMPERATURE: f64 = 0.85;
/// The strip's cells along and across the curtain.
const STRIP_X: usize = 256;
const STRIP_Y: usize = 32;
/// The red line's spread across the curtain (km): its atoms drift for the
/// 110 s they take to emit.
const RED_SIGMA: f32 = 14.0;

/// An aurora over the scene. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aurora {
    /// How bright the display is (1: a bright display against a dark sky).
    pub intensity: f32,
    /// 0: quiet, smooth arcs; 0.5: folding, rayed curtains; 1: a substorm's
    /// breakup, curled and fragmented.
    pub activity: f32,
    /// How many arcs, one behind the other (1 to 6).
    pub curtains: u32,
    /// Where the arcs lie: a heading in degrees, about +y from +z towards +x
    /// (`og_core::facing`'s, as the DayNight azimuth).
    pub direction: f32,
    /// How far the first arc is from the world's origin over the ground,
    /// metres (0: overhead).
    pub distance: f32,
    /// The distance between successive arcs, metres.
    pub spread: f32,
    /// The precipitating electrons' characteristic energy, keV: soft
    /// (under 1) aurora are high, with red tops; hard (over 5) reach down
    /// with a pink-violet lower border.
    pub energy: f32,
    /// How fast the folds travel and the rays drift (1: as observed).
    pub speed: f32,
    pub seed: u32,
    /// The lines' colours (linear, their brightest channel 1): the oxygen
    /// green line, the oxygen red line and the nitrogen bands of the lower
    /// border. The defaults are the lines' spectral colours
    /// ([`Aurora::SPECTRAL`]); a camera's photograph renders them bluer.
    pub green: Vec3,
    pub red: Vec3,
    pub nitrogen: Vec3,
}

impl Default for Aurora {
    fn default() -> Self {
        Aurora {
            intensity: 1.0,
            activity: 0.4,
            curtains: 3,
            direction: 180.0,
            distance: 150_000.0,
            spread: 70_000.0,
            energy: 2.0,
            speed: 1.0,
            seed: 1,
            green: Aurora::SPECTRAL[0],
            red: Aurora::SPECTRAL[1],
            nitrogen: Aurora::SPECTRAL[2],
        }
    }
}

impl Aurora {
    /// The green line's, the red line's and the nitrogen bands' spectral
    /// colours ([`line_colors`], each scaled to its brightest channel).
    pub const SPECTRAL: [Vec3; 3] = [
        Vec3::new(0.29, 1.0, 0.0),
        Vec3::new(1.0, 0.0, 0.06),
        Vec3::new(0.57, 0.0, 1.0),
    ];
}

/// The overall scale from the table's units to the sky's radiance at
/// intensity 1: a bright display some 0.1–1 cd/m² at its brightest, a
/// thousand times the moonless sky behind it (times
/// [`crate::sky_physical::NIGHT_SCALE`], as the night's light).
const RADIANCE: f32 = 8.0e-7 * crate::sky_physical::NIGHT_SCALE;
/// The lines' column efficiencies, relative to the green line's, per unit
/// of deposited energy (Rees & Luckey 1974's ratios for electron aurora).
const EFFICIENCY_4278: f32 = 0.22;
const EFFICIENCY_1PG: f32 = 0.35;
const EFFICIENCY_6300: f32 = 5.0;

/// What the aurora costs at a graphics preset (`RenderQuality::sky`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AuroraBudget {
    /// Each curve's control points: the curves are as smooth at every
    /// row, a lower one follows the small folds less closely.
    pub points: usize,
    /// The samples across a curtain's sheet where a ray crosses it.
    pub samples: u32,
    /// The curves are made again every other frame.
    pub alternate: bool,
}

impl AuroraBudget {
    pub(crate) fn of(preset: QualityPreset) -> AuroraBudget {
        match preset {
            QualityPreset::Low => AuroraBudget {
                points: 192,
                samples: 2,
                alternate: true,
            },
            QualityPreset::Medium => AuroraBudget {
                points: 384,
                samples: 4,
                alternate: false,
            },
            QualityPreset::High => AuroraBudget {
                points: 768,
                samples: 8,
                alternate: false,
            },
        }
    }
}

impl Aurora {
    /// The half-width of the curtains' sheet, km: wider as curls grow,
    /// and wider again in a breakup, whose surges fill the sky.
    fn half_width(&self) -> f32 {
        let a = self.activity.clamp(0.0, 1.0);
        5.0 + 7.0 * a + 8.0 * smooth(0.75, 1.0, f64::from(a)) as f32
    }

    /// The strip's period along the curtain (km): its cells square.
    fn period(&self) -> f32 {
        self.half_width() * 2.0 * (STRIP_X / STRIP_Y) as f32
    }

    /// The strip's snapshot (0: the smooth sheet .. 3: the turbulent one).
    fn snapshot(&self) -> f32 {
        self.activity.clamp(0.0, 1.0) * 3.0
    }

    /// The red line's diffuse flux per unit of the sheet's: it carries the
    /// sheet's column (its dye, a Gaussian 1.5 cells wide of 32 across
    /// 2 hw) spread over [`RED_SIGMA`].
    fn red_scale(&self) -> f32 {
        let core = 1.5 * (2.0 * self.half_width() / STRIP_Y as f32) * std::f32::consts::PI.sqrt();
        core / (RED_SIGMA * (2.0 * std::f32::consts::PI).sqrt())
    }

    /// How strongly the field-aligned rays stand out: none on a quiet arc,
    /// a faint striation as it brightens, the rayed band of an active
    /// display by 0.5; the breakup's curls carry them on.
    fn rays(&self) -> f32 {
        0.75 * smooth(0.1, 0.55, f64::from(self.activity.clamp(0.0, 1.0))) as f32
    }

    /// The frame uniform's block on a planet of `radius_km`: [0] the
    /// strength (1 when on), on, the radius, the strip's snapshot; [1] the
    /// shell's bottom and top (km), the sheet's half-width and the strip's
    /// period (km); [2..5] the prompt nitrogen, green and red lines'
    /// colours times the intensity, w: the red line's spread (km), its
    /// flux's scale, the rays' contrast.
    pub(crate) fn gpu(&self, radius_km: f32) -> [[f32; 4]; AURORA_VEC4S] {
        let k = self.intensity.max(0.0) * RADIANCE;
        // Each line's strength from physics, its hue as chosen.
        let [n2, green, red] = line_colors();
        let hue = |c: Vec3| c.max(Vec3::ZERO) / c.max_element().max(1e-6);
        let (n2, green, red) = (
            hue(self.nitrogen) * n2.max_element(),
            hue(self.green) * green.max_element(),
            hue(self.red) * red.max_element(),
        );
        [
            [1.0, 1.0, radius_km, self.snapshot()],
            [
                TABLE_BOTTOM as f32,
                TABLE_TOP as f32,
                self.half_width(),
                self.period(),
            ],
            (n2 * k).extend(RED_SIGMA).to_array(),
            (green * k).extend(self.red_scale()).to_array(),
            (red * k).extend(self.rays()).to_array(),
        ]
    }
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        og_core::hash::splitmix64_next(&mut self.0)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Smooth 1D value noise in 0..1 of two octaves.
fn value_noise(seed: u64, x: f64) -> f64 {
    let lattice = |i: i64| SplitMix(seed ^ (i as u64).wrapping_mul(0x2545_f491_4f6c_dd1d)).unit();
    let octave = |x: f64| {
        let i = x.floor();
        let f = x - i;
        let f = f * f * (3.0 - 2.0 * f);
        lattice(i as i64) * (1.0 - f) + lattice(i as i64 + 1) * f
    };
    (octave(x) * 0.7 + octave(x * 2.7 + 17.0) * 0.3).clamp(0.0, 1.0)
}
