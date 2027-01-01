//! A plant's skeleton: its limbs, and where its leaves and flowers grow.
//!
//! The growth rules are ez-tree's (MIT, Daniel Greenheck 2024;
//! third_party/vegetation/ez-tree.LICENSE): each branch is a run of
//! sections that wander (`gnarliness`), turn (`twist`) and bend towards a
//! direction (`force`), and grows children at stratified places and turns
//! round it; a deciduous branch also continues from its own end, an
//! evergreen's children shorten towards its top. Rewritten here in metres,
//! on quaternions, with the engine's seeded [`Rng`] and `double` maths, so
//! a seed grows the same plant on every host.
//!
//! On top of them the crown competes for space and light (the crown's
//! `competition` above 0, a procedural plant): the plant grows once as
//! its levels say, the crown's envelope is fitted to where that growth
//! reached ([`Envelope::fit`]), and it grows again inside it, each child
//! leaving its parent at the brighter, emptier of a few turns round it,
//! each limb bending back in where it would leave the envelope and ending
//! past it, and each leaf kept with the light that reaches it, so the
//! crown fills its volume, dense outside and sparse within (Runions,
//! Lane and Prusinkiewicz 2007's space colonisation, as a steer on the
//! ez-tree rules rather than a replacement of them).

use super::PlantMesh;
use super::crown::{Envelope, Space, ground};
use super::desc::{
    CrownShape, Flowers, Growth, LEVELS, LeafShape, Lean, Leaves, MAX_BRANCHES, MAX_LEAVES, Plant,
};
use super::leaves::{Detail, grow_leaves};
use super::outline::{Outline, VARIANTS, hull};
use super::skeleton::{Topology, inside};
use super::textures::{Sprig, tuft_texture};

use glam::{DQuat, DVec3};
use og_core::math::double;
use og_core::rng::Rng;

#[derive(Clone)]
pub(super) struct Section {
    pub origin: DVec3,
    pub q: DQuat,
    pub radius: f64,
}

/// What a limb and everything on it sways about.
#[derive(Clone, Copy)]
pub(super) struct Sway {
    pub pivot: DVec3,
    pub stiffness: f64,
}

#[derive(Clone)]
pub(super) struct Limb {
    pub sections: Vec<Section>,
    pub segments: u32,
    pub base_radius: f64,
    pub sway: Sway,
    pub level: usize,
    /// The limb it leaves and that limb's radius where it leaves it
    /// (`None` for the trunk).
    pub parent: Option<(usize, f64)>,
    /// One that died, or a stub of one, or a root: no part of the crown.
    pub dead: bool,
}

/// A leaf or a flower: where it grows, its orientation and size, what it
/// sways with, the limb it grows on and how far along, and the light that
/// reaches it in the crown (0..1).
pub(super) struct Leaf {
    pub origin: DVec3,
    pub q: DQuat,
    pub size: f64,
    pub sway: Sway,
    pub limb: usize,
    pub at: f64,
    pub exposure: f64,
}

pub(super) struct Skeleton {
    pub limbs: Vec<Limb>,
    pub leaves: Vec<Leaf>,
    pub flowers: Vec<Leaf>,
    pub envelope: Option<Envelope>,
    /// [`super::CrownStats`]'s.
    pub ground_area: f64,
    pub leaf_area: f64,
}

/// A last limb, or the young end of a conifer's stem: the leaves on it are
/// this much of their size and none lower on it than `from`, and whether one of
/// them grows at its end.
struct Twig {
    limb: usize,
    scale: f64,
    from: f64,
    tip: bool,
}

impl Twig {
    /// Where its leaves lie along it.
    fn part(&self, lv: &Leaves) -> (f64, f64) {
        (lv.start.max(self.from), lv.end.max(self.from))
    }
}

/// The light in a crown and what its shade does to the leaves.
#[derive(Clone, Copy)]
struct Shade<'a> {
    env: Option<&'a Envelope>,
    space: Option<&'a Space>,
    shell: f64,
    competition: f64,
}

impl Shade<'_> {
    /// The shell accounts for light from the sides; overhead foliage
    /// attenuates the sky component even near the lower crown surface.
    fn exposure(&self, o: DVec3) -> f64 {
        match (self.env, self.space) {
            (Some(e), Some(space)) => {
                e.exposure(o, self.shell) * (1.0 - 0.5 * self.competition * (1.0 - space.sky(o)))
            }
            _ => 1.0,
        }
    }

    /// The share of the leaves seeing `light` that the shade keeps.
    fn keep(&self, light: f64) -> f64 {
        if self.env.is_none() {
            return 1.0;
        }
        1.0 - self.competition * 0.9 * (1.0 - light)
    }
}

/// `count` leaves along the last limb `twig` of `limbs`, and one at its end
/// when it bears one: each kept with the light reaching it.
fn leaf_out(
    lv: &Leaves,
    twig: &Twig,
    count: u32,
    limbs: &[Limb],
    shade: &Shade,
    (rng, shading): (&mut Rng, &mut Rng),
    leaves: &mut Vec<Leaf>,
) {
    let limb = &limbs[twig.limb];
    let v = lv.size_variance.clamp(0.0, 1.0);
    let mut leaf = |s: &Section, q: DQuat, at: f64, size: f64| {
        let light = shade.exposure(s.origin);
        if shade.env.is_none() || shading.next_f64() < shade.keep(light) {
            leaves.push(Leaf {
                origin: s.origin,
                q,
                size,
                sway: limb.sway,
                limb: twig.limb,
                at,
                exposure: light,
            });
        }
    };
    if twig.tip {
        let end = limb.sections.last().expect("a section");
        leaf(end, end.q, 1.0, lv.size * (1.0 + rng.range(-v, v)));
    }
    for (at, s, round) in spread(&limb.sections, count, twig.part(lv), lv.rows, rng) {
        let size = lv.size * twig.scale * (1.0 + rng.range(-v, v));
        leaf(&s, leaving(s.q, round, lv.angle), at, size);
    }
}

/// The ways and sizes of the flowers that open from one place of `f`'s, whose
/// own way is `q`: fanned round it, and hanging by the length of their stalks.
fn umbel(f: &Flowers, q: DQuat, rng: &mut Rng) -> Vec<(DQuat, f64)> {
    let across = if f.bloom > 0.0 { 2.0 * f.size } else { f.size };
    if f.cluster <= 1 && f.stalk <= 0.0 {
        return vec![(q, across)];
    }
    let offset = rng.next_f64();
    (0..f.cluster)
        .map(|i| {
            let round = double::TAU
                * (offset + (f64::from(i) + rng.range(-0.3, 0.3)) / f64::from(f.cluster));
            let out = if f.cluster > 1 {
                rng.range(28.0, 62.0)
            } else {
                0.0
            };
            let way = leaving(q, round, out) * DVec3::Y;
            let hangs = (f.stalk / 0.05).min(1.0) * rng.range(0.25, 0.7);
            let way = (way - DVec3::Y * hangs).normalize_or(DVec3::NEG_Y);
            let turned = turn(DVec3::Y, double::TAU * rng.next_f64());
            (arc(DVec3::Y, way) * turned, across * rng.range(0.85, 1.1))
        })
        .collect()
}

/// One side of a leaf of `p` one metre long (m²), as it is drawn: the mean
/// of a few, since a botanical blade's margin varies.
fn unit_leaf(p: &Plant, lv: &Leaves) -> f64 {
    const FEW: usize = 16;
    let still = Sway {
        pivot: DVec3::ZERO,
        stiffness: 0.0,
    };
    let few = Skeleton {
        limbs: Vec::new(),
        leaves: (0..FEW)
            .map(|_| Leaf {
                origin: DVec3::ZERO,
                q: DQuat::IDENTITY,
                size: 1.0,
                sway: still,
                limb: 0,
                at: 0.0,
                exposure: 1.0,
            })
            .collect(),
        flowers: Vec::new(),
        envelope: None,
        ground_area: 0.0,
        leaf_area: 0.0,
    };
    let mut drawn = PlantMesh::default();
    grow_leaves(&mut drawn, p, &few, Detail::Full);
    let at = |i: u32| glam::Vec3::from(drawn.leaves.positions[i as usize]).as_dvec3();
    let whole: f64 = (drawn.leaves.indices.as_chunks::<3>().0.iter())
        .map(|&[a, b, c]| 0.5 * (at(b) - at(a)).cross(at(c) - at(a)).length())
        .sum();
    // Where a texture cuts them they are leaf only inside it.
    let covered = if lv.shape == LeafShape::Blade && p.leaf_mesh.is_none() {
        let whole = if p.botanical {
            let steps = (0..256).map(|k| lv.outline.envelope((f64::from(k) + 0.5) / 256.0));
            steps.sum::<f64>() / 256.0
        } else {
            hull(&lv.outline, lv.width).area()
        };
        let variants = if p.botanical { 1 } else { VARIANTS * VARIANTS };
        let area = |v| Outline::new(&lv.outline, lv.width, v).area();
        (0..variants).map(area).sum::<f64>() / f64::from(variants) / whole
    } else if lv.shape == LeafShape::Shoot && p.leaf_mesh.is_none() {
        Sprig::new(lv).fill
    } else if lv.shape == LeafShape::Tuft && p.leaf_mesh.is_none() {
        let texels = tuft_texture();
        let texels = texels.as_chunks::<4>().0;
        texels.iter().filter(|t| t[3] >= 128).count() as f64 / texels.len() as f64
    } else {
        1.0
    };
    whole * covered / FEW as f64
}

struct Bud {
    origin: DVec3,
    q: DQuat,
    length: f64,
    radius: f64,
    level: usize,
    sections: u32,
    segments: u32,
    sway: Sway,
    authored: Option<usize>,
    parent: Option<(usize, f64)>,
    /// A conifer's leader, which stands up whatever its boughs bend to.
    leads: bool,
    /// It and all it bears are dead.
    dead: bool,
}

/// A turn of `angle` round the unit `axis`.
pub(super) fn turn(axis: DVec3, angle: f64) -> DQuat {
    let (s, c) = double::sin_cos(0.5 * angle);
    DQuat::from_xyzw(axis.x * s, axis.y * s, axis.z * s, c)
}

/// The turn taking unit `a` to unit `b` (the identity when they agree,
/// a half turn round x when they oppose).
pub(super) fn arc(a: DVec3, b: DVec3) -> DQuat {
    let axis = a.cross(b);
    let s = axis.length();
    if s < 1e-12 {
        return if a.dot(b) >= 0.0 {
            DQuat::IDENTITY
        } else {
            turn(DVec3::X, double::PI)
        };
    }
    turn(axis / s, double::atan2(s, a.dot(b)))
}

/// Between two orientations, without a transcendental.
fn between(a: DQuat, b: DQuat, t: f64) -> DQuat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    (a * (1.0 - t) + b * t).normalize()
}

/// A place `at` (0..1) along a branch's sections.
fn along(sections: &[Section], at: f64) -> Section {
    let last = sections.len() - 1;
    let f = at.clamp(0.0, 1.0) * last as f64;
    let i = (f.floor() as usize).min(last);
    let (a, b) = (&sections[i], &sections[(i + 1).min(last)]);
    let t = f - i as f64;
    Section {
        origin: a.origin.lerp(b.origin, t),
        q: between(a.q, b.q, t),
        radius: a.radius + (b.radius - a.radius) * t,
    }
}

/// `0..count` shuffled (Fisher-Yates).
fn shuffled(count: usize, rng: &mut Rng) -> Vec<usize> {
    let mut v: Vec<usize> = (0..count).collect();
    for k in (1..count).rev() {
        let r = ((rng.next_f64() * (k + 1) as f64).floor() as usize).min(k);
        v.swap(k, r);
    }
    v
}

/// The orientation of something leaving a branch whose own is `q`, turned
/// `round` radians round it and `angle` degrees from it.
fn leaving(q: DQuat, round: f64, angle: f64) -> DQuat {
    (q * turn(DVec3::Y, round) * turn(DVec3::X, angle * double::PI / 180.0)).normalize()
}

/// `count` places along a branch from `start` to `end` and turns round it,
/// both stratified (a slot each, jittered) and paired at random, so they
/// are spread without a spiral: each as (where along, the branch there,
/// the turn round it).
fn spread(
    sections: &[Section],
    count: u32,
    (start, end): (f64, f64),
    rows: u32,
    rng: &mut Rng,
) -> Vec<(f64, Section, f64)> {
    let count = count as usize;
    let offset = rng.next_f64();
    let start = start.clamp(0.0, 1.0);
    let step = (end.clamp(start, 1.0) - start) / count.max(1) as f64;
    let slots = shuffled(count, rng);
    (0..count)
        .map(|i| {
            let at = start + (i as f64 + rng.next_f64()) * step;
            let s = along(sections, at);
            let jitter = rng.range(-0.5, 0.5);
            let round = if rows == 0 {
                double::TAU * (offset + (slots[i] as f64 + jitter) / count as f64)
            } else {
                // In rows, taken in turn along the branch: the first to
                // its side, where the ground's level crosses it (anywhere
                // round a branch that stands upright).
                let side = (s.q * DVec3::Y).cross(DVec3::Y);
                let first = if side.length_squared() < 1e-6 {
                    double::TAU * offset
                } else {
                    let local = s.q.inverse() * side.normalize();
                    double::atan2(local.x, local.z)
                };
                first + double::TAU * (i as u32 % rows) as f64 / f64::from(rows) + 0.3 * jitter
            };
            (at, s, round)
        })
        .collect()
}

/// `count` places along an evergreen trunk arranged in natural branch whorls
/// (tiered layers with golden-angle rotation, the limbs of each leaving the
/// stem at heights of their own). `between`: it branches between its whorls
/// too, so the limbs of each year share out the whole of its growth and none of
/// the stem stands bare.
fn spread_whorls(
    sections: &[Section],
    count: u32,
    per_whorl: usize,
    between: bool,
    (start, end): (f64, f64),
    rng: &mut Rng,
) -> Vec<(f64, Section, f64)> {
    let count = count as usize;
    let start = start.clamp(0.0, 1.0);
    let end = end.clamp(start, 1.0);
    let tiers = count.div_ceil(per_whorl).max(1);
    let tier_step = (end - start) / tiers as f64;
    let offset = rng.next_f64() * double::TAU;
    let golden = 2.399963229728653;
    let mut out = Vec::with_capacity(count);
    for t in 0..tiers {
        let lo = t * count / tiers;
        let hi = (t + 1) * count / tiers;
        let n = hi - lo;
        // No two years grew the stem alike.
        let tier_at = start + (t as f64 + 0.5 + rng.range(-0.3, 0.3)) * tier_step;
        let base_round = offset + t as f64 * golden;
        for j in 0..n {
            let stray = rng.range(-0.45, 0.45);
            let at = if between {
                // Not a spiral up the stem: next to a limb stands one across.
                let slot = (2 * j) % n + usize::from(n % 2 == 0 && 2 * j >= n);
                start + (t as f64 + (slot as f64 + 0.5 + stray) / n as f64) * tier_step
            } else {
                tier_at + stray * tier_step
            }
            .clamp(start, 0.99);
            let s = along(sections, at);
            let round =
                base_round + double::TAU * (j as f64 + rng.range(-0.18, 0.18)) / n.max(1) as f64;
            out.push((at, s, round));
        }
    }
    out
}

/// The share of the stem of `p` that stands bare under its crown: its
/// neighbours' shade has killed the limbs there. A pine 13 m tall keeps a crown
/// some 45% of its height where trees stand 3 m apart, 70% at 6 m; a spruce,
/// whose limbs bear more shade, 55% and 80%.
pub(super) fn bole(p: &Plant) -> f64 {
    if p.stand <= 0.0 {
        return 0.0;
    }
    double::exp(-p.clears() * p.stand / p.level[0].length.max(1e-6)).min(0.95)
}

/// The outline of a conifer that keeps its lead, a superellipse of this power
/// (1: a cone, 2: an ellipse): spruces measured in stands average 1.42
/// (Rautiainen et al. 2008, *Silva Fennica* 42(1)).
const SPIRE: f64 = 1.42;

/// The level direction of a bearing about +Y from +Z towards +X.
fn bearing(b: f64) -> DVec3 {
    let (sin, cos) = double::sin_cos(b);
    DVec3::new(sin, 0.0, cos)
}

/// How many times its length a limb leaving the stem along `ahead` grows
/// in a crown leaning as `lean`.
fn sided(lean: &Lean, ahead: DVec3) -> f64 {
    let c = ahead
        .with_y(0.0)
        .normalize_or_zero()
        .dot(bearing(lean.bearing));
    1.0 + lean.crown * if c > 0.0 { 0.35 * c } else { 0.7 * c }
}

/// What is left of a limb that died, leaving its stem at `s`: bent once,
/// its end broken off.
fn stub(s: &Section, round: f64, angle: f64, length: f64, radius: f64) -> Vec<Section> {
    let q = leaving(s.q, round, angle);
    let bent = (q * turn(DVec3::X, -0.25)).normalize();
    let elbow = s.origin + q * DVec3::Y * (0.6 * length);
    let end = elbow + bent * DVec3::Y * (0.4 * length);
    [
        (s.origin, q, radius),
        (elbow, bent, 0.7 * radius),
        (end, bent, 0.45 * radius),
        (end + bent * DVec3::Y * (0.5 * radius), bent, 1e-4),
    ]
    .map(|(origin, q, radius)| Section { origin, q, radius })
    .into()
}

/// The roots of `p` round the foot of `stem`: ridges off its flare that come
/// down to the ground and go into it, sooner where the ground is level or
/// rises and later down a slope.
fn roots(p: &Plant, stem: &Limb, rng: &mut Rng) -> Vec<Limb> {
    const SECTIONS: u32 = 8;
    let (foot, r) = (stem.sections[0].origin, stem.sections[0].radius);
    let first = rng.next_f64();
    (0..p.roots.count)
        .map(|i| {
            let slot = first + (f64::from(i) + rng.range(-0.3, 0.3)) / f64::from(p.roots.count);
            let mut round = double::TAU * slot;
            let reach = p.roots.reach.max(r) * rng.range(0.55, 1.0);
            let thick = r * rng.range(0.2, 0.42);
            let step = reach / f64::from(SECTIONS);
            // How far along it goes under level ground.
            let under = 0.25 + 0.6 * p.roots.bare;
            let mut at = foot + bearing(round) * (0.55 * r);
            let mut points = Vec::with_capacity(SECTIONS as usize + 1);
            for k in 0..=SECTIONS {
                let t = f64::from(k) / f64::from(SECTIONS);
                let flare = 1.1 * r * (1.0 - (2.2 * t).min(1.0)) * (1.0 - (2.2 * t).min(1.0));
                let radius = thick * (1.0 - 0.8 * t);
                let dive = 0.4 * reach * (t * t - under * under * t.min(under) / under);
                points.push((at.with_y(foot.y + flare - dive), radius));
                round += rng.range(-0.42, 0.42);
                at += bearing(round) * step;
            }
            let last = points.len() - 1;
            let sections = (0..=last)
                .map(|k| {
                    let ahead = points[(k + 1).min(last)].0 - points[k.saturating_sub(1)].0;
                    Section {
                        origin: points[k].0,
                        q: arc(DVec3::Y, ahead.normalize_or(DVec3::NEG_Y)),
                        radius: points[k].1,
                    }
                })
                .collect();
            Limb {
                sections,
                segments: 6,
                base_radius: thick,
                sway: stem.sway,
                level: 1,
                parent: None,
                dead: true,
            }
        })
        .collect()
}

/// How many branches and leaves `p` grows at most.
fn counts(p: &Plant, topo: &Topology) -> (u64, u64) {
    let levels = (p.levels as usize).min(LEVELS - 1);
    let own = u64::from(p.growth == Growth::Deciduous);
    let (mut at, mut branches) = (1u64, 1u64);
    for level in p.level.iter().take(levels) {
        at = at.saturating_mul(u64::from(level.children) + own);
        branches = branches.saturating_add(at);
    }
    // An area index is held to the limit where it is met.
    let per = p
        .leaves
        .map_or(0, |l| l.area_index.map_or(u64::from(l.count) + own, |_| 0))
        + p.flowers.map_or(0, |f| {
            let each = if f.bloom > 0.0 {
                1
            } else {
                u64::from(f.petals) + 1
            };
            (u64::from(f.count) + 1) * u64::from(f.cluster) * each
        });
    if !p.branches.is_empty() {
        let terminal = topo.children.iter().filter(|c| c.is_empty()).count() as u64;
        return (p.branches.len() as u64, terminal * per);
    }
    (branches, at.saturating_mul(per))
}

/// Grows `p`'s skeleton (see the module's doc).
pub(super) fn grow(p: &Plant, topo: &Topology) -> Result<Skeleton, String> {
    let (branches, leaves) = counts(p, topo);
    if branches > MAX_BRANCHES || leaves > MAX_LEAVES {
        return Err(format!(
            "grows {branches} branches and {leaves} leaves and petals (at most {MAX_BRANCHES} and {MAX_LEAVES}): fewer children, levels or leaves"
        ));
    }
    let free = run(p, topo, None)?;
    // The crown: where the limbs past the trunk and the leaves reached,
    // from the foot of the lowest limb that leaves the trunk, round the
    // trunk's top (a trunk the wind bent carries its crown with it; the
    // limbs' own mean would lean the crown wherever a few of them happened
    // to grow, and competing for that crown would lean it further).
    let base = free
        .limbs
        .iter()
        .filter(|l| l.level == 1 && !l.dead)
        .map(|l| l.sections[0].origin.y)
        .fold(f64::INFINITY, f64::min);
    let points: Vec<DVec3> = free
        .limbs
        .iter()
        .filter(|l| l.level >= 1 && !l.dead)
        .flat_map(|l| l.sections.iter().map(|s| s.origin))
        .chain(free.leaves.iter().map(|l| l.origin))
        .collect();
    let top = free
        .limbs
        .first()
        .and_then(|t| t.sections.last())
        .map_or(DVec3::ZERO, |s| s.origin);
    let envelope = base
        .is_finite()
        .then(|| Envelope::fit(p.crown_shape(), &points, [top.x, top.z], base));
    let Some(Some(env)) = envelope else {
        return Ok(free);
    };
    // A one-sided crown stands off its stem; a spire's tip stays over it.
    let env = if p.lean.crown > 0.0 && p.crown_shape() != CrownShape::Cone {
        env.shifted(0.3 * p.lean.crown, bearing(p.lean.bearing))
    } else {
        env
    };
    let procedural = p.branches.is_empty();
    if procedural && p.crown.competition > 0.0 {
        // Approximate each blade's projected area by half its bounding
        // rectangle. The forecast doesn't depend on mesh detail or colour.
        let width = p.leaves.map_or(0.0, |l| l.width);
        let foliage = free
            .leaves
            .iter()
            .map(|l| (l.origin, 0.5 * width * l.size * l.size));
        let space = Space::new(&env, foliage);
        drop(free);
        run(p, topo, Some((&env, space)))
    } else {
        let mut s = free;
        let shell = 0.25 + 0.75 * p.crown.density;
        for l in s.leaves.iter_mut().chain(s.flowers.iter_mut()) {
            l.exposure = env.exposure(l.origin, shell);
        }
        s.envelope = Some(env);
        Ok(s)
    }
}

/// A conifer's leader, as a share of its stem's length.
const LEADER: f64 = 0.035;

/// The tiers from its top down within which a conifer's stem still bears its
/// needles: a shoot keeps them some years. Bare, the leader stood over a gap.
const GREEN_TIERS: u32 = 2;

/// How far a force upwards turns a limb in all, in radians for a strength of
/// 1: 15 degrees by the default 0.015.
const LIFT: f64 = 17.5;

/// About how far (m) a weeping crown's hanging limb arches before it
/// hangs straight down.
const HANG: f64 = 1.4;

/// The most of its own length a limb grows to reach the crown's surface
/// ([`stretch`]). Measured on four trees and five seeds against five
/// photographed solitary broadleaves, whose outlines stray 6 to 13% from
/// smooth: at 1.5 three of the four trees do too, at 2 every one is
/// smoother than any photograph, a clipped ball.
const LONGEST: f64 = 1.5;

/// How many times its `length` a deciduous limb of `level` leaving
/// `origin` along `ahead` grows for the crown's fill. The room there to the
/// surface is shared by it and the limbs that go on from its end, each of
/// which measures its own again. A limb with too little room keeps its
/// length: it bends back at the surface, and cutting it only narrows the
/// crown. So do a weeping crown's last limbs, which hang past the surface.
/// A limb keeps its thickness: thickened with their length, the twigs
/// showed through a crown whose leaves hide them as they are.
fn stretch(
    p: &Plant,
    env: &Envelope,
    (origin, ahead): (DVec3, DVec3),
    length: f64,
    level: usize,
) -> f64 {
    let levels = (p.levels as usize).min(LEVELS - 1);
    let hangs = level == levels && p.crown_shape() == CrownShape::Weeping;
    if p.crown.fill == 0.0 || p.growth != Growth::Deciduous || hangs {
        return 1.0;
    }
    let onward: f64 = p.level[level + 1..=levels].iter().map(|l| l.length).sum();
    let room = env.reach(origin, ahead) / (length + onward).max(1e-9);
    1.0 + p.crown.fill * (room.clamp(1.0, LONGEST) - 1.0)
}

/// One growth of `p`: as its levels say, or inside `env` competing for
/// space ([`grow`]).
fn run(
    p: &Plant,
    topo: &Topology,
    forecast: Option<(&Envelope, Space)>,
) -> Result<Skeleton, String> {
    let levels = (p.levels as usize).min(LEVELS - 1);
    let competition = p.crown.competition.clamp(0.0, 1.0);
    let shell = 0.25 + 0.75 * p.crown.density.clamp(0.0, 1.0);
    let (env, mut space) = forecast.unzip();
    let mut rng = Rng::new(p.seed);
    // Colours, flowers and the shade's pruning draw from their own
    // sequences, so changing one leaves the plant's shape alone.
    let mut flowering = rng.fork("plant flowers");
    let mut shading = rng.fork("plant shade");
    let mut vigour = rng.fork("conifer vigour");
    let mut ageing = rng.fork("plant veteran");
    let mut breaking = rng.fork("plant snags");
    let mut losing = rng.fork("plant loss");
    let old = p.veteran;
    let (lean, loss) = (p.lean, p.loss);
    // The part of the stem the crown stands on.
    let foot = bole(p).max(p.level[1].start).min(0.95);
    let target = p.force_direction.normalize_or(DVec3::Y);
    let lifts = p.force_strength * target.y > 0.0;
    let trunk = p.level[0];
    let authored = p.branches.first();
    let root = authored.map_or_else(
        || p.path.first().copied().unwrap_or(DVec3::ZERO),
        |b| b.path[0],
    );
    let mut queue = std::collections::VecDeque::new();
    // The axis a leaning foot turns about, and the sections it rights over.
    let tipping = DVec3::Y.cross(bearing(lean.bearing));
    let righting = trunk.sections.max(1).div_ceil(3);
    queue.push_back(Bud {
        origin: root,
        q: if lean.sweep > 0.0 {
            turn(tipping, lean.sweep)
        } else {
            DQuat::IDENTITY
        },
        length: trunk.length.max(0.0) * (1.0 - old.rounding * ageing.range(0.0, 0.16)),
        radius: authored.map_or(trunk.radius.max(1e-4), |b| b.radii[0]),
        level: 0,
        sections: if let Some(b) = authored {
            b.path.len() as u32 - 1
        } else if p.path.is_empty() {
            trunk.sections.max(1)
        } else {
            p.path.len() as u32 - 1
        },
        segments: authored.map_or(trunk.segments.max(3), |b| b.segments),
        sway: Sway {
            pivot: root,
            stiffness: 1.0,
        },
        authored: authored.map(|_| 0),
        parent: None,
        leads: false,
        dead: loss.dead >= 1.0,
    });
    let mut limbs: Vec<Limb> = Vec::new();
    let mut stubs: Vec<Limb> = Vec::new();
    let mut twigs: Vec<Twig> = Vec::new();
    let mut leaves: Vec<Leaf> = Vec::new();
    let mut flowers: Vec<Leaf> = Vec::new();
    while let Some(bud) = queue.pop_front() {
        let l = p.level[bud.level.min(LEVELS - 1)];
        let authored = bud.authored.map(|i| &p.branches[i]);
        let path = authored.map_or(
            if bud.level == 0 {
                p.path.as_slice()
            } else {
                &[]
            },
            |b| b.path.as_slice(),
        );
        let last_level = bud
            .authored
            .map_or(bud.level == levels, |i| topo.children[i].is_empty());
        // A weeping crown's last limbs hang: they arch out of their parent,
        // fall to hang straight down and are the crown's curtain, so the
        // crown neither stops them nor bends them back in.
        let hanging = last_level
            && bud.level > 0
            && authored.is_none()
            && p.crown_shape() == CrownShape::Weeping;
        let step = bud.length / bud.sections as f64;
        let mut sections = Vec::with_capacity(bud.sections as usize + 1);
        let (mut origin, mut q) = (bud.origin, bud.q);
        // A limb past the trunk that leaves the crown far behind stops.
        let mut outside = false;
        for i in 0..=bud.sections {
            let t = i as f64 / bud.sections as f64;
            let guided = !path.is_empty();
            if guided {
                origin = path[i as usize];
                let k = (i as usize).min(path.len() - 2);
                q = arc(DVec3::Y, (path[k + 1] - path[k]).normalize());
            }
            let radius = if let Some(b) = authored {
                b.radii[i as usize]
            } else if i == bud.sections && last_level {
                1e-4
            } else {
                bud.radius * (1.0 - l.taper.clamp(0.0, 1.0) * t)
            }
            .max(1e-4);
            sections.push(Section { origin, q, radius });
            if guided {
                continue;
            }
            if let Some(env) = env
                && bud.level > 0
                && !hanging
                && env.depth(origin)
                    > if p.crown_shape() == CrownShape::Cone {
                        1.18
                    } else {
                        1.3
                    }
            {
                outside = true;
                break;
            }
            origin += q * DVec3::Y * step;
            // Thin branches wander more (at most four times as much).
            let units = radius / p.unit;
            let mut g = (1.0 / units.sqrt()).clamp(1.0, 4.0) * l.gnarliness;
            if bud.level == 0 {
                // Its leader dead or outgrown, the stem goes on crooked.
                g += 0.2 * old.rounding * ((t - foot) / (1.0 - foot)).max(0.0);
            }
            let (gx, gz) = (rng.range(-g, g), rng.range(-g, g));
            q = q * turn(DVec3::X, gx) * turn(DVec3::Z, gz) * turn(DVec3::Y, l.twist);
            // Towards the force's direction (up to `full`), or away from it
            // when negative (up to `PI - full` toward `-target`), never past.
            let up = q * DVec3::Y;
            let axis = up.cross(target);
            let sin_full = axis.length();
            if sin_full > 1e-6 && p.force_strength != 0.0 && !bud.leads {
                let full = double::atan2(sin_full, up.dot(target));
                let mut give = 1.0 / units;
                if lifts && bud.level > 0 {
                    // Thin wood hangs by its weight, but light only turns
                    // its tips: it keeps the way it left its parent.
                    let n = f64::from(bud.sections);
                    give = give.min(LIFT * 2.0 * (f64::from(i) + 1.0) / (n * (n + 1.0)));
                }
                let by = (p.force_strength * give).clamp(-(std::f64::consts::PI - full), full);
                q = turn(axis / sin_full, by) * q;
            }
            if bud.level == 0 && lean.sweep > 0.0 && i < righting {
                q = turn(tipping, -lean.sweep / f64::from(righting)) * q;
            }
            // Mature conifer limbs sag under the load of their sprays,
            // but the growing tips turn back toward the sky.
            if p.growth == Growth::Evergreen && bud.level == 1 && levels > 1 {
                let direction = q * DVec3::Y;
                let lift = direction.cross(DVec3::Y);
                if lift.length_squared() > 1e-8 {
                    let load = (bud.length / l.length.max(1e-6)).min(1.0);
                    let pitch = (1.65 * t * t - 0.48 * load) / f64::from(bud.sections);
                    q = turn(lift.normalize(), pitch) * q;
                }
            }
            if hanging {
                // Down, a share of the way each section: hanging within
                // about `HANG` metres of where it leaves its parent.
                let to = arc(q * DVec3::Y, DVec3::NEG_Y);
                q = between(DQuat::IDENTITY, to, (step / HANG).min(1.0)) * q;
            } else if let Some(env) = env
                && bud.level > 0
            {
                // Back into the crown where the next section would leave it.
                let next = origin + q * DVec3::Y * step;
                let over = env.depth(next) - 1.0;
                if over > 0.0 {
                    let dir = q * DVec3::Y;
                    let to = arc(dir, env.inward(origin));
                    let (gain, cap) = if p.crown_shape() == CrownShape::Cone {
                        (0.8, 0.35)
                    } else {
                        (1.8, 0.65)
                    };
                    let bend = (competition * gain * over).clamp(0.0, cap);
                    q = between(DQuat::IDENTITY, to, bend) * q;
                }
            }
            q = q.normalize();
        }
        let kept = sections
            .iter()
            .position(|s| !inside(p, s.origin))
            .unwrap_or(sections.len());
        let clipped = kept != sections.len() || outside;
        sections.truncate(kept);
        if sections.len() < 2 {
            continue;
        }
        // How much of the stem still stands.
        let mut whole = 1.0;
        if bud.level == 0 && loss.top > 0.0 {
            let all = sections.len() - 1;
            let left = (((1.0 - loss.top) * all as f64).round() as usize).clamp(1, all);
            sections.truncate(left + 1);
            whole = left as f64 / all as f64;
        }
        if clipped && let Some(s) = sections.last_mut() {
            s.radius = 1e-4;
        }
        let last_level = last_level || clipped;
        let me = limbs.len();
        if let Some(space) = &mut space {
            for w in sections.windows(2) {
                space.add_segment(w[0].origin, w[1].origin, 1.0);
            }
        }
        let end = sections
            .last()
            .map(|s| (s.origin, s.q, s.radius))
            .expect("a section");
        // A limb leaving the trunk sways about where it leaves it, stiffer
        // the thicker it is; everything on it sways with it.
        let child_sway = |origin: DVec3, radius: f64| {
            if bud.level == 0 {
                Sway {
                    pivot: origin,
                    stiffness: (0.3 + 0.6 * radius / bud.radius.max(1e-4)).clamp(0.3, 0.9),
                }
            } else {
                bud.sway
            }
        };
        limbs.push(Limb {
            sections,
            segments: bud.segments,
            base_radius: bud.radius,
            sway: bud.sway,
            level: bud.level,
            parent: bud.parent,
            dead: bud.dead && bud.level > 0,
        });
        let sections = &limbs[me].sections;
        let shade = Shade {
            env,
            space: space.as_ref(),
            shell,
            competition,
        };
        if p.growth == Growth::Deciduous && !last_level && authored.is_none() && whole == 1.0 {
            let length = p.level[bud.level + 1].length.max(0.0);
            let onward = (end.0, end.1 * DVec3::Y);
            let length =
                length * env.map_or(1.0, |env| stretch(p, env, onward, length, bud.level + 1));
            queue.push_back(Bud {
                origin: end.0,
                q: end.1,
                length,
                radius: end.2,
                level: bud.level + 1,
                // Its parent's counts: it grows from its end ring.
                sections: bud.sections,
                segments: bud.segments,
                sway: child_sway(end.0, end.2),
                authored: None,
                parent: Some((me, end.2)),
                leads: false,
                dead: bud.dead,
            });
        }
        // A conifer's leader: the year's shoot its stem ends in, needles all
        // along it.
        if p.growth == Growth::Evergreen
            && bud.level == 0
            && levels > 0
            && authored.is_none()
            && whole == 1.0
            && old.rounding < 1.0
        {
            let c = p.level[levels];
            queue.push_back(Bud {
                origin: end.0,
                q: end.1,
                length: LEADER * l.length * (1.0 - old.rounding),
                radius: end.2,
                level: levels,
                sections: c.sections.max(1),
                segments: c.segments.max(3),
                sway: child_sway(end.0, end.2),
                authored: None,
                parent: Some((me, end.2)),
                leads: true,
                dead: bud.dead,
            });
        }
        let parent_scale = if bud.level == 0 || l.length <= 1e-6 {
            1.0
        } else {
            (bud.length / l.length).clamp(0.08, 1.0)
        };
        // What blooms before its leaves does so along the limbs its twigs grow
        // from too, on spurs of their older wood.
        if let Some(f) = (p.flowers.as_ref())
            .filter(|f| f.bloom > 0.0 && bud.level + 1 == levels && bud.level > 0 && !bud.dead)
        {
            let twig = p.level[levels].length.max(0.05);
            let count = (f64::from(f.count) * bud.length / twig).round().min(200.0) as u32;
            for (at, s, round) in spread(sections, count, (0.25, 1.0), 0, &mut flowering) {
                let q = leaving(s.q, round, 70.0);
                flowers.extend(
                    umbel(f, q, &mut flowering)
                        .into_iter()
                        .map(|(q, size)| Leaf {
                            origin: s.origin,
                            q,
                            size,
                            sway: bud.sway,
                            limb: me,
                            at,
                            exposure: shade.exposure(s.origin),
                        }),
                );
            }
        }
        if last_level && bud.dead {
            // Bare.
        } else if last_level {
            let twig = Twig {
                limb: me,
                scale: if p.growth == Growth::Evergreen {
                    0.5 + 0.5 * parent_scale
                } else {
                    1.0
                },
                from: 0.0,
                tip: p.growth != Growth::Evergreen && p.leaves.is_some_and(|lv| lv.end >= 1.0),
            };
            if let Some(lv) = p.leaves.as_ref().filter(|lv| lv.area_index.is_none()) {
                let draws = (&mut rng, &mut shading);
                leaf_out(lv, &twig, lv.count, &limbs, &shade, draws, &mut leaves);
            }
            twigs.push(twig);
            if let Some(f) = &p.flowers {
                let mut opens = |origin: DVec3, q: DQuat, at: f64, rng: &mut Rng| {
                    flowers.extend(umbel(f, q, rng).into_iter().map(|(q, size)| Leaf {
                        origin,
                        q,
                        size,
                        sway: bud.sway,
                        limb: me,
                        at,
                        exposure: shade.exposure(origin),
                    }));
                };
                if flowering.next_f64() < f.share {
                    opens(end.0, end.1, 1.0, &mut flowering);
                }
                for (at, s, round) in spread(sections, f.count, (0.2, 1.0), 0, &mut flowering) {
                    let q = leaving(s.q, round, 70.0);
                    opens(s.origin, q, at, &mut flowering);
                }
            }
        } else if let Some(i) = bud.authored {
            for &child in &topo.children[i] {
                let b = &p.branches[child];
                let at_parent = attachment_radius(sections, b.path[0]);
                queue.push_back(Bud {
                    origin: b.path[0],
                    q: DQuat::IDENTITY,
                    length: 0.0,
                    radius: b.radii[0],
                    level: topo.depths[child],
                    sections: b.path.len() as u32 - 1,
                    segments: b.segments,
                    sway: child_sway(b.path[0], b.radii[0]),
                    authored: Some(child),
                    parent: Some((me, at_parent)),
                    leads: false,
                    dead: false,
                });
            }
        } else {
            let c = p.level[bud.level + 1];
            let child_count = if p.growth == Growth::Evergreen && bud.level >= 1 {
                ((f64::from(l.children) * (0.35 + 0.65 * parent_scale)).round() as u32)
                    .clamp(3.min(l.children), l.children)
            } else {
                l.children
            };
            let child_count = if whole < 1.0 {
                (f64::from(child_count) * whole).round() as u32
            } else {
                child_count
            };
            let whorled = p.growth == Growth::Evergreen && bud.level == 0 && child_count >= 8;
            let per_whorl = if child_count < 16 { 4 } else { 5 };
            // Laterals on a conifer form two ranks along the bough,
            // leaving gaps between tiers instead of a cylindrical brush.
            let lateral = p.growth == Growth::Evergreen && bud.level == 1;
            // An open crown's limbs bear on their outer part alone.
            let start = if bud.level == 1 {
                c.start + old.opening * (0.55 - c.start).max(0.0)
            } else {
                c.start
            };
            let places = if whorled {
                // Firs and spruces do, which keep their lead for life; a pine
                // branches at its whorls alone.
                let between = p.veteran.rounding == 0.0;
                spread_whorls(
                    sections,
                    child_count,
                    per_whorl,
                    between,
                    (start, 1.0),
                    &mut rng,
                )
            } else {
                spread(
                    sections,
                    child_count,
                    (start, 1.0),
                    if lateral { 2 } else { c.rows },
                    &mut rng,
                )
            };
            // A whorl grows as well as its year was, each a different one.
            let tiers = if whorled {
                places.len().div_ceil(per_whorl)
            } else {
                0
            };
            let green =
                tiers > 0 && whole == 1.0 && old.rounding < 1.0 && !bud.dead && p.leaves.is_some();
            // The younger, the denser.
            let green_tiers = if green { GREEN_TIERS } else { 0 };
            for down in 1..=green_tiers {
                let twig = Twig {
                    limb: me,
                    scale: 1.0,
                    from: 1.0 - f64::from(down) * (1.0 - start) / tiers as f64,
                    tip: false,
                };
                if let Some(lv) = p.leaves.as_ref().filter(|lv| lv.area_index.is_none()) {
                    let draws = (&mut rng, &mut shading);
                    leaf_out(lv, &twig, lv.count, &limbs, &shade, draws, &mut leaves);
                }
                twigs.push(twig);
            }
            let years: Vec<f64> = (0..tiers).map(|_| vigour.range(0.68, 1.08)).collect();
            let grown = places.len();
            // Those the stand's shade has killed are gone from the stem.
            let bole = if bud.level == 0 { bole(p) } else { 0.0 };
            for (i, (at, s, round)) in places.into_iter().enumerate() {
                // Of the stem as it stood whole.
                let at = at * whole;
                if bud.level == 0 && loss.broken > 0.0 && losing.next_f64() < loss.broken {
                    let length = c.length * losing.range(0.06, 0.3);
                    let sway = child_sway(s.origin, c.radius * s.radius);
                    let stub = stub(&s, round, c.angle, length, c.radius * s.radius);
                    if at >= bole && stub.iter().all(|s| inside(p, s.origin)) {
                        stubs.push(Limb {
                            sections: stub,
                            segments: c.segments.clamp(3, 5),
                            base_radius: c.radius * s.radius,
                            sway,
                            level: 1,
                            parent: Some((me, s.radius)),
                            dead: true,
                        });
                    }
                    continue;
                }
                let lost = bud.level == 0 && ageing.next_f64() < 0.75 * old.opening;
                if lost || at < bole {
                    let left = old.snags
                        * if at < bole {
                            0.3 + 0.7 * at / bole
                        } else {
                            1.0
                        };
                    if breaking.next_f64() < left {
                        let angle = c.angle + breaking.range(-14.0, 14.0);
                        let length = old.snag_length * breaking.range(0.25, 1.0);
                        let sway = child_sway(s.origin, c.radius * s.radius);
                        let stub = stub(&s, round, angle, length, 0.8 * c.radius * s.radius);
                        if stub.iter().all(|s| inside(p, s.origin)) {
                            stubs.push(Limb {
                                sections: stub,
                                segments: c.segments.clamp(3, 5),
                                base_radius: 0.8 * c.radius * s.radius,
                                sway,
                                level: 1,
                                parent: Some((me, s.radius)),
                                dead: true,
                            });
                        }
                    }
                    continue;
                }
                // How far up the crown.
                let up = ((at - foot) / (1.0 - foot)).clamp(0.0, 1.0);
                let dead = bud.dead
                    || bud.level == 0 && loss.dead > 0.0 && {
                        // Shade kills from below: the crown's top lives on.
                        let low = 3.0 * (1.0 - up) * (1.0 - up);
                        losing.next_f64() < 1.0 - double::pow(1.0 - loss.dead, low)
                    };
                // The twigs of a dead bough go first.
                if bud.dead && bud.level + 1 == levels && losing.next_f64() < 0.6 {
                    continue;
                }
                let angle = if whorled {
                    // The higher the limb, the more it still reaches up: only
                    // the lower ones have come down to level.
                    let rising = (50.0 - 18.0 * old.rounding) * double::pow(up, 1.2);
                    (c.angle + 11.0 - 30.0 * at + vigour.range(-7.0, 7.0) - rising)
                        .clamp(0.0, 175.0)
                } else if p.growth == Growth::Rosette && bud.level == 0 {
                    // The youngest stands up at the tip, the oldest hangs.
                    let age = (1.0 - at) / (1.0 - c.start).max(1e-6);
                    (c.angle * (0.3 + 1.4 * age)).clamp(0.0, 175.0)
                } else if env.is_some() && p.growth == Growth::Deciduous {
                    // Older laterals spread out under load; recent ones
                    // still follow their leader. Keep a zero angle axial.
                    let age = (1.0 - at) / (1.0 - c.start).max(1e-6);
                    let spread = (age - 0.5) * l.taper * competition;
                    (c.angle + spread * c.angle.min(90.0)).clamp(0.0, 175.0)
                } else {
                    c.angle
                };
                let length = c.length.max(0.0)
                    * if p.growth == Growth::Evergreen {
                        if whorled {
                            // A dome, broader than the spire was at its foot.
                            let broad = 1.2 * (1.0 - 0.92 * (foot + 0.2 * (1.0 - foot)));
                            let off = (up - 0.35) / 0.75;
                            let dome = broad * (1.0 - off * off).max(0.0).sqrt();
                            let spire = if p.keeps_lead() {
                                double::pow(1.0 - double::pow(at, SPIRE), 1.0 / SPIRE)
                            } else {
                                1.0 - 0.97 * at
                            };
                            (spire + old.rounding * (dome - spire))
                                * vigour.range(0.78, 1.12)
                                * years[((i + 1) * tiers - 1) / grown]
                                * (1.0 + old.rounding * ageing.range(-0.5, 0.35))
                        } else if bud.level == 0 {
                            1.0 - 0.88 * at
                        } else {
                            (0.08 + 0.92 * parent_scale) * (1.0 - 0.8 * at)
                        }
                    } else {
                        1.0
                    };
                // Competing, the child leaves at the best of a few turns
                // round its parent: towards light and away from limbs
                // already there.
                let length = if bud.level == 0 && lean.crown > 0.0 {
                    length * sided(&lean, leaving(s.q, round, angle) * DVec3::Y)
                } else {
                    length
                };
                let (q, length) = match (env, &mut space) {
                    (Some(env), Some(space)) => {
                        // Centre the search on the seeded turn. Siblings share
                        // height as well as azimuth, except in a whorl where
                        // each must stay within ±0.2 of its slot.
                        let mut span = competition / f64::from(child_count).sqrt();
                        if whorled {
                            span = span.min(0.4 / per_whorl as f64);
                        } else if lateral {
                            span = span.min(0.25);
                        } else if c.rows > 0 {
                            // Its spray stays flat.
                            span = span.min(0.08);
                        }
                        let mut best = (f64::NEG_INFINITY, leaving(s.q, round, angle));
                        // Keep the seeded direction when scores tie.
                        for offset in [0.0, -0.25, 0.25, -0.5, 0.5] {
                            let r = round + double::TAU * offset * span;
                            let q = leaving(s.q, r, angle);
                            let to = s.origin + q * DVec3::Y * length;
                            let score = space.score(env, s.origin, to, competition);
                            if score > best.0 {
                                best = (score, q);
                            }
                        }
                        let to = s.origin + best.1 * DVec3::Y * length;
                        // Shaded shoots extend less. Vigour is shared down
                        // a bough rather than resampled for every twig.
                        let sky = space.sky(to);
                        let inherited = if p.growth == Growth::Deciduous {
                            parent_scale
                        } else {
                            // Conifer laterals already inherit their tier's length.
                            1.0
                        };
                        let scale = 1.0 - 0.5 * competition * (2.0 - sky - inherited);
                        let ahead = (s.origin, best.1 * DVec3::Y);
                        let by = stretch(p, env, ahead, length * scale, bud.level + 1);
                        let scale = scale * by;
                        space.add_segment(s.origin, s.origin.lerp(to, scale), 0.5);
                        (best.1, length * scale)
                    }
                    _ => (leaving(s.q, round, angle), length),
                };
                let radius = (c.radius * s.radius).max(1e-4);
                queue.push_back(Bud {
                    origin: s.origin,
                    q,
                    length,
                    radius,
                    level: bud.level + 1,
                    sections: c.sections.max(1),
                    segments: c.segments.max(3),
                    sway: child_sway(s.origin, radius),
                    authored: None,
                    parent: Some((me, s.radius)),
                    leads: false,
                    dead,
                });
            }
            // A snapped stem ends in a splinter.
            if whole < 1.0 {
                let ahead = end.1 * DVec3::new(0.35, 1.0, 0.2);
                limbs[me].sections.push(Section {
                    origin: end.0 + ahead * (2.5 * end.2),
                    q: end.1,
                    radius: 1e-4,
                });
            }
            // Nothing grows on from a rosette's stem: a bud closes it.
            if p.growth == Growth::Rosette && bud.level == 0 {
                limbs[me].sections.push(Section {
                    origin: end.0 + end.1 * DVec3::Y * end.2,
                    q: end.1,
                    radius: 1e-4,
                });
            }
        }
    }
    limbs.extend(stubs);
    if p.roots.count > 0 {
        limbs.extend(roots(p, &limbs[0], &mut rng.fork("plant roots")));
    }
    let (mut leaf_area, mut ground_area) = (0.0, 0.0);
    if let Some(lv) = &p.leaves {
        // How far a leaf reaches out from its twig.
        let reach = lv.size * double::sin_cos(lv.angle * double::PI / 180.0).0.max(0.5);
        let points: Vec<DVec3> = twigs
            .iter()
            .flat_map(|t| {
                let sections = &limbs[t.limb].sections;
                let length: f64 = (sections.windows(2))
                    .map(|w| w[0].origin.distance(w[1].origin))
                    .sum();
                let (start, end) = t.part(lv);
                let part = end - start;
                let steps = (2.0 * part * length / reach).ceil().clamp(1.0, 256.0) as u32;
                (0..=steps).map(move |k| {
                    let at = start + part * f64::from(k) / f64::from(steps);
                    along(sections, at).origin
                })
            })
            .collect();
        ground_area = ground(&points, reach);
        let unit = unit_leaf(p, lv);
        if let Some(index) = lv.area_index {
            let shade = Shade {
                env,
                space: space.as_ref(),
                shell,
                competition,
            };
            // Drawn from its own sequence once the wood is grown, so how
            // leafy a plant is asked to be reaches its limbs only as shade.
            let mut rng = rng.fork("plant leaves");
            let v = lv.size_variance;
            let mean = unit * lv.size * lv.size * (1.0 + v * v / 3.0);
            let counts = per_twig(
                lv,
                &twigs,
                &limbs,
                &shade,
                index * ground_area / mean,
                &mut rng,
            );
            let places: u64 = counts.iter().sum();
            if places > MAX_LEAVES {
                return Err(format!(
                    "plant leaves area index {index} takes {places} leaves (at most {MAX_LEAVES}): larger leaves, a lower index or a smaller crown"
                ));
            }
            for (twig, count) in twigs.iter().zip(counts) {
                let tip = twig.tip && count > 0;
                let count = count as u32 - u32::from(tip);
                let twig = Twig { tip, ..*twig };
                let draws = (&mut rng, &mut shading);
                leaf_out(lv, &twig, count, &limbs, &shade, draws, &mut leaves);
            }
        }
        leaf_area = unit * leaves.iter().fold(0.0, |a, l| a + l.size * l.size);
    }
    Ok(Skeleton {
        limbs,
        leaves,
        flowers,
        envelope: env.copied(),
        ground_area,
        leaf_area,
    })
}

/// How many leaves each of `twigs` sets out for `wanted` of them, counted
/// in leaves of the mean size, to be left once the shade has had its share:
/// the same number on each, to within one.
fn per_twig(
    lv: &Leaves,
    twigs: &[Twig],
    limbs: &[Limb],
    shade: &Shade,
    wanted: f64,
    rng: &mut Rng,
) -> Vec<u64> {
    // What a first leaf on every twig comes to, and each leaf after it.
    let (mut first, mut further) = (0.0, 0.0);
    for t in twigs {
        let sections = &limbs[t.limb].sections;
        let (start, end) = t.part(lv);
        let keep = |at: f64| shade.keep(shade.exposure(along(sections, at).origin));
        let kept = [0.125, 0.375, 0.625, 0.875]
            .map(|k| 0.25 * keep(start + (end - start) * k))
            .iter()
            .sum::<f64>()
            * t.scale
            * t.scale;
        first += if t.tip { keep(1.0) } else { kept };
        further += kept;
    }
    let each = if wanted <= first {
        wanted / first.max(1e-9)
    } else {
        1.0 + (wanted - first) / further.max(1e-9)
    };
    let offset = rng.next_f64();
    let upto = |i: usize| (i as f64 * each + offset).floor() as u64;
    (0..twigs.len()).map(|i| upto(i + 1) - upto(i)).collect()
}

/// Authored forks can lie anywhere along a tapered segment, not just at
/// a ring. Use the same linear radius as a procedural attachment.
fn attachment_radius(sections: &[Section], at: DVec3) -> f64 {
    sections
        .windows(2)
        .map(|pair| {
            let (a, b) = (&pair[0], &pair[1]);
            let d = b.origin - a.origin;
            let t = ((at - a.origin).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            let distance = (a.origin + t * d).distance_squared(at);
            (distance, a.radius + t * (b.radius - a.radius))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("validated parent has a segment")
        .1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::plant::{Branch, Kind, Veteran, skeleton};

    #[test]
    fn authored_joint_tracks_the_parent_taper_and_its_wind_pivot() {
        let (mut p, _) = Kind::Oak.plant();
        let fork = DVec3::Y;
        p.branches = vec![
            Branch {
                parent: -1,
                path: vec![DVec3::ZERO, 4.0 * DVec3::Y],
                radii: vec![0.4, 0.2],
                segments: 8,
            },
            Branch {
                parent: 0,
                path: vec![fork, fork + DVec3::X],
                radii: vec![0.1, 0.02],
                segments: 6,
            },
        ];
        let tree = grow(&p, &skeleton::check(&p).unwrap()).unwrap();
        assert_eq!(tree.limbs.len(), 2);
        let (parent, radius) = tree.limbs[1].parent.unwrap();
        assert_eq!(parent, 0);
        assert!((radius - 0.35).abs() < 1e-12);
        assert!(!tree.leaves.is_empty());
        assert!(tree.leaves.iter().all(|l| l.sway.pivot == fork));
    }

    /// Ways this could fail: the shade drops leaves the count did not allow
    /// for, the ground is the crown's box or hull and not its outline, the
    /// area is not what the mesh draws, or a leaf's size sways the index.
    #[test]
    fn an_area_index_is_met_by_the_leaves_the_mesh_draws() {
        let grown = |index: f64, size: f64, competition: f64, seed: u32| {
            let mut p = Plant {
                seed,
                ..Plant::default()
            };
            p.crown.competition = competition;
            let lv = p.leaves.as_mut().unwrap();
            (lv.area_index, lv.size) = (Some(index), size);
            crate::generators::plant::plant(&p, 1.0).unwrap()
        };
        for (index, size, competition, seed) in [
            (4.0, 0.1, 0.6, 1),
            (1.5, 0.1, 0.6, 2),
            (4.0, 0.2, 1.0, 3),
            (4.0, 0.1, 0.0, 4),
        ] {
            let tree = grown(index, size, competition, seed);
            let crown = tree.crown.unwrap();
            let met = crown.leaf_area / crown.ground_area;
            assert!((met / index - 1.0).abs() < 0.05, "{met} for {index}");
            // What the mesh draws is what its texture leaves of it.
            let (mesh, atlas) = (&tree.full.leaves, tree.atlas.as_ref().unwrap());
            let side = crate::generators::plant::ATLAS_TEXELS as usize;
            // How much of a triangle with these corners it leaves, at the
            // middles of 48 x 48 equal parts; only a few differ.
            let held = |uv: [glam::Vec2; 3]| {
                const N: u32 = 48;
                let within = (0..N)
                    .flat_map(|i| (0..N).map(move |j| (i, j)))
                    .filter(|&(i, j)| {
                        let (a, b) = (i as f32 + 1.0 / 3.0, j as f32 + 1.0 / 3.0);
                        let (a, b) = (a / N as f32, b / N as f32);
                        let (a, b) = if i + j < N {
                            (a, b)
                        } else {
                            (1.0 - a, 1.0 - b)
                        };
                        let p = (uv[0] + (uv[1] - uv[0]) * a + (uv[2] - uv[0]) * b) * side as f32;
                        atlas[4 * (p.y as usize * side + p.x as usize) + 3] >= 128
                    })
                    .count();
                within as f64 / f64::from(N * N)
            };
            let mut seen = std::collections::BTreeMap::new();
            let drawn: f64 = (mesh.indices.as_chunks::<3>().0.iter())
                .map(|t| {
                    let at = t.map(|i| glam::Vec3::from(mesh.positions[i as usize]));
                    let uv = t.map(|i| glam::Vec2::from(mesh.uvs[i as usize]));
                    let key = uv.map(|p| p.to_array().map(f32::to_bits));
                    let held = *seen.entry(key).or_insert_with(|| held(uv));
                    f64::from(0.5 * (at[1] - at[0]).cross(at[2] - at[0]).length()) * held
                })
                .sum();
            assert!(
                (drawn / crown.leaf_area - 1.0).abs() < 0.03,
                "{drawn} {}",
                crown.leaf_area
            );
        }
        let mut p = Plant::default();
        p.leaves.as_mut().unwrap().area_index = Some(20.0);
        p.leaves.as_mut().unwrap().size = 0.01;
        assert!(grow(&p, &skeleton::check(&p).unwrap()).is_err());
    }

    /// Two arms at right angles: their outline is an L, its hull a third
    /// more; a ring of points closes round its middle.
    #[test]
    fn a_crowns_ground_is_its_outline() {
        let arm = |d: DVec3| (0..=100).map(move |k| d * (0.1 * f64::from(k)));
        let ell: Vec<DVec3> = arm(DVec3::X).chain(arm(DVec3::Z)).collect();
        let area = ground(&ell, 0.5);
        assert!((area - 20.0).abs() < 1.0, "{area}");
        let ring: Vec<DVec3> = (0..200)
            .map(|k| turn(DVec3::Y, f64::from(k) * double::TAU / 200.0) * (5.0 * DVec3::X))
            .collect();
        let area = ground(&ring, 0.5);
        assert!(
            (area / (double::PI * 5.5 * 5.5) - 1.0).abs() < 0.03,
            "{area}"
        );
    }

    /// Ways this could fail: a stand's shade changes a lone tree, takes the
    /// wrong end of the stem, or leaves the same crown at any distance.
    #[test]
    fn a_closer_stand_clears_more_of_the_stem() {
        let foot = |kind: Kind, stand: f64| {
            let mut p = kind.plant().0;
            p.stand = stand;
            let tree = grow(&p, &skeleton::check(&p).unwrap()).unwrap();
            let limbs = tree.limbs.iter().filter(|l| l.level == 1);
            let at: Vec<f64> = limbs.map(|l| l.sections[0].origin.y).collect();
            let (low, high) =
                (at.iter()).fold((f64::MAX, 0.0f64), |(a, b), &y| (a.min(y), b.max(y)));
            (low / p.level[0].length, high / p.level[0].length)
        };
        let [alone, open, close] = [0.0, 6.0, 3.0].map(|m| foot(Kind::Pine, m));
        assert!(alone.0 < 0.2, "{alone:?}");
        assert!((0.27..0.4).contains(&open.0), "{open:?}");
        assert!((0.52..0.66).contains(&close.0), "{close:?}");
        assert!(close.1 > 0.9, "{close:?}");
    }

    /// Ways this could fail: the crown thins evenly instead of opening round
    /// its stem, its top keeps the spire, the stubs bear leaves or lower the
    /// crown's foot, or numbers that change nothing are taken quietly.
    #[test]
    fn an_old_pine_opens_rounds_off_and_keeps_its_stubs() {
        let grown = |opening: f64, rounding: f64, snags: f64, seed: u32| {
            let mut p = Kind::Pine.plant().0;
            (p.seed, p.stand) = (seed, 4.0);
            p.veteran = Veteran {
                opening,
                rounding,
                snags,
                ..p.veteran
            };
            grow(&p, &skeleton::check(&p).unwrap()).unwrap()
        };
        let boughs = |s: &Skeleton| s.limbs.iter().filter(|l| l.level == 1 && !l.dead).count();
        // How far out its innermost lateral leaves a bough, a share of it.
        let inner = |s: &Skeleton| {
            let length = |l: &Limb| l.sections[0].origin.distance(l.sections[4].origin) * 1.5;
            (s.limbs.iter().filter(|l| l.level == 2))
                .map(|l| {
                    let bough = &s.limbs[l.parent.unwrap().0];
                    let out = l.sections[0].origin.distance(bough.sections[0].origin);
                    out / length(bough)
                })
                .fold(1.0, f64::min)
        };
        // The longest bough in the crown's top quarter against its longest.
        let top = |s: &Skeleton| {
            let [lo, hi] = s.envelope.unwrap().bounds();
            let longest = |from: f64| {
                (s.limbs.iter())
                    .filter(|l| l.level == 1 && !l.dead && l.sections[0].origin.y >= from)
                    .map(|l| {
                        l.sections[0]
                            .origin
                            .distance(l.sections.last().unwrap().origin)
                    })
                    .fold(0.0, f64::max)
            };
            longest(lo.y + 0.75 * (hi.y - lo.y)) / longest(lo.y)
        };
        let (mut spire, mut dome) = (0.0, 0.0);
        for seed in 1..=6 {
            let young = grown(0.0, 0.0, 0.0, seed);
            let open = grown(0.8, 0.0, 0.0, seed);
            assert!(boughs(&open) * 2 < boughs(&young) + 8, "{}", boughs(&open));
            assert!(
                inner(&young) < 0.2 && inner(&open) > 0.35,
                "{}",
                inner(&open)
            );
            (spire, dome) = (spire + top(&young), dome + top(&grown(0.0, 1.0, 0.0, seed)));
            let stubby = grown(0.8, 0.0, 1.0, seed);
            let stubs = || stubby.limbs.iter().enumerate().filter(|(_, l)| l.dead);
            assert!(stubs().count() > 20);
            assert!(stubby.leaves.iter().all(|l| !stubby.limbs[l.limb].dead));
            let foot = |s: &Skeleton| s.envelope.unwrap().bounds();
            assert_eq!(foot(&stubby), foot(&open));
            assert!(stubs().any(|(_, l)| l.sections[0].origin.y < foot(&open)[0].y - 1.0));
        }
        assert!(dome > 1.3 * spire, "{dome} {spire}");

        let refused = |change: fn(&mut Plant)| {
            let mut p = Kind::Pine.plant().0;
            change(&mut p);
            p.check().is_err()
        };
        assert!(refused(|p| p.veteran.snags = 0.5));
        assert!(!refused(|p| (p.veteran.snags, p.stand) = (0.5, 4.0)));
        assert!(refused(
            |p| (p.veteran.rounding, p.growth) = (0.5, Growth::Deciduous)
        ));
        assert!(refused(
            |p| (p.veteran.opening, p.growth) = (0.5, Growth::Rosette)
        ));
    }

    /// Ways this could fail: the crown leans away from its bearing or turns
    /// with the seed, the foot leans and never rights, the lost limbs still
    /// bear leaves, or what a snapped stem keeps is shorter-limbed than it was.
    #[test]
    fn a_tree_leans_to_its_side_and_loses_limbs_and_its_top() {
        let tree = |kind: Kind, change: &dyn Fn(&mut Plant)| {
            let mut p = kind.plant().0;
            // An old top is crooked of itself.
            p.veteran.rounding = 0.0;
            change(&mut p);
            p.check().unwrap();
            grow(&p, &skeleton::check(&p).unwrap()).unwrap()
        };
        for kind in [Kind::Pine, Kind::Oak] {
            for bearing in [0.0, 2.0] {
                let ahead = super::bearing(bearing);
                // How far its leaves' middle lies that way, in crown radii.
                let off = |s: &Skeleton| {
                    let [lo, hi] = s.envelope.unwrap().bounds();
                    let mean: DVec3 =
                        s.leaves.iter().map(|l| l.origin).sum::<DVec3>() / s.leaves.len() as f64;
                    mean.dot(ahead) / (0.5 * (hi.x - lo.x))
                };
                // Of one tree chance may move it as far: the mean of some.
                let leant: f64 = (1..=6)
                    .map(|seed| {
                        let even = tree(kind, &|p| p.seed = seed);
                        let leaning = tree(kind, &|p| {
                            p.seed = seed;
                            (p.lean.crown, p.lean.bearing) = (0.8, bearing);
                        });
                        off(&leaning) - off(&even)
                    })
                    .sum();
                assert!(leant / 6.0 > 0.03, "{kind:?} {bearing}: {}", leant / 6.0);
                let swept = tree(kind, &|p| (p.lean.sweep, p.lean.bearing) = (0.4, bearing));
                let stem = &swept.limbs[0].sections;
                let up = |s: &Section| (s.q * DVec3::Y).y;
                assert!((stem[0].q * DVec3::Y).dot(ahead) > 0.35);
                assert!(
                    up(stem.last().unwrap()) > 0.97,
                    "{}",
                    up(stem.last().unwrap())
                );
            }
            let whole = tree(kind, &|_| ());
            let hurt = tree(kind, &|p| {
                (p.loss.broken, p.loss.dead, p.loss.top) = (0.2, 0.3, 0.3);
            });
            assert!(hurt.leaves.iter().all(|l| !hurt.limbs[l.limb].dead));
            assert!(hurt.limbs.iter().any(|l| l.dead && l.level == 1));
            let height = |s: &Skeleton| s.limbs[0].sections.last().unwrap().origin.y;
            let kept = height(&hurt) / height(&whole);
            assert!((0.6..0.85).contains(&kept), "{kept}");
            let bare = tree(kind, &|p| p.loss.dead = 1.0);
            assert!(bare.leaves.is_empty() && bare.limbs.len() > 20);
        }
    }

    /// Ways this could fail: a frond grows on from the stem's end, or the
    /// fronds all lean alike.
    #[test]
    fn a_palms_fronds_go_from_upright_to_hanging() {
        let p = Kind::Palm.plant().0;
        let tree = grow(&p, &skeleton::check(&p).unwrap()).unwrap();
        let fronds: Vec<&Limb> = tree.limbs.iter().filter(|l| l.level == 1).collect();
        assert_eq!(fronds.len(), p.level[0].children as usize);
        let up: Vec<f64> = (fronds.iter())
            .map(|l| (l.sections[0].q * DVec3::Y).y)
            .collect();
        assert!(
            up.iter().any(|&y| y > 0.8) && up.iter().any(|&y| y < 0.0),
            "{up:?}"
        );
        assert!(tree.limbs[0].sections.last().unwrap().radius < 1e-3);
    }

    /// Ways this could fail: limbs short of the crown's surface stay short,
    /// one grown longer changes its thickness, or a crown nothing can fill
    /// takes the number quietly.
    #[test]
    fn a_filled_crowns_limbs_reach_its_surface() {
        // How far the outermost leaves in 48 directions stand from the
        // surface, a share of the crown's radius.
        let uneven = |fill: f64| {
            let mut off = Vec::new();
            for seed in 1..=8 {
                let mut p = Kind::Oak.plant().0;
                (p.seed, p.crown.fill) = (seed, fill);
                let tree = grow(&p, &skeleton::check(&p).unwrap()).unwrap();
                let env = tree.envelope.unwrap();
                let mut ends = vec![0.0f64; 48];
                for leaf in &tree.leaves {
                    let out = leaf.origin - env.heart();
                    let round = double::atan2(out.z, out.x) / double::TAU + 0.5;
                    let up = usize::from(out.y > 0.0);
                    let at = up * 24 + ((round * 24.0) as usize).min(23);
                    ends[at] = ends[at].max(env.depth(leaf.origin));
                }
                off.extend(ends.into_iter().map(|d| (d - 1.0).abs()));
            }
            off.iter().sum::<f64>() / off.len() as f64
        };
        let (free, filled) = (uneven(0.0), uneven(1.0));
        assert!(filled < 0.8 * free, "{filled} against {free}");

        let radii = |fill: f64| -> Vec<f64> {
            let mut p = Kind::Oak.plant().0;
            p.crown.fill = fill;
            let tree = grow(&p, &skeleton::check(&p).unwrap()).unwrap();
            tree.limbs.iter().map(|l| l.base_radius).collect()
        };
        assert_eq!(radii(0.0), radii(1.0));

        let refused = |change: fn(&mut Plant)| {
            let mut p = Plant::default();
            p.crown.fill = 0.5;
            change(&mut p);
            p.check().is_err()
        };
        assert!(!refused(|_| ()));
        assert!(refused(|p| p.crown.competition = 0.0));
        assert!(refused(|p| p.growth = Growth::Evergreen));
        assert!(refused(|p| p.branches = vec![Branch {
            parent: -1,
            path: vec![DVec3::ZERO, DVec3::Y],
            radii: vec![0.1, 0.1],
            segments: 6,
        }]));
    }

    #[test]
    fn a_limb_grows_to_the_surface_within_limits_and_a_curtain_keeps_its_length() {
        let mut p = Plant::default();
        p.crown.fill = 1.0;
        let around: Vec<DVec3> = (0..64)
            .map(|k| {
                turn(DVec3::Y, f64::from(k)) * DVec3::new(5.0, f64::from(k) * 10.0 / 63.0, 0.0)
            })
            .collect();
        let env = Envelope::fit(CrownShape::Ellipsoid, &around, [0.0; 2], 0.0).unwrap();
        let heart = env.heart();
        // The last level, with nothing after it, from the heart outwards.
        let grown =
            |p: &Plant, length: f64| length * stretch(p, &env, (heart, DVec3::X), length, 3);
        assert!((grown(&p, 4.5) - 5.0).abs() < 1e-3);
        assert_eq!(grown(&p, 6.0), 6.0);
        assert!((grown(&p, 1.0) - 1.5).abs() < 1e-9);
        p.crown.shape = Some(CrownShape::Weeping);
        assert_eq!(grown(&p, 4.5), 4.5);
        p.crown.shape = None;
        p.crown.fill = 0.0;
        assert_eq!(grown(&p, 4.5), 4.5);
    }
}
