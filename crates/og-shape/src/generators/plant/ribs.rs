//! The flesh of a ribbed stem ([`super::desc::BarkPattern::Ribbed`]), a
//! column cactus's: ribs run up it with furrows between them, each crest set
//! with tufts of spines, and its end is round. The texture draws the tufts
//! where the mesh's own spines stand.

use super::grow::{Limb, Section};
use super::textures::{Scale, fbm};
use super::{PlantMesh, wind_of};

use glam::{DQuat, DVec3};
use og_core::math::{double, smoothstep};
use og_core::noise::perlin3;
use og_core::rng::Rng;

/// Metres of stem the texture runs up, the ribs it holds across, and the
/// tufts up each of them.
const TILE: f64 = 0.3;
const ACROSS: usize = 4;
const TUFTS: usize = 10;
/// Metres from one rib to the next, about.
const APART: f64 = 0.075;
/// How deep the furrows are, a share of the stem's radius.
const FURROW: f64 = 0.2;
/// Spines of a tuft the mesh has.
const SPINES: usize = 4;

/// The stem's radius across a rib, from furrow (0) to crest (0.5) to furrow,
/// a share of its crest's.
fn across(phase: f64) -> f64 {
    let low = 1.0 - double::sin_cos(std::f64::consts::PI * phase.rem_euclid(1.0)).0;
    1.0 - FURROW * low * low.max(0.0).sqrt()
}

fn step(from: f64, to: f64, v: f64) -> f64 {
    f64::from(smoothstep(from as f32, to as f32, v as f32))
}

/// How far up its rib's tile tuft `k` of rib `rib` stands, in tufts.
fn tuft(rib: usize, k: f64) -> f64 {
    k + 0.5 + 0.5 * (rib % 2) as f64
}

/// A limb by the distance along it.
struct Stem<'a> {
    sections: &'a [Section],
    at: Vec<f64>,
    /// Whether it ends here, in a dome, and how thick it is there.
    closes: bool,
    end: f64,
    /// Where it comes out of its parent and how thick it is, for an arm.
    waist: Option<(f64, f64)>,
    /// Whether it stands on the ground.
    stands: bool,
}

impl Stem<'_> {
    fn length(&self) -> f64 {
        self.at[self.at.len() - 1]
    }

    /// Its middle, its frame, its crests' radius and how far it has closed.
    fn ring(&self, d: f64) -> (DVec3, DQuat, f64, f64) {
        let (s, at) = (self.sections, &self.at);
        let k = at.partition_point(|a| *a <= d).clamp(1, at.len() - 1);
        let t = (d - at[k - 1]) / (at[k] - at[k - 1]).max(1e-12);
        let (a, b) = (&s[k - 1], &s[k]);
        let last = self.closes && k == at.len() - 1;
        let mut r = match last {
            true => self.end,
            false => a.radius + (b.radius - a.radius) * t.max(0.0),
        };
        if let Some((out, thick)) = self.waist {
            r *= 0.7 + 0.3 * step(out, out + 1.8 * thick, d);
        }
        if self.stands {
            r *= 0.82 + 0.18 * step(0.0, 0.5, d);
        }
        let over = match self.closes {
            true => ((d - self.length() + self.end) / self.end).clamp(0.0, 1.0),
            false => 0.0,
        };
        let r = r * (1.0 - over * over).max(0.0).sqrt();
        let q = a.q.lerp(b.q, t.clamp(0.0, 1.0)).normalize();
        (a.origin.lerp(b.origin, t), q, r, over)
    }
}

/// One limb as ribbed flesh, every `stride`th section (its ends always), at
/// `detail` of its sides, its spines at all of them.
pub(super) fn flesh(
    out: &mut PlantMesh,
    limb: &Limb,
    parent: Option<&Limb>,
    stride: usize,
    detail: f64,
) {
    let sections = &limb.sections[..];
    let mut at = vec![0.0];
    for w in sections.windows(2) {
        at.push(at[at.len() - 1] + w[0].origin.distance(w[1].origin));
    }
    let length = at[at.len() - 1];
    // What grows on from its parent's end has the same ribs.
    let goes_on = parent.filter(|p| {
        let end = p.sections.last().expect("a section").origin;
        end.distance(sections[0].origin) <= 1e-9
    });
    let run = |l: &Limb| -> f64 {
        let w = l.sections.windows(2);
        w.map(|w| w[0].origin.distance(w[1].origin)).sum()
    };
    let (from, girth) = goes_on.map_or((0.0, limb.base_radius), |p| (run(p), p.base_radius));
    let ribs = ((double::TAU * girth / APART).round() as usize).clamp(8, 24);
    let closes = sections[sections.len() - 1].radius <= 2e-4;
    let end = sections[sections.len() - 2].radius.min(0.5 * length);
    let stem = Stem {
        sections,
        closes,
        end,
        waist: (limb.parent.filter(|_| goes_on.is_none())).map(|(_, t)| (t, limb.base_radius)),
        stands: limb.parent.is_none(),
        at,
    };
    let body = if closes { length - end } else { length };
    let mut rings: Vec<f64> = (stem.at.iter().step_by(stride).copied())
        .filter(|d| *d < body)
        .collect();
    rings.push(body);
    if let Some((out, thick)) = stem.waist {
        rings.extend([0.0, 0.6, 1.2, 1.8].map(|k| out + k * thick));
    }
    if stem.stands {
        rings.extend([-0.25, 0.25]);
    }
    rings.retain(|d| *d <= body);
    rings.sort_by(f64::total_cmp);
    rings.dedup_by(|b, a| *b - *a < 0.15 * limb.base_radius && *b < body);
    if closes {
        let dome: &[f64] = match stride {
            1 => &[0.3, 0.56, 0.78, 0.93, 1.0],
            _ => &[0.6, 1.0],
        };
        rings.extend(dome.iter().map(|k| body + k * end));
    }

    let per = if detail >= 0.75 { 6 } else { 2 };
    let sides = ribs * per;
    let wind = wind_of(limb.sway, DVec3::ZERO, 0.0);
    let wind = [wind[0], wind[1], wind[2], wind[3], 0.0, 0.0, 0.0, 0.0];
    let m = &mut out.wood;
    let first = m.positions.len() as u32;
    for &d in &rings {
        let (origin, q, radius, over) = stem.ring(d);
        let up = q * DVec3::Y;
        let level = (1.0 - over * over).max(0.0).sqrt();
        for j in 0..=sides {
            let phase = (j % per) as f64 / per as f64;
            let (sin, cos) = double::sin_cos(double::TAU * (j % sides) as f64 / sides as f64);
            let (n, round) = (
                q * DVec3::new(cos, 0.0, sin),
                q * DVec3::new(-sin, 0.0, cos),
            );
            const TURN: f64 = 0.06;
            let lean = (across(phase + TURN) - across(phase - TURN)) / (2.0 * TURN);
            let lean = lean * ribs as f64 / double::TAU;
            let p = origin + n * (radius * across(phase));
            let normal = ((n - round * lean).normalize() * level + up * over).normalize();
            m.positions.push(p.as_vec3().to_array());
            m.normals.push(normal.as_vec3().to_array());
            m.uvs.push([
                (j as f64 / (per * ACROSS) as f64) as f32,
                ((d + from) / TILE) as f32,
            ]);
            // A furrow sees little sky, and an old foot is cork.
            let crest = double::sin_cos(std::f64::consts::PI * phase).0;
            let w = (2.1 * p).as_vec3();
            let patch = f64::from(perlin3(47, w.x, w.y, w.z));
            let lit = (0.55 + 0.45 * crest) * (1.0 + 0.3 * patch);
            let cork = match limb.level {
                0 => 1.0 - step(0.05, 0.75, p.y + 0.5 * patch),
                _ => 0.0,
            };
            let tint = [1.45, 0.86, 0.9].map(|c| (lit * (1.0 + (c - 1.0) * cork)) as f32);
            m.colors.push([tint[0], tint[1], tint[2], 1.0]);
            out.wood_wind.push(wind);
        }
    }
    let n = sides as u32 + 1;
    for i in 0..rings.len() as u32 - 1 {
        for j in 0..sides as u32 {
            let a = first + i * n + j;
            let (b, c, e) = (a + 1, a + n, a + n + 1);
            m.indices.extend([a, c, b, b, c, e]);
        }
    }
    if stride > 1 || detail < 1.0 {
        return;
    }
    let apart = TILE / TUFTS as f64;
    let bare = stem.waist.map_or(0.02, |(out, thick)| out + 0.2 * thick);
    for rib in 0..ribs {
        let (sin, cos) = double::sin_cos(double::TAU * (rib as f64 + 0.5) / ribs as f64);
        for k in (from / apart) as usize..((from + length) / apart) as usize + 1 {
            let up_tile = tuft(rib, k as f64);
            let d = up_tile * apart - from;
            if d < bare || d > length - 0.05 * end {
                continue;
            }
            let (origin, q, radius, over) = stem.ring(d);
            let (round, up) = (q * DVec3::new(-sin, 0.0, cos), q * DVec3::Y);
            let n = q * DVec3::new(cos, 0.0, sin);
            let foot = origin + n * (0.995 * radius);
            let n = (n * (1.0 - over * over).max(0.0).sqrt() + up * over).normalize();
            let mut rng = Rng::new((rib * 8191 + k) as u32 ^ 0x7370);
            let turn = rng.range(0.0, double::TAU);
            for s in 0..SPINES {
                let round_by = turn + double::TAU * s as f64 / SPINES as f64;
                let (sin, cos) = double::sin_cos(round_by + rng.range(-0.5, 0.5));
                let way = n * rng.range(0.35, 1.1) + round * cos + up * sin;
                let way = way.normalize();
                let side = way.cross(n).normalize_or(round) * 0.0011;
                let tip = foot + way * rng.range(0.018, 0.042);
                let at = m.positions.len() as u32;
                for p in [foot - side, foot + side, tip] {
                    m.positions.push(p.as_vec3().to_array());
                    m.normals.push(n.as_vec3().to_array());
                    m.uvs.push([
                        ((rib % ACROSS) as f64 + 0.5) as f32 / ACROSS as f32,
                        (up_tile / TUFTS as f64) as f32,
                    ]);
                    m.colors.push([1.15, 1.08, 0.98, 1.0]);
                    out.wood_wind.push(wind);
                }
                m.indices.extend([at, at + 1, at + 2, at, at + 2, at + 1]);
            }
        }
    }
}

/// Its skin: waxy and mottled, a pale felt pad with flat spines round it at
/// each tuft.
pub(super) fn skin() -> impl Fn(f64, f64) -> Scale {
    let (blotch, scar) = (fbm(61, [5, 5], 3), fbm(62, [17, 15], 2));
    move |u, v| {
        let v = v.fract();
        let rib = (u * ACROSS as f64).floor();
        let x = (u * ACROSS as f64 - rib - 0.5) * TILE / ACROSS as f64;
        let row = v * TUFTS as f64 - 0.5 * (rib as usize % 2) as f64;
        let y = (row.rem_euclid(1.0) - 0.5) * TILE / TUFTS as f64;
        let lot = rib as u32 * 64 + row.rem_euclid(TUFTS as f64) as u32;
        let mut rng = Rng::new(lot ^ 0x736b);
        let off = (x * x + y * y).sqrt();
        let pad = 1.0 - step(0.0018, 0.0042, off);
        let mut spine = 0.0f64;
        for s in 0..9 {
            let (sin, cos) = double::sin_cos(double::TAU * (f64::from(s) + rng.next_f64()) / 9.0);
            let long = rng.range(0.008, 0.017);
            let on = (x * cos + y * sin).clamp(0.0, long);
            let (dx, dy) = (x - on * cos, y - on * sin);
            let near = (dx * dx + dy * dy).sqrt();
            spine = spine.max((1.0 - step(0.0003, 0.0015, near)) * (1.0 - 0.5 * on / long));
        }
        let mark = pad.max(spine);
        let skin = 0.78 + 0.34 * blotch(u, v) + 0.16 * (scar(u, v) - 0.5);
        Scale {
            height: 1.6 * pad + 1.1 * spine,
            shade: skin + (1.25 + 0.3 * spine - skin) * mark,
            grey: mark,
            ..Scale::default()
        }
    }
}
