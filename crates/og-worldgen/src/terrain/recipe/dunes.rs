//! The dunes stage: sand the wind has heaped on the ground, a convex back
//! into the wind and a slip face away from it.

use super::*;
use og_core::math::{sin_cos, smoothstep01};
use og_core::noise::Fbm;

/// Dunes on the ground. Lengths are metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Dunes {
    /// How high the usual crest stands over the ground.
    pub height: f32,
    /// From one crest to the next.
    pub wavelength: f32,
    /// The bearing the wind blows to (degrees clockwise from -z).
    pub azimuth: f32,
    /// How much of the sand there could be there is, 0 to 1.
    pub sand: f32,
    pub seed: u32,
    /// Where sand lies.
    pub mask: Option<edit::Mask>,
    /// What the sand is painted with.
    pub layer: Option<u32>,
}

/// The slope of a slip face: what loose sand lies at, 32 degrees.
const SLIP: f32 = 0.625;
/// How many times longer than high a dune's back is.
const BACK: f32 = 8.5;
/// How many crests before and after a place may reach it.
const NEAR: i32 = 4;
/// How deep sand lies where it hides the ground.
const COVERS: f32 = 0.2;

impl Dunes {
    pub(super) fn check(&self) -> Result<(), String> {
        for (key, v, lo, hi) in [
            ("height", self.height, 0.0, 500.0),
            ("wavelength", self.wavelength, 1.0, 1e5),
            ("azimuth", self.azimuth, -360.0, 360.0),
            ("sand", self.sand, 0.0, 1.0),
        ] {
            if !(v.is_finite() && (lo..=hi).contains(&v)) {
                return Err(format!("{key}: expected a number in {lo}..={hi}, got {v}"));
            }
        }
        self.mask.as_ref().map_or(Ok(()), edit::Mask::check)
    }

    /// How deep sand lies at `x`, `z`.
    fn depth(&self) -> impl Fn(f64, f64) -> f32 + Sync + '_ {
        let (s, c) = sin_cos(self.azimuth.to_radians());
        let noise = |own: u32, octaves: u32| Fbm {
            seed: self.seed ^ own,
            octaves,
            ..Fbm::default()
        };
        // Fractal noise seldom leaves half of -1 to 1.
        let (bends, rises, swells) = (noise(0x6265, 2), noise(0x7269, 2), noise(0x7377, 2));
        let long = f64::from(self.wavelength);
        move |x, z| {
            // Down the wind and across it, in wavelengths.
            let u = (x * f64::from(s) - z * f64::from(c)) / long;
            let w = (x * f64::from(c) + z * f64::from(s)) / long;
            let first = u.floor();
            // The wind turns a little: low swells over the backs, none on a
            // slip face, which lies as steep as it can already.
            let swell = 0.32 * swells.at_world(u / 0.22, w / 0.7);
            let mut deep = 0.0f32;
            for k in -NEAR..NEAR {
                let k = first + f64::from(k);
                // How high this crest stands here; nothing between two dunes.
                let rise = 0.55
                    + 2.2 * rises.at_world(w / 1.7 + k * 5.17, k * 0.77 + 0.5)
                    + 1.1 * (self.sand - 0.55);
                let rise = 1.2 * smoothstep01(rise / 1.35);
                if rise <= 1e-3 {
                    continue;
                }
                // Its low parts run ahead of its high ones: its horns.
                let bend = 1.5 * bends.at_world(w / 2.4, k * 0.37);
                let off = (u - k - 0.5) as f32 - bend - 0.5 * (1.0 - rise);
                let (high, off) = (self.height * rise, off * self.wavelength);
                let foot = 0.16 * high;
                let at = if off < 0.0 {
                    let up = (1.0 + off / (high * BACK)).max(0.0);
                    high * up
                        * (up * (3.0 - 2.0 * up) * (1.0 - 0.1 * up) / 0.9 + swell * (1.0 - up))
                } else if off * SLIP < high - foot {
                    high - off * SLIP
                } else {
                    // What has slid down lies out on the ground.
                    let past = 1.0 + 0.5 * (foot - high + off * SLIP) / foot;
                    foot / (past * past)
                };
                deep = deep.max(at);
            }
            deep
        }
    }
}

pub(super) struct DunesStage {
    pub(super) dunes: Dunes,
    /// The lattice position of the terrain's centre.
    pub(super) origin: [f64; 2],
}

impl Stage for DunesStage {
    fn kind(&self) -> &'static str {
        "dunes"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["heights"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["heights", "sand"]
    }
    fn reach(&self) -> Reach {
        // One sample around for the slope its mask reads.
        Reach::Local(1)
    }
    fn params(&self, h: &mut StableHasher) {
        let d = &self.dunes;
        float(h, &[d.height, d.wavelength, d.azimuth, d.sand]);
        h.write_u32(d.seed);
        h.write_u32(u32::from(d.mask.is_some()));
        if let Some(m) = &d.mask {
            m.feed(h);
        }
        h.write_u64(self.origin[0].to_bits());
        h.write_u64(self.origin[1].to_bits());
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let (d, r, given) = (&self.dunes, cx.region, i[0].f32()?);
        let ground = crate::analyse::inner(given, r);
        let lies = d.mask.as_ref().map(|m| {
            let over = m.over(cx.lattice, self.origin, given);
            crate::analyse::inner(&over, r)
        });
        let depth = d.depth();
        let lines: Vec<usize> = (0..r.rows()).collect();
        let deep: Vec<f32> = og_lanes::map(og_lanes::Site::Worldgen, &lines, 8, |&row| {
            (0..r.columns())
                .map(|col| {
                    let lies = lies.as_ref().map_or(1.0, |m| m.at(col, row));
                    if lies <= 0.0 {
                        return 0.0;
                    }
                    let [x, z] = cx.lattice.position(r.index(col, row));
                    lies * depth(x - self.origin[0], z - self.origin[1])
                })
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
        let raised = ground.data.iter().zip(&deep).map(|(h, d)| h + d).collect();
        let sand = deep.iter().map(|d| smoothstep01(d / COVERS)).collect();
        Ok(vec![heights(cx, raised), heights(cx, sand)])
    }
}
