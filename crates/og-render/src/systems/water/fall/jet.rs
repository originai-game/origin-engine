//! A fall's jet ([`og_env::river::Fall`]): where the water flies from its
//! lip to its pool, how thick and wide it is on the way, how much air it
//! has taken and where it tears into drops.
//!
//! **The brink.** Water running to a free overfall draws down over the
//! last few critical depths before the lip and leaves it at the brink depth,
//! `y_b = 0.715 y_c` of the critical depth `y_c = (q² / g)^⅓` (Rouse,
//! *Discharge characteristics of the free overfall*, Civil Engineering 6,
//! 1936; the drawdown from about 4 `y_c` upstream, Hager, *Hydraulics of
//! plane free overfall*, J. Hydraul. Eng. 109, 1983). A torrent whose depth
//! is already under that leaves at its own depth.
//!
//! **The flight.** The jet falls freely from the lip, `y = −g t² / 2`; its
//! plan is a quadratic from the lip to the point it lands, its tangent
//! there the fall's heading, so it lands running the way the channel below
//! it runs. Continuity thins it as it speeds up (`h = q / v`, `q` the
//! discharge per metre of width, `v` its speed from the brink's), and the
//! air it takes spreads it: a falling jet's outer edge opens at some 3 to 4
//! per cent of its fall at the turbulence of natural streams (Ervine &
//! Falvey, *Behaviour of turbulent water jets in the atmosphere and in
//! plunge pools*, Proc. ICE 83, 1987), here [`SPREAD`] either side.
//!
//! **The air.** The jet's surface disturbances grow from the brink; once
//! they break its surface it entrains air at both faces, the aerated layer
//! eating inward until no clear core is left, which Ervine & Falvey find at
//! the break-up length `6 q^0.32` m (Horeni 1956, as cited by Chanson,
//! *Hydraulics of Open Channel Flow*, 2004, §6.2). [`Jet::air`] is the
//! share of the thickness aerated: none over the first [`ONSET`] of that
//! length (the glassy brink), all of it by the break-up length. Past it the
//! sheet is strands and drops ([`Jet::torn`]), drops alone by twice it.

use glam::{Vec2, Vec3, Vec3Swizzles};
use og_env::river::Fall;

pub(super) const G: f32 = 9.81;
/// How far a falling jet's faces open per metre fallen, either side.
const SPREAD: f32 = 0.035;
/// The share of the break-up length a jet falls glassy, before its surface
/// disturbances break through and it takes air: a natural stream's
/// turbulence (some 5 to 8 % of its speed) breaks it within a few per cent
/// of that length (Ervine & Falvey 1987, their jets at such turbulence).
const ONSET: f32 = 0.03;
/// The share of the break-up length over which the faces' aerated layers
/// thicken to two thirds of the jet.
const AERATING: f32 = 0.35;
/// The brink depth over the critical depth (Rouse 1936).
const BRINK: f32 = 0.715;
/// How many critical depths upstream of the lip the drawdown begins.
const DRAWDOWN: f32 = 4.0;

/// One fall's jet. See the module documentation.
#[derive(Clone, Copy, Debug)]
pub(super) struct Jet {
    pub fall: Fall,
    /// The seconds it takes to fall from the lip to its pool's level.
    pub time: f32,
    /// The discharge per metre of width (m²/s).
    pub q: f32,
    /// The water's depth running to the lip, and at the brink (m).
    pub depth: f32,
    pub brink: f32,
    /// The critical depth (m).
    pub critical: f32,
    /// The break-up length (m of fall).
    pub break_up: f32,
    /// The fall's own number in 0 to 1, from where its lip stands: the
    /// pattern of its water and its spray are its own.
    pub seed: f32,
    /// The same as a whole hash.
    pub hash: u64,
}

impl Jet {
    pub(super) fn new(fall: Fall) -> Jet {
        let drop = fall.drop().max(1e-3);
        let depth = fall.depth.max(0.02);
        let q = depth * fall.speed.max(0.1);
        let critical = (q * q / G).cbrt();
        let hash = fall
            .lip
            .to_array()
            .iter()
            .chain(&fall.foot.to_array())
            .fold(0x5fa1_1c0d_u64, |h, x| {
                og_core::hash::mix64(h ^ u64::from(x.to_bits()))
            });
        Jet {
            fall,
            time: (2.0 * drop / G).sqrt(),
            q,
            depth,
            brink: (BRINK * critical).min(depth),
            critical,
            break_up: 6.0 * q.powf(0.32),
            seed: og_core::hash::unit24_of64(hash).min(0.999),
            hash,
        }
    }

    /// The metres it falls (0 for a fall that does not drop).
    pub(super) fn drop(&self) -> f32 {
        self.fall.drop().max(0.0)
    }

    /// Its speed leaving the brink (m/s).
    pub(super) fn launch(&self) -> f32 {
        self.q / self.brink
    }

    /// How far upstream of the lip the water starts drawing down (m).
    pub(super) fn brink_run(&self) -> f32 {
        (DRAWDOWN * self.critical).max(0.05)
    }

    /// The water's level over the bed `d` metres upstream of the lip, as it
    /// draws down to the brink depth (m).
    pub(super) fn drawdown(&self, d: f32) -> f32 {
        let x = 1.0 - (d / self.brink_run()).clamp(0.0, 1.0);
        self.depth - (self.depth - self.brink) * x * x
    }

    /// Where the jet's middle is a share `s` of its flight on (0 the lip, 1
    /// its pool's level, past 1 under it), and its velocity's direction.
    /// The middle starts half the brink depth over the lip's bed and meets
    /// the course's landing point at 1.
    pub(super) fn at(&self, s: f32) -> (Vec3, Vec3) {
        let f = &self.fall;
        let (a, c) = (f.lip.xz(), f.foot.xz());
        let run = a.distance(c);
        // The control point half a run back from the landing along the
        // heading: the plan's tangent there is the heading.
        let b = c - f.heading * (0.5 * run);
        let plan = a * (1.0 - s) * (1.0 - s) + b * 2.0 * s * (1.0 - s) + c * s * s;
        let dplan: Vec2 = (b - a) * 2.0 * (1.0 - s) + (c - b) * 2.0 * s;
        let sink = self.depth - 0.5 * self.brink;
        let y = f.lip.y - self.drop() * s * s - sink * (1.0 - s).max(0.0);
        let dy = -2.0 * self.drop() * s + if s < 1.0 { sink } else { 0.0 };
        let v = Vec3::new(dplan.x, dy, dplan.y);
        let forward = v.try_normalize().unwrap_or(Vec3::NEG_Y);
        (Vec3::new(plan.x, y, plan.y), forward)
    }

    /// Its speed `t` seconds after it left the brink (m/s).
    pub(super) fn speed(&self, t: f32) -> f32 {
        self.launch().hypot(G * t)
    }

    /// Its thickness at `speed` after `fallen` metres (m): the clear water
    /// continuity leaves, its faces opened by the air.
    pub(super) fn thickness(&self, speed: f32, fallen: f32) -> f32 {
        (self.q / speed.max(1e-3)).min(self.depth) + 2.0 * SPREAD * fallen
    }

    /// Its half width after `fallen` metres (m).
    pub(super) fn half_width(&self, fallen: f32) -> f32 {
        0.5 * self.fall.width + SPREAD * fallen
    }

    /// The share of its thickness aerated after `fallen` metres (0 to 1).
    pub(super) fn air(&self, fallen: f32) -> f32 {
        let onset = ONSET * self.break_up;
        let x = (fallen - onset).max(0.0) / (AERATING * (self.break_up - onset)).max(1e-3);
        1.0 - (-x * x).exp()
    }

    /// How far it has torn from a sheet into strands and drops after
    /// `fallen` metres: 0 to its break-up length, 1 by twice it.
    pub(super) fn torn(&self, fallen: f32) -> f32 {
        let x = ((fallen - self.break_up) / self.break_up).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }

    /// Its half width where it lands (m).
    pub(super) fn landing(&self) -> f32 {
        self.half_width(self.drop())
    }

    /// The speed it strikes its pool at (m/s).
    pub(super) fn impact(&self) -> f32 {
        self.speed(self.time)
    }

    /// How much of it shatters where it strikes (0 to 1): a plunging jet
    /// entrains air from about 1 m/s (Ervine & Falvey 1987) but tears into
    /// drops only once its surface turbulence beats its tension, a few m/s
    /// on; one that has fallen 4 m or more (9 m/s) strikes as spray.
    pub(super) fn shatter(&self) -> f32 {
        let x = ((self.impact() - 3.0) / 6.0).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }

    /// The radius its aerated water boils over in its pool (m): a plunging
    /// jet's bubble plume reaches out some quarter of its fall around its
    /// impact before the bubbles rise out (Chanson 1997, ch. 6), a low
    /// step's no less than its own width.
    pub(super) fn pool_radius(&self) -> f32 {
        let radius = self.landing() + 0.25 * self.drop().min(16.0);
        radius.max(self.fall.width * 0.5 + 0.5)
    }
}
