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
//! **The flight.** The jet falls freely from the lip, `y = −g t² / 2`; it
//! flies straight from the lip to the point it lands ([`Jet::toward`]),
//! whichever way the channel below runs on. Continuity thins it as it speeds up (`h = q / v`, `q` the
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
//! length (the glassy brink) nor before the water falls at [`WHITENS`], so a
//! low step's stays the river's own clear water most of its way down, all of
//! it by the break-up length. Past it the
//! sheet is strands and drops ([`Jet::torn`]), drops alone by twice it.

use glam::{Vec3, Vec3Swizzles};
use og_env::river::{Fall, River, RiverPoint, bank_profile};

pub(super) const G: f32 = 9.81;
/// How far a falling jet's faces open per metre fallen, either side.
const SPREAD: f32 = 0.035;
/// The share of the break-up length a jet falls glassy, before its surface
/// disturbances break through and it takes air: a natural stream's
/// turbulence (some 5 to 8 % of its speed) breaks it within a few per cent
/// of that length (Ervine & Falvey 1987, their jets at such turbulence).
const ONSET: f32 = 0.03;
/// The speed a jet's faces take air from (m/s): its turbulence draws bubbles
/// in against surface tension from some 0.27 m/s on (`v' > √(8σ / ρd)`, Ervine
/// & Falvey 1987), 6.5 % of this.
const WHITENS: f32 = 4.2;
/// The share of the break-up length over which the faces' aerated layers
/// thicken to two thirds of the jet.
const AERATING: f32 = 0.35;
/// The brink depth over the critical depth (Rouse 1936).
const BRINK: f32 = 0.715;
/// How many critical depths upstream of the lip the drawdown begins.
const DRAWDOWN: f32 = 4.0;
/// How far the lip's rock stands over and under its mean level, in the
/// water's depths mid-stream: a natural lip is boulders and ledges, not a
/// weir's crest, so the water goes over it in threads of unequal depth and
/// here and there not at all.
const CREST: f32 = 2.0;

/// How high (m, the course's frame) the surface of the `water` a river is
/// solved to at its lip leaves it, over the bed it has there.
pub(crate) fn brink_level(water: &RiverPoint) -> f32 {
    let q = water.depth * water.velocity.length();
    let brink = (BRINK * (q * q / G).cbrt()).min(water.depth);
    water.level - water.depth + brink
}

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
    /// What a river solved to its lip tells of it.
    pub solved: Option<Solved>,
}

/// The equal widths of a lip what runs over it is told in, left to right.
const STRIPS: usize = 32;
/// The seconds what a solved river tells of a fall is eased over, so that its
/// waves do not shake the fall's whole body.
const EASES: f32 = 0.5;

/// How a solved river runs over a fall's lip and stands under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Solved {
    /// The discharge over each strip of its lip over the mid-stream's (`q`).
    over: [f32; STRIPS],
    /// The level of the pool it lands in (m, the course's frame).
    pub pool: f32,
}

impl Solved {
    /// Of `fall` in `course` now, None where the water is not solved to its
    /// lip.
    pub(super) fn of(course: &River, jet: &Jet) -> Option<Solved> {
        let fall = &jet.fall;
        let (flow, strips) = course.outflow(fall.point)?;
        let volume = strips.iter().sum::<f32>();
        let scale = if volume > 0.0 {
            // Its mean discharge a metre over the mid-stream's, each strip's
            // share of the volume over an equal one.
            flow / (fall.width * jet.q) * strips.len() as f32 / volume
        } else {
            0.0
        };
        let each = strips.len() as f32 / STRIPS as f32;
        let over = std::array::from_fn(|i| {
            let (lo, hi) = (i as f32 * each, (i + 1) as f32 * each);
            let part = |k: usize| strips[k] * (hi.min((k + 1) as f32) - lo.max(k as f32));
            let within = lo as usize..(hi.ceil() as usize).min(strips.len());
            within.map(part).sum::<f32>() * scale / each
        });
        let below = fall.point + 1..(fall.point + 6).min(course.points().len() - 1);
        let lands = fall.foot.xz() + 0.5 * fall.heading;
        let water = course.on_reach(lands, below).filter(|w| w.dry.is_none());
        Some(Solved {
            over,
            pool: water.map_or(fall.foot.y, |w| w.level),
        })
    }

    /// This on its way to `now`, `dt` seconds on.
    pub(super) fn eased(&self, now: &Solved, dt: f32) -> Solved {
        let t = 1.0 - (-dt.max(0.0) / EASES).exp();
        let ease = |a: f32, b: f32| a + (b - a) * t;
        Solved {
            over: std::array::from_fn(|i| ease(self.over[i], now.over[i])),
            pool: ease(self.pool, now.pool),
        }
    }

    /// Whether a curtain made for this still shows `other`: no strip's water
    /// off by a tenth of the mid-stream's, nor its pool by 2 cm.
    pub(super) fn shows(&self, other: &Solved) -> bool {
        let mut strips = self.over.iter().zip(&other.over);
        strips.all(|(a, b)| (a - b).abs() <= 0.1) && (self.pool - other.pool).abs() <= 0.02
    }

    /// The discharge over the lip at `across` over the mid-stream's.
    fn share(&self, across: f32) -> f32 {
        let x = (0.5 + 0.5 * across) * STRIPS as f32 - 0.5;
        let i = x.floor();
        let strip = |i: f32| self.over[i.clamp(0.0, (STRIPS - 1) as f32) as usize];
        strip(i) + (strip(i + 1.0) - strip(i)) * (x - i)
    }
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
            solved: None,
        }
    }

    /// The level its water lands at (m, the course's frame).
    pub(super) fn pool(&self) -> f32 {
        self.solved.map_or(self.fall.foot.y, |s| s.pool)
    }

    /// The metres it falls (0 for a fall that does not drop).
    pub(super) fn drop(&self) -> f32 {
        self.fall.drop().max(0.0)
    }

    /// Which way it flies (unit, level): the channel's below where it falls
    /// plumb.
    pub(super) fn toward(&self) -> Vec3 {
        let f = &self.fall;
        let run = (f.foot - f.lip).with_y(0.0);
        run.try_normalize()
            .unwrap_or_else(|| f.heading.extend(0.0).xzy().normalize_or(Vec3::X))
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
        let run = f.foot.xz() - f.lip.xz();
        let plan = f.lip.xz() + run * s;
        let sink = self.depth - 0.5 * self.brink;
        let y = f.lip.y - self.drop() * s * s - sink * (1.0 - s).max(0.0);
        let dy = -2.0 * self.drop() * s + if s < 1.0 { sink } else { 0.0 };
        let v = Vec3::new(run.x, dy, run.y);
        let forward = v.try_normalize().unwrap_or(Vec3::NEG_Y);
        (Vec3::new(plan.x, y, plan.y), forward)
    }

    /// Its speed `t` seconds after it left the brink (m/s).
    pub(super) fn speed(&self, t: f32) -> f32 {
        self.launch().hypot(G * t)
    }

    /// The water's depth over the lip at `across` (-1 its left bank, 1 its
    /// right) over its depth mid-stream: shallowing to the banks as the
    /// channel does ([`bank_profile`]), and deeper and shallower by
    /// [`CREST`] where the lip's rock stands lower and higher, 0 where it
    /// stands out of the water. The rock is the fall's own (its `hash`) and
    /// stays where it is. Where the river is solved to the lip, what runs over
    /// it tells.
    pub(super) fn lip_depth(&self, across: f32) -> f32 {
        if let Some(solved) = &self.solved {
            return solved.share(across).cbrt().powi(2);
        }
        let octave = |x: f32, salt: u64| {
            let x0 = x.floor();
            let f = x - x0;
            let s = f * f * (3.0 - 2.0 * f);
            let lattice = |i: f32| {
                let h = og_core::hash::mix64(
                    og_core::hash::mix64(self.hash ^ salt) ^ (i as i64 as u64),
                );
                og_core::hash::unit24_of64(h) * 2.0 - 1.0
            };
            lattice(x0) + (lattice(x0 + 1.0) - lattice(x0)) * s
        };
        // Boulders and ledges a metre or two across, cobbles on them.
        let x = across * 0.5 * self.fall.width;
        let rock = 0.55 * octave(x / 1.7, 0x11)
            + 0.3 * octave(x / 0.6, 0x23)
            + 0.15 * octave(x / 0.22, 0x37);
        bank_profile(across.clamp(-1.0, 1.0)) * (1.0 + CREST * rock).max(0.0)
    }

    /// The discharge over the lip at `across` over the discharge
    /// mid-stream (`q`): water this much shallower runs this much slower
    /// to the brink and passes it at its critical depth, so the discharge
    /// goes as the depth's power 3/2 (`q = √g y_c^{3/2}`).
    pub(super) fn share(&self, across: f32) -> f32 {
        let d = self.lip_depth(across);
        d * d.sqrt()
    }

    /// How much higher than the mid-stream's the middle of a thread leaves
    /// the lip whose depth over it is `depth` of the mid-stream's (m): the
    /// water above the lip is level, so its rock stands that much higher,
    /// and it passes the brink at its own brink depth over it.
    pub(super) fn thread_rise(&self, depth: f32) -> f32 {
        (1.0 - depth) * (self.depth - 0.5 * self.brink)
    }

    /// Its thickness after `fallen` metres, the middle of the jet at `speed`
    /// there, where `share` of the mid-stream discharge falls (m): the clear
    /// water continuity leaves, its faces opened by the air.
    pub(super) fn thickness(&self, speed: f32, fallen: f32, share: f32) -> f32 {
        // Its depth over the lip as a share of the mid-stream's, and its
        // own speed: it left the brink that much slower (`√(g y)`) and
        // gains what the middle gains.
        let depth = share.cbrt().powi(2);
        let launch = self.launch();
        let own = (speed * speed - launch * launch * (1.0 - depth))
            .max(1e-6)
            .sqrt();
        (self.q * share / own).min(self.depth * depth)
            + 2.0 * SPREAD * fallen * share.min(1.0).sqrt()
    }

    /// Its half width after `fallen` metres (m).
    pub(super) fn half_width(&self, fallen: f32) -> f32 {
        0.5 * self.fall.width + SPREAD * fallen
    }

    /// The break-up length where `share` of the mid-stream discharge falls
    /// (m of fall): a thin sheet tears sooner.
    fn break_up_of(&self, share: f32) -> f32 {
        (self.break_up * share.powf(0.32)).max(0.05)
    }

    /// The two lengths of [`Jet::air`] where `share` of the mid-stream
    /// discharge falls (m of fall): what it falls glassy, and over what its
    /// aerated layers then thicken.
    pub(super) fn air_lengths(&self, share: f32) -> [f32; 2] {
        let break_up = self.break_up_of(share);
        let depth = share.cbrt().powi(2);
        let launch = self.launch();
        let faster = (WHITENS * WHITENS - launch * launch) / (2.0 * G);
        // A shallow thread breaks through the sooner.
        let onset = (ONSET * break_up).max(faster * depth.min(1.0));
        [onset, (AERATING * (1.0 - ONSET) * break_up).max(1e-3)]
    }

    /// The share of its thickness aerated after `fallen` metres where
    /// `share` of the mid-stream discharge falls (0 to 1).
    pub(super) fn air(&self, fallen: f32, share: f32) -> f32 {
        let [onset, over] = self.air_lengths(share);
        let x = (fallen - onset).max(0.0) / over;
        1.0 - (-x * x).exp()
    }

    /// How far it has torn from a sheet into strands and drops after
    /// `fallen` metres where `share` of the mid-stream discharge falls: 0
    /// to its break-up length, 1 by twice it.
    pub(super) fn torn(&self, fallen: f32, share: f32) -> f32 {
        let break_up = self.break_up_of(share);
        let x = ((fallen - break_up) / break_up).clamp(0.0, 1.0);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the river is solved to its lip, a fall is as much water as runs
    /// over it, and none where none does.
    #[test]
    fn a_solved_fall_is_the_water_that_runs_over_its_lip() {
        let points = [
            Vec3::new(0.0, 2.0, -30.0),
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(0.0, 1.0, 0.5),
            Vec3::new(0.0, 1.0, 40.0),
        ];
        let mut river = River::new(&points, 5.0, 0.6).expect("a river");
        for _ in 0..120 {
            river.advance(1.0 / 60.0);
        }
        let mut jet = Jet::new(river.falls()[0]);
        let solved = Solved::of(&river, &jet).expect("solved to its lip");
        jet.solved = Some(solved);
        let (flow, _) = river.outflow(jet.fall.point).expect("solved");
        let n = 4096;
        let over: f32 = (0..n)
            .map(|k| jet.share((2 * k + 1) as f32 / n as f32 - 1.0))
            .sum::<f32>()
            * jet.q
            * jet.fall.width
            / n as f32;
        assert!(
            flow > 0.0 && (over - flow).abs() < 0.03 * flow,
            "{over} of {flow}"
        );
        jet.solved = Some(Solved {
            over: [0.0; STRIPS],
            ..solved
        });
        assert_eq!(jet.share(0.3), 0.0);
        assert!(super::super::mist::blobs(&jet, 1.0, true).is_empty());

        // Water only over the first bank of a +Z jet lands on the +X
        // side, not at the course's nominal centre or the opposite bank.
        jet.solved = Some(Solved {
            over: std::array::from_fn(|i| if i < STRIPS / 4 { 1.0 } else { 0.0 }),
            ..solved
        });
        let clouds = super::super::mist::blobs(&jet, 1.0, true);
        assert!(!clouds.is_empty());
        assert!(clouds.iter().all(|b| b.centre[0] > 0.0));
    }
}
