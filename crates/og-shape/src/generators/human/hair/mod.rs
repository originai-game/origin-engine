//! Hair of a described style, grown on a person's own head: the scalp inside
//! their hairline, and curves that follow their skull from it, to the tie or
//! until they hang free.
//!
//! The hairline lies in the uv layout every head shares and lengths are
//! metres, so a style means the same on any head and needs no fitting.

mod comb;
mod head;
mod rest;

use super::Grown;
use super::skin::Hairline;
use crate::generators::{Mesh, scatter};
use comb::Comb;
use glam::DVec3;
use head::Head;
use og_core::math::double::{exp, sin_cos};
use og_core::rng::Rng;
pub use rest::Contact;
use std::f64::consts::TAU;

/// Where hair is gathered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tie {
    /// 0 at the nape to 1 at the crown.
    pub height: f64,
    /// How close to the head the hair on its way there lies, 0..1.
    pub tight: f64,
}

/// A style.
#[derive(Clone, Debug, PartialEq)]
pub struct Hair {
    pub hairline: Hairline,
    /// Where the hair parts at the forehead, -1 to 1 across the head from the
    /// person's right; without it none does.
    pub part: Option<f64>,
    /// The way the hair in front goes: -1 forward to 1 back.
    pub sweep: f64,
    /// Of the hair on top, or of the tail behind a tie, in metres.
    pub length: f64,
    /// The hair's length at the sides and the nape, as a share of `length`.
    pub sides: f64,
    /// Its length at the forehead, likewise.
    pub fringe: f64,
    /// 0 ends all hair at one height, 1 leaves it all as long.
    pub layers: f64,
    /// A curl's radius, in metres.
    pub curl: f64,
    /// How much of a hair one turn of a curl takes, in metres.
    pub wave: f64,
    /// How far the hair stands off the scalp, 0..1.
    pub volume: f64,
    pub tie: Option<Tie>,
    /// Hairs drawn; without it as many as the length and the scalp ask for.
    pub strands: Option<u32>,
    pub seed: u32,
}

impl Default for Hair {
    fn default() -> Self {
        Self {
            hairline: Hairline::default(),
            part: None,
            sweep: -0.35,
            length: 0.06,
            sides: 0.4,
            fringe: 0.6,
            layers: 0.5,
            curl: 0.0,
            wave: 0.08,
            volume: 0.3,
            tie: None,
            strands: None,
            seed: 1,
        }
    }
}

/// Curves on a surface of their own, in the head bone's space.
#[derive(Clone, Debug, PartialEq)]
pub struct Coat {
    pub positions: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    /// How many hairs grow at each vertex next to the others, 0..1.
    pub density: Vec<f32>,
    /// Per curve its triangle, and the second and third corners' shares.
    pub roots: Vec<(u32, [f32; 2])>,
    /// Per curve `segments` edges in its triangle's frame: along the first
    /// side, across it and outwards.
    pub edges: Vec<[f32; 3]>,
    pub segments: u32,
    pub strands: u32,
    /// The longest hair, and a drawn hair's width, in metres.
    pub length: f64,
    pub width: f64,
    /// How far tips gather into locks, 0..1.
    pub clump: f64,
    /// How the solver takes it (og-render's groom of the same names).
    pub stiffness: f64,
    pub drag: f64,
    pub separation: f64,
    /// Whether it hangs from the tie.
    pub tail: bool,
}

/// A style on one head.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Styled {
    pub coats: Vec<Coat>,
    /// The middle of the tie, and the way the tail leaves through it.
    pub tie: Option<[DVec3; 2]>,
    pub contacts: Vec<Contact>,
}

/// Drawn hairs cover this many times the scalp under them.
const COVER: f64 = 6.0;
/// The tail's radius at the tie, in metres.
const TIE: f64 = 0.0155;

impl Hair {
    /// The reason names the control out of range.
    pub fn check(&self) -> Result<(), String> {
        let [tie, tight] = self.tie.map_or([0.0; 2], |t| [t.height, t.tight]);
        for (name, x, lo, hi) in [
            ("hairline.height", self.hairline.height, -1.0, 1.0),
            ("hairline.temples", self.hairline.temples, 0.0, 1.0),
            ("hairline.nape", self.hairline.nape, -1.0, 1.0),
            ("part", self.part.unwrap_or(0.0), -1.0, 1.0),
            ("sweep", self.sweep, -1.0, 1.0),
            ("length", self.length, 0.0, 0.8),
            ("sides", self.sides, 0.0, 1.0),
            ("fringe", self.fringe, 0.0, 1.0),
            ("layers", self.layers, 0.0, 1.0),
            ("curl", self.curl, 0.0, 0.03),
            ("wave", self.wave, 0.03, 0.3),
            ("volume", self.volume, 0.0, 1.0),
            ("tie.height", tie, 0.0, 1.0),
            ("tie.tight", tight, 0.0, 1.0),
        ] {
            if !(x >= lo && x <= hi) {
                return Err(format!("hair.{name} {x} is outside {lo}..{hi}"));
            }
        }
        match self.strands {
            Some(n) if !(1000..=60_000).contains(&n) => {
                Err(format!("hair.strands {n} is outside 1000..60000"))
            }
            _ => Ok(()),
        }
    }

    /// Edges along a curve `length` long: enough for its bend and its curls.
    fn segments(&self, length: f64) -> u32 {
        let curls = if self.curl > 0.0 {
            6.0 * length / self.wave
        } else {
            0.0
        };
        (length / 0.028).max(curls).ceil().clamp(6.0, 24.0) as u32
    }
}

/// Grows `h` on a person. A style of no length has no coats.
pub fn hair(on: &Grown, h: &Hair) -> Result<Styled, String> {
    h.check()?;
    if h.length < 0.005 {
        return Ok(Styled::default());
    }
    let head = Head::new(on, h.hairline)?;
    let comb = Comb::new(&head, h);
    let mut out = Styled {
        coats: Vec::new(),
        tie: comb.tie.map(|t| [t, comb.axis]),
        contacts: rest::contacts(&head, on),
    };
    let whole = head.area(&|_| true);
    // A lock would cross a part to follow the curves beyond it.
    let halves: &[f64] = if h.part.is_some() && h.tie.is_none() {
        &[1.0, -1.0]
    } else {
        &[0.0]
    };
    for (k, side) in halves.iter().enumerate() {
        let scalp = head.scalp(&|p| *side == 0.0 || (comb.beside(p) >= 0.0) == (*side > 0.0));
        let mut rng = Rng::new(h.seed).fork("hair").fork(["left", "right"][k]);
        let share = head.area_of(&scalp) / whole;
        out.coats
            .extend(cap(&head, &comb, h, scalp, share, &mut rng));
    }
    if let Some([at, axis]) = out.tie {
        let mut rng = Rng::new(h.seed).fork("tail");
        out.coats.push(tail(h, at, axis, &mut rng));
    }
    Ok(out)
}

/// `n` roots as far from each other as a few tries find.
fn spread(mesh: &Mesh, density: &[f32], n: usize, rng: &mut Rng) -> Vec<(u32, [f32; 2])> {
    const TRIES: usize = 12;
    // Curves at the thin edge too, or its hairs would follow those inside.
    let weight = |i: usize| f64::from(density[i]).sqrt();
    let mut all = scatter(mesh, weight, (n * TRIES) as u32, rng);
    for i in (1..all.len()).rev() {
        all.swap(i, (rng.next_f64() * (i + 1) as f64) as usize);
    }
    let mut out: Vec<((u32, [f32; 2]), DVec3)> = Vec::with_capacity(n);
    for tries in all.chunks(TRIES) {
        let far = |r: &(u32, [f32; 2])| {
            let p = place(mesh, r).0;
            (out.iter()).fold(f64::MAX, |d, (_, q)| d.min(p.distance_squared(*q)))
        };
        let best = tries.iter().map(|r| (far(r), r));
        if let Some((_, r)) = best.reduce(|a, b| if b.0 > a.0 { b } else { a }) {
            out.push((*r, place(mesh, r).0));
        }
    }
    out.into_iter().map(|(r, _)| r).collect()
}

/// A root's place and its triangle's frame.
fn place(mesh: &Mesh, (t, [u, v]): &(u32, [f32; 2])) -> (DVec3, [DVec3; 3]) {
    let corners = &mesh.indices[*t as usize * 3..][..3];
    let [a, b, c] =
        [0, 1, 2].map(|k| DVec3::from(mesh.positions[corners[k] as usize].map(f64::from)));
    let x = (b - a).normalize_or_zero();
    let z = x.cross(c - a).normalize_or_zero();
    let (u, v) = (f64::from(*u), f64::from(*v));
    (a + (b - a) * u + (c - a) * v, [x, z.cross(x), z])
}

/// `path` as `segments` equal steps along itself.
fn resample(path: &[DVec3], segments: u32) -> Vec<DVec3> {
    let mut along = vec![0.0];
    for w in path.windows(2) {
        along.push(along[along.len() - 1] + w[0].distance(w[1]));
    }
    let all = along[along.len() - 1];
    (0..=segments)
        .map(|k| {
            let s = all * f64::from(k) / f64::from(segments);
            let i = along.partition_point(|a| *a < s).clamp(1, path.len() - 1);
            let step = (along[i] - along[i - 1]).max(1e-12);
            path[i - 1].lerp(path[i], ((s - along[i - 1]) / step).clamp(0.0, 1.0))
        })
        .collect()
}

/// Winds a curve round itself.
fn curl(h: &Hair, line: &mut [DVec3], phase: f64) {
    if h.curl == 0.0 {
        return;
    }
    let straight = line.to_vec();
    let mut side = DVec3::ZERO;
    let mut along = 0.0;
    for k in 1..line.len() {
        let step = straight[k] - straight[k - 1];
        along += step.length();
        let way = step.normalize_or(DVec3::NEG_Y);
        let seed = if side == DVec3::ZERO {
            way.any_orthonormal_vector()
        } else {
            side
        };
        side = (seed - way * way.dot(seed)).normalize_or(way.any_orthonormal_vector());
        let (s, c) = sin_cos(TAU * along / h.wave + phase);
        let radius = h.curl * (along / 0.06).min(1.0);
        line[k] += (side * c + way.cross(side) * s) * radius;
    }
}

/// The curves' edges in their roots' frames.
fn edges(line: &[DVec3], frame: &[DVec3; 3], to: &mut Vec<[f32; 3]>) {
    to.extend(line.windows(2).map(|w| {
        let e = w[1] - w[0];
        frame.map(|axis| axis.dot(e) as f32)
    }));
}

/// The hair on the scalp, or a half of it.
fn cap(
    head: &Head,
    comb: &Comb<'_>,
    h: &Hair,
    scalp: (Mesh, Vec<f32>),
    share: f64,
    rng: &mut Rng,
) -> Option<Coat> {
    let (mesh, density) = scalp;
    let tied = comb.tie.is_some();
    // Short hair is stiff and a cap is held, so neither asks for the solver's
    // time and more curves cost it nothing; hanging hair does.
    let guides = if tied {
        320.0
    } else if h.length < 0.12 {
        520.0
    } else {
        160.0
    };
    let guides = (guides * share).ceil().max(12.0) as usize;
    let roots = spread(&mesh, &density, guides, rng);
    let reach = if tied { 0.22 } else { h.length };
    let segments = if tied { 10 } else { h.segments(reach) };
    let mut out = Vec::with_capacity(roots.len() * segments as usize);
    let mut longest = 0.0f64;
    let mut drawn = 0.0;
    for r in &roots {
        let (at, frame) = place(&mesh, r);
        let corners = &mesh.indices[r.0 as usize * 3..][..3];
        let grown = f64::from(corners.iter().map(|&i| density[i as usize]).sum::<f32>()) / 3.0;
        let path = comb.path(at, frame[2], grown, rng);
        let mut line = resample(&path, segments);
        if !tied {
            let phase = comb.phase(at) + rng.range(-0.8, 0.8);
            curl(h, &mut line, phase);
            for p in line.iter_mut().skip(1).filter(|p| p.y > head.low.y) {
                *p = comb.clear(*p, 0.0012);
            }
        }
        let long: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
        longest = longest.max(long);
        drawn += long / roots.len() as f64;
        edges(&line, &frame, &mut out);
    }
    if roots.is_empty() {
        return None;
    }
    // As many as an ordinary length asks for, wide enough to hide the scalp.
    let usual = if tied {
        20_000.0
    } else {
        // Short hair shows each one that stands off.
        28_000.0 - 8_000.0 * ((h.length - 0.06) / 0.24).clamp(0.0, 1.0)
    };
    let strands = h.strands.map_or(usual, f64::from) * share;
    // Past a hand's breadth a hair covers what others do already.
    let covers = drawn.min(0.10);
    let width = (COVER * head.area_of(&(mesh.clone(), density.clone())) / (strands * covers))
        .clamp(0.00008, 0.0009);
    Some(Coat {
        positions: mesh.positions,
        indices: mesh.indices,
        density,
        roots,
        edges: out,
        segments,
        strands: strands as u32,
        length: longest,
        width,
        clump: if tied { 0.4 } else { 0.35 },
        stiffness: 0.6,
        drag: 1.2,
        separation: 0.0,
        tail: false,
    })
}

/// What hangs from the tie: a small disc behind it, and curves that open
/// from there and fall.
fn tail(h: &Hair, at: DVec3, axis: DVec3, rng: &mut Rng) -> Coat {
    const ROUND: u32 = 16;
    let across = DVec3::X;
    let up = axis.cross(across);
    let mut positions = vec![at];
    for radius in [0.5 * TIE, TIE] {
        for k in 0..ROUND {
            let (s, c) = sin_cos(TAU * f64::from(k) / f64::from(ROUND));
            positions.push(at + (across * c + up * s) * radius);
        }
    }
    let mut indices = Vec::new();
    for k in 0..ROUND {
        let (a, b) = (1 + k, 1 + (k + 1) % ROUND);
        let (c, d) = (a + ROUND, b + ROUND);
        indices.extend([0, a, b, a, c, d, a, d, b]);
    }
    // Faces look along the axis.
    let facing = |t: &[u32]| {
        let [a, b, c] = [0, 1, 2].map(|k| positions[t[k] as usize]);
        (b - a).cross(c - a).dot(axis)
    };
    if facing(&indices[..3]) < 0.0 {
        indices
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .for_each(|t| t.swap(1, 2));
    }
    let mesh = Mesh {
        positions: positions.iter().map(|p| p.as_vec3().to_array()).collect(),
        indices,
        ..Mesh::default()
    };
    let density = vec![1.0; mesh.positions.len()];
    let roots = spread(&mesh, &density, 56, rng);
    let segments = h.segments(h.length).clamp(8, 16);
    let mut out = Vec::new();
    for r in &roots {
        let (from, frame) = place(&mesh, r);
        let off = (from - at) / TIE;
        let off = [off.dot(across), off.dot(up)];
        let long = h.length * rng.range(0.86, 1.04);
        let step = long / 64.0;
        let mut middle = at;
        let mut path = vec![from];
        for k in 1..=64 {
            let gone = f64::from(k) * step;
            let free = exp(-gone / 0.05);
            let way = (axis * free + DVec3::new(0.0, -1.0, -0.08) * (1.0 - free)).normalize();
            middle += way * step;
            // The bundle turns with its middle, opens past the tie and
            // gathers again at its end.
            let t = gone / h.length;
            let open = 1.0 + 0.75 * (1.0 - exp(-gone / 0.04)) * (1.0 - 0.75 * t * t);
            let round = across * off[0] * 1.25 + way.cross(across) * off[1];
            path.push(middle + round * (TIE * open));
        }
        let mut line = resample(&path, segments);
        curl(h, &mut line, rng.range(-0.8, 0.8));
        edges(&line, &frame, &mut out);
    }
    let strands = h.strands.map_or(8000, |n| n * 2 / 5);
    Coat {
        positions: mesh.positions,
        indices: mesh.indices,
        density,
        roots,
        edges: out,
        segments,
        strands,
        length: h.length,
        // Hairs side by side go six times round the tie.
        width: (6.0 * TAU * TIE / f64::from(strands)).clamp(0.00012, 0.0009),
        clump: 0.12,
        // A bundle's hairs hold each other up, and apart.
        stiffness: 0.7,
        drag: 1.2,
        separation: 0.0045,
        tail: true,
    }
}
