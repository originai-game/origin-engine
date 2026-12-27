//! What a road is surfaced with along it: layers that take over the paint of
//! its parts for a stretch (gravel on the climbs, slabs at a bridge's ends,
//! mud here and there), breaking up in patches where one gives way to
//! another.

use crate::corridor::{PARTS, Section, smoothstep};
use crate::spline::Line;
use og_core::noise::{Fbm, NoiseKind, simplex2};
use og_render_data::terrain::MAX_TERRAIN_LAYERS;

/// The most a road takes.
pub const SURFACES: usize = 8;

/// What a surface lies by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Near {
    /// The whole road.
    #[default]
    Any,
    /// Its bridges' ends.
    Bridge,
    /// Its fords.
    Ford,
    /// Its own two ends.
    End,
}

/// A surface, laid where every one of its rules has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub layer: u32,
    /// The parts it covers by name; none: the whole section.
    pub parts: Vec<String>,
    /// Metres along the road it starts and stops at (`to` 0: its end).
    pub from: f32,
    pub to: f32,
    pub near: Near,
    /// Metres along the road it reaches from what it lies by.
    pub within: f32,
    /// The least rise per metre it is laid on.
    pub climb: f32,
    /// About how much of the road that is it covers, in stretches of about
    /// `length` metres.
    pub share: f32,
    pub length: f32,
    /// Metres along the road it breaks up over at its ends, in streaks about
    /// as long.
    pub fade: f32,
}

impl Surface {
    pub fn check(&self) -> Result<(), String> {
        if self.layer >= MAX_TERRAIN_LAYERS as u32 {
            return Err(format!("layer must be below {MAX_TERRAIN_LAYERS}"));
        }
        for (key, v, lo, hi) in [
            ("from", self.from, 0.0, 1e6),
            ("to", self.to, 0.0, 1e6),
            ("within", self.within, 0.0, 1e6),
            ("climb", self.climb, 0.0, 10.0),
            ("share", self.share, 0.0, 1.0),
            ("length", self.length, 1.0, 1e6),
            ("fade", self.fade, 0.0, 1e6),
        ] {
            if !(v.is_finite() && (lo..=hi).contains(&v)) {
                return Err(format!("{key} must be {lo} to {hi}, got {v}"));
            }
        }
        Ok(())
    }

    /// Every parameter that changes what it makes.
    pub fn params(&self, h: &mut og_core::hash::StableHasher) {
        let Surface {
            layer,
            parts,
            from,
            to,
            near,
            within,
            climb,
            share,
            length,
            fade,
        } = self;
        h.write_u32(*layer);
        h.write_u64(parts.len() as u64);
        for p in parts {
            h.write_u64(p.len() as u64);
            h.write(p.as_bytes());
        }
        h.write_u32(*near as u32);
        for v in [from, to, within, climb, share, length, fade] {
            h.write_u32(v.to_bits());
        }
    }
}

/// A surface over one road.
pub(crate) struct Spread {
    /// How far it has the road at each station, 0 to 1.
    strong: Vec<f64>,
    /// The bands of the section it covers.
    bands: Vec<[f64; 2]>,
    /// The streaks it breaks up in, each about this long along the road.
    streaks: Fbm,
    long: f64,
}

/// How many times longer than wide the streaks are that wheels drag a
/// surface out in.
const DRAG: f64 = 5.0;

/// The place `along` a road and `across` it in streaks about `long` metres
/// long, none thinner than samples `cell` apart show.
pub(crate) fn streak([along, across]: [f64; 2], long: f64, cell: f64) -> [f64; 2] {
    let long = long.max(cell);
    [along / long, across / (long / DRAG).max(2.0 * cell)]
}

impl Spread {
    /// `surface`, the `k`th of its road, over `line`.
    pub fn new(
        surface: &Surface,
        k: usize,
        section: &Section,
        seed: u32,
        line: &Line,
        bridges: &[[f64; 2]],
        fords: &[[f64; 2]],
    ) -> Result<Spread, String> {
        let length = line.length();
        let seed = seed ^ (k as u32 + 1).wrapping_mul(0x9e37_79b9);
        let fade = f64::from(surface.fade).max(1e-3);
        // Half way where it stops, whole half a fade inside.
        let inside = |metres: f64| (0.5 + metres / fade).clamp(0.0, 1.0);
        let to = if surface.to > 0.0 {
            f64::from(surface.to)
        } else {
            f64::MAX
        };
        let ends = [[0.0; 2], [length; 2]];
        let by: Option<&[[f64; 2]]> = match surface.near {
            Near::Any => None,
            Near::Bridge => Some(bridges),
            Near::Ford => Some(fords),
            Near::End => Some(&ends),
        };
        let from = if surface.from > 0.0 {
            f64::from(surface.from)
        } else {
            f64::MIN
        };
        let strong = (line.stations.iter())
            .map(|s| {
                let d = s.distance;
                let mut strong = inside(d - from).min(inside(to - d));
                if let Some(by) = by {
                    let off = (by.iter())
                        .map(|&[a, b]| (a.min(b) - d).max(d - a.max(b)).max(0.0))
                        .fold(f64::MAX, f64::min);
                    strong = strong.min(inside(f64::from(surface.within) - off));
                }
                if surface.climb > 0.0 {
                    let (a, b) = (line.at(d - 6.0), line.at(d + 6.0));
                    let rise = (b.at[1] - a.at[1]).abs() / (b.distance - a.distance).max(1e-6);
                    let over = (rise - f64::from(surface.climb)) / 0.03;
                    strong = strong.min((0.5 + over).clamp(0.0, 1.0));
                }
                if surface.share < 1.0 {
                    let wave = f64::from(surface.length) * 2.0;
                    let n = f64::from(simplex2(seed, (d / wave) as f32, 0.5)) / 0.85;
                    // Spread evenly over 0 to 1.
                    let even = 0.5 + 0.5 * n / (1.0 + n * n).sqrt();
                    let over = (f64::from(surface.share) - even) * wave;
                    strong = strong.min(inside(over));
                }
                strong
            })
            .collect();
        for name in &surface.parts {
            if !section.graded().any(|(p, _)| &p.name == name) {
                return Err(format!("the section has no part `{name}` on the ground"));
            }
        }
        let mut bands: Vec<[f64; 2]> = Vec::with_capacity(PARTS);
        for (p, [a, b]) in section.graded() {
            if !surface.parts.is_empty() && !surface.parts.contains(&p.name) {
                continue;
            }
            match bands.last_mut() {
                Some(last) if last[1] == a => last[1] = b,
                _ => bands.push([if a > 0.0 { a } else { f64::MIN }, b]),
            }
        }
        Ok(Spread {
            strong,
            bands,
            streaks: Fbm {
                seed,
                kind: NoiseKind::Simplex,
                octaves: 2,
                frequency: 1.0,
                ..Fbm::default()
            },
            long: fade,
        })
    }

    /// How much it covers of the sample `along` metres along the road and
    /// `across` right of its line, `place` metres from the section's line and
    /// `t` of the way from station `k`, samples `cell` apart.
    pub fn cover(&self, [along, across]: [f64; 2], place: f64, k: usize, t: f64, cell: f64) -> f64 {
        let strong = self.strong[k] + (self.strong[k + 1] - self.strong[k]) * t;
        let band = (self.bands.iter())
            .map(|[a, b]| ((place - a).min(b - place) / cell + 0.5).clamp(0.0, 1.0))
            .fold(0.0, f64::max);
        if strong <= 0.0 || band <= 0.0 {
            return 0.0;
        }
        let [u, v] = streak([along, across], self.long, cell);
        let n = self.streaks.at_world(u, v);
        // Whole where it is strong and none where it is not, whatever the
        // noise; between, the streaks reach over all it breaks up over.
        let n = (1.6 * f64::from(n)).clamp(-1.0, 1.0) * 0.45;
        band * smoothstep((strong * 1.1 - 0.55 + n) / 0.2 + 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corridor::Part;
    use crate::spline::Station;

    fn straight(length: u32) -> Line {
        let stations = (0..=length).map(|i| Station {
            at: [f64::from(i), 0.0, 0.0],
            forward: [1.0, 0.0],
            distance: f64::from(i),
        });
        Line::from_stations(stations.collect())
    }

    fn plain() -> Surface {
        Surface {
            layer: 3,
            parts: vec![],
            from: 0.0,
            to: 0.0,
            near: Near::Any,
            within: 0.0,
            climb: 0.0,
            share: 1.0,
            length: 40.0,
            fade: 8.0,
        }
    }

    fn section() -> Section {
        let part = |name: &str| Part {
            name: name.into(),
            width: 2.0,
            top: [0.0; 2],
            layer: None,
            on: Default::default(),
            beside: Default::default(),
        };
        Section {
            parts: vec![part("deck"), part("verge")],
            ..Section::default()
        }
    }

    #[test]
    fn a_surface_lies_by_a_bridge_on_the_parts_it_names() {
        let surface = Surface {
            parts: vec!["deck".into()],
            near: Near::Bridge,
            within: 20.0,
            ..plain()
        };
        let line = straight(300);
        let s = Spread::new(&surface, 0, &section(), 1, &line, &[[140.0, 160.0]], &[]).unwrap();
        let at = |d: usize, place: f64| s.cover([d as f64, place], place, d, 0.0, 0.5);
        assert_eq!([at(130, 1.0), at(175, 0.0), at(130, 3.0)], [1.0, 1.0, 0.0]);
        assert_eq!([at(110, 1.0), at(190, 1.0)], [0.0, 0.0]);
    }

    #[test]
    fn a_surface_covers_about_its_share() {
        for share in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let surface = Surface { share, ..plain() };
            let line = straight(20000);
            let s = Spread::new(&surface, 0, &section(), 7, &line, &[], &[]).unwrap();
            let got = s.strong.iter().sum::<f64>() / s.strong.len() as f64;
            assert!((got - f64::from(share)).abs() < 0.05, "{got} for {share}");
        }
    }
}
