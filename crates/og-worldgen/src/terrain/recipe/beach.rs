//! The beach stage: a sandy shore along a land's waterline, as waves leave it.

use super::*;
use crate::edit::Shape;
use og_core::math::double::{exp, pow};
use og_core::math::smoothstep01;
use og_core::noise::Fbm;

/// A beach round a land, and the sea's floor off it. Lengths are metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Beach {
    /// The waterline, closed, the land inside it.
    pub outline: Shape,
    /// How steep the sand the waves run up is.
    pub slope: f32,
    /// How high over the sea they have heaped it.
    pub berm: f32,
    /// How far in from the waterline the sand goes over into the land.
    pub width: f32,
    /// How deep the water is a hundred metres out.
    pub depth: f32,
    pub seed: u32,
    /// What the sand is painted with.
    pub layer: Option<u32>,
}

/// How the back of a beach rises (rise over run).
const BACK: f64 = 0.012;
/// From one cusp along the waterline to the next (m), and how far they reach.
const CUSPS: [f64; 2] = [26.0, 1.1];

impl Beach {
    pub(super) fn check(&self) -> Result<(), String> {
        for (key, v, lo, hi) in [
            ("slope", self.slope, 0.01, 0.6),
            ("berm", self.berm, 0.0, 20.0),
            ("width", self.width, 1.0, 1e4),
            ("depth", self.depth, 0.1, 100.0),
        ] {
            if !(v.is_finite() && (lo..=hi).contains(&v)) {
                return Err(format!("{key}: expected a number in {lo}..={hi}, got {v}"));
            }
        }
        self.outline.check().map_err(|e| format!("outline: {e}"))
    }

    /// The sand's height over the sea `out` metres seaward of the waterline
    /// (below 0: inland).
    fn profile(&self, out: f64) -> f64 {
        let (slope, berm) = (f64::from(self.slope), f64::from(self.berm));
        if out <= 0.0 {
            // Up to the berm, rounded over at its top, and gently on.
            let (up, on) = (-out * slope, berm - out * BACK);
            let round = 0.35 * berm.max(0.1);
            let t = (0.5 + 0.5 * (on - up) / round).clamp(0.0, 1.0);
            return on + (up - on) * t - round * t * (1.0 - t);
        }
        // Dean's (1977) equilibrium profile: as deep as the distance to the
        // power of two thirds, begun where it is as steep as the sand above.
        let third = |x: f64| pow(x, 2.0 / 3.0);
        let a = f64::from(self.depth) / third(100.0);
        let from = (2.0 * a / (3.0 * slope)).powi(3);
        a * (third(from) - third(from + out))
    }
}

pub(super) struct BeachStage {
    pub(super) beach: Beach,
    pub(super) sea: f32,
    /// The lattice position of the terrain's centre.
    pub(super) origin: [f64; 2],
}

impl Stage for BeachStage {
    fn kind(&self) -> &'static str {
        "beach"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["heights"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["heights", "sand"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    fn params(&self, h: &mut StableHasher) {
        let b = &self.beach;
        b.outline.feed(h);
        float(h, &[b.slope, b.berm, b.width, b.depth, self.sea]);
        h.write_u32(b.seed);
        h.write_u64(self.origin[0].to_bits());
        h.write_u64(self.origin[1].to_bits());
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let (b, r, given) = (&self.beach, cx.region, i[0].f32()?);
        let ground = crate::analyse::inner(given, r);
        let noise = |own: u32, octaves: u32| Fbm {
            seed: b.seed ^ own,
            octaves,
            ..Fbm::default()
        };
        let (cusps, floor, edge) = (noise(0x6375, 2), noise(0x666c, 3), noise(0x6564, 3));
        let lines: Vec<usize> = (0..r.rows()).collect();
        let made = og_lanes::map(og_lanes::Site::Worldgen, &lines, 8, |&row| {
            (0..r.columns())
                .map(|col| {
                    let [x, z] = cx.lattice.position(r.index(col, row));
                    let (x, z) = (x - self.origin[0], z - self.origin[1]);
                    let given = ground.at(col, row);
                    let out = b.outline.distance(x, z);
                    let bend = CUSPS[1]
                        * f64::from(cusps.at_world(x / CUSPS[0], z / CUSPS[0]))
                        * exp(-out.abs() / 40.0);
                    let out = out + bend;
                    let width = f64::from(b.width);
                    // The land comes back over as much again as the sand lies,
                    // and where the sand ends wanders: plants hold it.
                    let inland = -out / width;
                    let land = smoothstep01((0.7 * (inland - 0.5)) as f32);
                    let edge = 0.45 * f64::from(edge.at_world(x / 15.0, z / 15.0));
                    let bare = 1.0 - smoothstep01((3.0 * (inland + edge - 0.84)) as f32);
                    if land >= 1.0 {
                        return (given, bare);
                    }
                    // Low banks and troughs where the water is deep enough to
                    // leave them.
                    let deep = (out / 60.0).clamp(0.0, 1.0);
                    let banks = 0.14
                        * f64::from(b.depth)
                        * deep
                        * f64::from(floor.at_world(x / 46.0, z / 46.0));
                    let sand = self.sea + (b.profile(out) + banks) as f32;
                    (sand + (given - sand) * land, bare)
                })
                .collect::<Vec<_>>()
        });
        let (high, sand) = made.into_iter().flatten().unzip();
        Ok(vec![heights(cx, high), heights(cx, sand)])
    }
}
