//! Growing a coat: roots sampled over the painted surface, the guides'
//! rest edges and the strands' links to the guides around them.

use super::solve::Groom;
use super::strands::{Hair, StrandCoat};
use glam::{DVec3, Vec3};
use std::f64::consts::TAU;

/// The surface hair grows on, its triangles facing outwards. Colours are
/// linear, one per vertex or none.
#[derive(Clone, Debug, Default)]
pub struct Scalp {
    pub positions: Vec<Vec3>,
    pub indices: Vec<u32>,
    pub colors: Vec<Vec3>,
}

/// How to grow a coat (the API's GroomDesc, which documents each field).
/// Lists are empty where the style has none.
#[derive(Clone, Debug)]
pub struct GroomStyle {
    pub seed: u32,
    pub guides: u32,
    pub strands: u32,
    pub segments: u32,
    pub length: f32,
    pub width: f32,
    pub clump: f32,
    pub curl: f32,
    pub turns: f32,
    pub comb: Vec3,
    pub flow: Vec<Vec3>,
    pub lengths: Vec<f32>,
    /// Linear, one per vertex or none.
    pub tip_colors: Vec<Vec3>,
    pub tip_start: f32,
    pub density: Vec<f32>,
    pub roots: Vec<Vec3>,
    pub edges: Vec<Vec3>,
    pub stiffness: f32,
    pub drag: f32,
    pub separation: f32,
    pub hang: Option<Vec3>,
    pub tied: bool,
}

/// A point fixed on a triangle: its corners and the weights of the last two.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Root {
    pub corners: [u32; 3],
    pub u: f32,
    pub v: f32,
}

impl Root {
    pub fn mix<T>(&self, at: impl Fn(usize) -> T) -> T
    where
        T: std::ops::Mul<f32, Output = T> + std::ops::Add<Output = T>,
    {
        let [a, b, c] = self.corners.map(|i| at(i as usize));
        a * (1.0 - self.u - self.v) + b * self.u + c * self.v
    }

    pub fn position(&self, surface: &[Vec3]) -> Vec3 {
        self.mix(|i| surface[i])
    }

    /// The triangle's frame: along its first edge, across it and outwards.
    /// Zero axes for a collapsed triangle.
    pub fn frame(&self, surface: &[Vec3]) -> [Vec3; 3] {
        let [a, b, c] = self.corners.map(|i| surface[i as usize]);
        let x = (b - a).normalize_or_zero();
        let z = x.cross(c - a).normalize_or_zero();
        [x, z.cross(x), z]
    }
}

/// Any unit vector across `n`.
pub(crate) fn perpendicular(n: Vec3) -> Vec3 {
    n.cross(if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X })
        .normalize_or_zero()
}

struct Random(u32);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(self.0) / 4_294_967_296.0
    }
}

/// Samples roots by painted density. Area times mean density is the
/// integral over a linearly painted triangle: select a triangle by it, a
/// corner by its paint, then the corresponding barycentric basis
/// (Dirichlet 2,1,1 through four uniform spacings). No retries on sparse
/// masks.
struct Sampler<'a> {
    scalp: &'a Scalp,
    density: &'a [f32],
    ends: Vec<f64>,
}

impl<'a> Sampler<'a> {
    fn new(scalp: &'a Scalp, density: &'a [f32]) -> Result<Self, String> {
        let count = scalp.positions.len();
        if count == 0
            || !scalp.positions.iter().all(|p| p.is_finite())
            || !scalp.indices.len().is_multiple_of(3)
            || scalp.indices.iter().any(|&i| i as usize >= count)
        {
            return Err("the scalp needs finite positions and valid triangles".into());
        }
        if !density.is_empty()
            && (density.len() != count || density.iter().any(|d| !d.is_finite() || *d < 0.0))
        {
            return Err(format!(
                "density needs a weight of at least 0 for each of the scalp's {count} vertices"
            ));
        }
        let mut total = 0.0;
        let ends = scalp
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| scalp.positions[i as usize].as_dvec3());
                let weight: f64 = t.iter().map(|&i| weight(density, i)).sum();
                total += (b - a).cross(c - a).length() * weight;
                total
            })
            .collect();
        if total.is_nan() || total <= 0.0 {
            return Err("the scalp has no painted surface area".into());
        }
        Ok(Self {
            scalp,
            density,
            ends,
        })
    }

    /// The skin under the coat (m²), each part of it as far as it is painted
    /// next to the fullest.
    fn skin(&self) -> f32 {
        let full = (self.density.iter()).fold(0f32, |m, &d| m.max(d));
        let full = if self.density.is_empty() { 1.0 } else { full };
        // `ends` holds twice each area by three corners' paint.
        (self.ends[self.ends.len() - 1] / 6.0) as f32 / full
    }

    fn sample(&self, random: &mut Random) -> Root {
        let at = random.next() * self.ends[self.ends.len() - 1];
        let i = self
            .ends
            .partition_point(|&end| end <= at)
            .min(self.ends.len() - 1);
        let corners = self.scalp.indices.as_chunks::<3>().0[i];
        let [a, b, c] = corners.map(|i| weight(self.density, i));
        let pick = random.next() * (a + b + c);
        let mut cuts = [random.next(), random.next(), random.next()];
        cuts.sort_by(f64::total_cmp);
        let [_, y, z] = cuts;
        // Keep the original first edge as the axis for authored guides.
        let (u, v) = if pick < a {
            (z - y, 1.0 - z)
        } else if pick < a + b {
            (y, z - y)
        } else {
            (1.0 - z, y)
        };
        Root {
            corners,
            u: u as f32,
            v: v as f32,
        }
    }
}

fn weight(density: &[f32], i: u32) -> f64 {
    density.get(i as usize).map_or(1.0, |&d| f64::from(d))
}

/// Checks the style against itself and the scalp's vertex count.
fn validate(style: &GroomStyle, vertices: usize) -> Result<(), String> {
    let s = style;
    let (guides, strands, segments) = (
        u64::from(s.guides),
        u64::from(s.strands),
        u64::from(s.segments),
    );
    if guides == 0 || strands == 0 || !(1..=256).contains(&segments) {
        return Err("a groom needs guides, strands and 1 to 256 segments".into());
    }
    if guides * (segments + 1) > 1_000_000 || strands * (segments + 1) > 4_000_000 {
        return Err("a groom holds at most 1,000,000 guide and 4,000,000 strand points".into());
    }
    let sizes = [
        s.length,
        s.width,
        s.clump,
        s.curl,
        s.turns,
        s.stiffness,
        s.drag,
        s.separation,
    ];
    if !sizes.iter().all(|n| n.is_finite() && *n >= 0.0)
        || s.length == 0.0
        || s.width == 0.0
        || s.stiffness > 1.0
        || s.clump > 1.0
        || !s.comb.is_finite()
        || s.hang.is_some_and(|g| !g.is_finite())
    {
        return Err(
            "length and width must be positive, clump and stiffness 0 to 1, the rest at least 0"
                .into(),
        );
    }
    if !(0.0..1.0).contains(&s.tip_start) {
        return Err("tipStart must be at least 0 and below 1".into());
    }
    let per_vertex = |name: &str, len: usize, valid: bool| {
        if len != 0 && (len != vertices || !valid) {
            return Err(format!(
                "{name} needs one valid value for each of the scalp's {vertices} vertices"
            ));
        }
        Ok(())
    };
    per_vertex("flow", s.flow.len(), s.flow.iter().all(|f| f.is_finite()))?;
    per_vertex(
        "tipColors",
        s.tip_colors.len(),
        s.tip_colors.iter().all(|c| c.is_finite()),
    )?;
    per_vertex(
        "lengths",
        s.lengths.len(),
        s.lengths.iter().all(|l| l.is_finite() && *l > 0.0),
    )?;
    let edges = guides as usize * segments as usize;
    if !s.edges.is_empty()
        && (s.edges.len() != edges || s.edges.iter().any(|e| !e.is_finite() || *e == Vec3::ZERO))
    {
        return Err(format!(
            "edges needs {edges} finite edges longer than 0: one for each guide segment"
        ));
    }
    if !s.roots.is_empty() && s.roots.len() != guides as usize {
        return Err("roots needs one triangle and two weights for each guide".into());
    }
    Ok(())
}

/// An authored root: the triangle's number and the weights of its second
/// and third vertices.
fn authored(scalp: &Scalp, r: Vec3) -> Result<Root, String> {
    let corners = (r.x >= 0.0 && r.x.fract() == 0.0)
        .then(|| scalp.indices.as_chunks::<3>().0.get(r.x as usize))
        .flatten()
        .filter(|_| r.y >= 0.0 && r.z >= 0.0 && r.y + r.z <= 1.0)
        .ok_or("roots names a triangle or weights outside the scalp")?;
    Ok(Root {
        corners: *corners,
        u: r.y,
        v: r.z,
    })
}

impl Groom {
    /// Grows a coat on `scalp`, at rest.
    pub fn new(scalp: &Scalp, style: &GroomStyle) -> Result<Groom, String> {
        let vertices = scalp.positions.len();
        let sampler = Sampler::new(scalp, &style.density)?;
        validate(style, vertices)?;
        if !scalp.colors.is_empty()
            && (scalp.colors.len() != vertices || !scalp.colors.iter().all(|c| c.is_finite()))
        {
            return Err("the scalp's colours need one finite colour per vertex".into());
        }
        let mut random = Random(style.seed);
        let mut roots = Vec::with_capacity(style.guides as usize);
        let mut edges = Vec::with_capacity((style.guides * style.segments) as usize);
        for g in 0..style.guides as usize {
            let root = match style.roots.get(g) {
                Some(&r) => authored(scalp, r)?,
                None => sampler.sample(&mut random),
            };
            roots.push(root);
            guide_edges(scalp, style, &root, g, &mut random, &mut edges);
        }
        let coat = weave(scalp, style, &roots, &sampler, &mut random);
        Groom::at_rest(coat, roots, edges, scalp, style)
    }
}

/// Appends guide `g`'s rest edges, in its root triangle's frame.
fn guide_edges(
    scalp: &Scalp,
    style: &GroomStyle,
    root: &Root,
    g: usize,
    random: &mut Random,
    edges: &mut Vec<Vec3>,
) {
    let segments = style.segments as usize;
    let [fx, fy, fz] = root.frame(&scalp.positions).map(Vec3::as_dvec3);
    let lay = if style.flow.is_empty() {
        style.comb
    } else {
        root.mix(|i| style.flow[i])
    };
    let lay = lay.as_dvec3().try_normalize().unwrap_or(fz);
    let scale = if style.lengths.is_empty() {
        1.0
    } else {
        root.mix(|i| style.lengths[i])
    };
    let length = f64::from(style.length) * f64::from(scale);
    let side = perpendicular(lay.as_vec3()).as_dvec3();
    let other = lay.cross(side);
    // Authored edges take the same draws, so the strands keep their places.
    let phase = random.next();
    let step = length * (0.86 + 0.14 * random.next()) / segments as f64;
    if let Some(own) = style.edges.get(g * segments..(g + 1) * segments) {
        edges.extend_from_slice(own);
        return;
    }
    // It leaves the skin upright and has bent into its lay after this share:
    // hair, however long, within a centimetre and a half.
    let rise = (0.015 / length).min(1.0 / 3.0);
    let (curl, turns) = (f64::from(style.curl), f64::from(style.turns));
    for j in 0..segments {
        let t = (j as f64 + 0.5) / segments as f64;
        let (s, c) = og_core::math::double::sin_cos(TAU * (t * turns + phase));
        let wave = (side * c + other * s) * (curl * TAU * turns / length);
        let direction = fz.lerp(lay, (t / rise).min(1.0)) + wave;
        let edge = direction.try_normalize().unwrap_or(lay) * step;
        edges.push(DVec3::new(edge.dot(fx), edge.dot(fy), edge.dot(fz)).as_vec3());
    }
}

/// Samples the strands and links each to the three guides that move it.
fn weave(
    scalp: &Scalp,
    style: &GroomStyle,
    roots: &[Root],
    sampler: &Sampler<'_>,
    random: &mut Random,
) -> StrandCoat {
    let anchors: Vec<_> = roots
        .iter()
        .map(|r| (r.position(&scalp.positions), r.frame(&scalp.positions)[2]))
        .collect();
    let mut hairs = Vec::with_capacity(style.strands as usize);
    let mut reach = 0f32;
    for _ in 0..style.strands {
        let root = sampler.sample(random);
        let at = root.position(&scalp.positions);
        let normal = root.frame(&scalp.positions)[2];
        // On an ear or a folded scalp the Euclidean nearest guide can grow
        // out of the opposite face. Prefer the same hemisphere.
        let mut links = [(0u32, 0f32); 3];
        for (g, (anchor, outward)) in anchors.iter().enumerate() {
            let w = (normal.dot(*outward).max(0.0) / (anchor.distance(at) + 1e-6)).powi(2);
            if let Some(place) = links.iter().position(|l| w > l.1) {
                links[place..].rotate_right(1);
                links[place] = (g as u32, w);
            }
        }
        let total: f32 = links.iter().map(|l| l.1).sum();
        if total > 0.0 {
            links.iter_mut().for_each(|l| l.1 /= total);
        } else {
            let nearest = (0..anchors.len())
                .min_by(|&a, &b| {
                    let far = |g: usize| anchors[g].0.distance_squared(at);
                    far(a).total_cmp(&far(b))
                })
                .unwrap_or(0);
            links[0] = (nearest as u32, 1.0);
        }
        for (g, _) in links.iter().filter(|l| l.1 > 0.0) {
            reach = reach.max(anchors[*g as usize].0.distance(at));
        }
        let shade = (0.6 + random.next() * 0.65) as f32;
        let cut = (0.88 + random.next() * 0.12) as f32;
        let pigment = if scalp.colors.is_empty() {
            Vec3::ONE
        } else {
            root.mix(|i| scalp.colors[i])
        };
        hairs.push(Hair {
            root,
            guides: links.map(|l| l.0),
            weights: links.map(|l| l.1),
            // Tied hair reaches its tie.
            cut: if style.tied { 1.0 } else { cut },
            phase: (random.next() * TAU) as f32,
            flyaway: if shade < 0.66 { 8.0 } else { 1.8 },
            loose: 0.0,
            pigment: pigment * shade,
            tip: if style.tip_colors.is_empty() {
                Vec3::ZERO
            } else {
                root.mix(|i| style.tip_colors[i]) * shade
            },
        });
    }
    // Most hairs keep to their lock; the flyaways go their own way.
    for h in &mut hairs {
        let r = random.next() as f32;
        h.loose = if h.flyaway > 2.0 {
            0.4 + 0.6 * r
        } else {
            0.25 * r * r
        };
    }
    // The furthest `Hair::flyaway`, and half the ribbon.
    let stray = 8.5 * style.width;
    StrandCoat {
        skin: sampler.skin() / style.strands as f32,
        length: style.length,
        guides: style.guides,
        segments: style.segments,
        spans: 1,
        width: style.width,
        clump: style.clump,
        // Past every strand's end without tips.
        tip_start: if style.tip_colors.is_empty() {
            1.0
        } else {
            style.tip_start
        },
        // A strand leaves its guides by its root's distance from theirs,
        // twice where it gathers, more on a stretched scalp.
        margin: 3.0 * reach + stray,
        stray,
        hairs,
    }
}
