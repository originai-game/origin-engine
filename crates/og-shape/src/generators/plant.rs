//! A plant grown from numbers: a trunk, up to three levels of branches,
//! leaves and flowers, so a tree, a shrub or a flower is a handful of
//! parameters and a seed instead of an authored mesh. The parameter model
//! and the growth rules are ez-tree's (MIT, Daniel Greenheck 2024;
//! third_party/vegetation/ez-tree.LICENSE): each branch is a run of
//! sections that wander (`gnarliness`), turn (`twist`) and bend towards a
//! direction (`force`), and grows children at stratified places and turns
//! round it; a deciduous branch also continues from its own end, an
//! evergreen's children shorten towards its top. Rewritten here in
//! metres (ez-tree's presets are in units of about [`UNIT`] m), on
//! quaternions, with the engine's seeded [`Rng`] and [`trig`], so a seed
//! grows the same plant on every host; flowers, leaf colours and the wind
//! attributes are this file's.
//!
//! Besides the two meshes it returns what og-render's foliage wind reads
//! of each vertex (`foliage.rs` `FoliageVertex`): the pivot its limb sways
//! about (where the limb leaves the trunk) with the limb's stiffness, and
//! for a leaf or a petal the point it is attached at and how much it
//! flutters. A limb and everything growing from it share one pivot and
//! one stiffness, so they bend as one piece and stay joined.

use crate::generators::Mesh;

use glam::{DQuat, DVec3};
use og_core::math::double;
use og_core::rng::Rng;

/// The trunk and three levels of branches.
pub const LEVELS: usize = 4;

/// What one ez-tree unit is in metres: its presets (a trunk 37 long and
/// 1.4 thick for a medium oak) are about this scale, and the two rules
/// that read a radius (`gnarliness` and `force`) read it in these units.
pub const UNIT: f64 = 0.2;

/// The most branches and leaves a plant grows.
pub const MAX_BRANCHES: u64 = 20_000;
pub const MAX_LEAVES: u64 = 120_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    /// Every branch continues from its own end, a level deeper.
    Deciduous,
    /// Branches end in a point and are shorter the higher they leave
    /// their parent: a conifer's cone.
    Evergreen,
}

/// One level of branches: 0 the trunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// Its length (m).
    pub length: f64,
    /// The trunk's radius at its foot (m); a branch's as a share of its
    /// parent's radius where it leaves it.
    pub radius: f64,
    /// Sections along it and sides round it.
    pub sections: u32,
    pub segments: u32,
    /// How much of its radius is gone by its end (0..1).
    pub taper: f64,
    /// How far each section wanders from the last (radians, more on thin
    /// branches).
    pub gnarliness: f64,
    /// The turn round its own axis each section (radians).
    pub twist: f64,
    /// The branches a branch of this level grows (unused at the last level).
    pub children: u32,
    /// Its angle from its parent (degrees; unused for the trunk).
    pub angle: f64,
    /// Where along its parent the first of them may grow (0..1; unused
    /// for the trunk).
    pub start: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeafShape {
    /// A pointed leaf cupped along its midrib: six vertices, no texture.
    Blade,
    /// A quad for a leaf texture (uv 0..1, the stem at the bottom).
    Card,
    /// Two crossed quads.
    Cross,
    /// A conifer's tuft: four thin needles fanned in a cone round the
    /// leaf's stem (the cone's half-width a share of their length,
    /// `width`), sharing one root vertex: five triangles, no texture.
    Needles,
    /// A conifer's needle cluster as two crossed cards, the first facing
    /// as the leaf faces, for an alpha texture of a branchlet's needles
    /// ([`tuft_texture`]; uv 0..1, the twig's foot at the bottom). A far
    /// level draws one card.
    Tuft,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaves {
    pub shape: LeafShape,
    /// Leaves along each last-level branch (a deciduous one adds one at
    /// its end, where they grow that far).
    pub count: u32,
    /// The part of the branch they grow along (0..1 each): 0 to 0.2 is a
    /// rosette at a stem's foot, 0.5 to 1 leaves a bough's inner half bare.
    pub start: f64,
    pub end: f64,
    /// Their angle from the branch (degrees).
    pub angle: f64,
    /// How far a leaf's face turns from the branch's side towards the
    /// sky (0..1): 0 as it grows, 1 flat to the light, as most broadleaves
    /// hold theirs.
    pub facing: f64,
    /// The rows the leaves stand in round the branch: 0 anywhere round
    /// it; 2 in two rows, one to each side of it and level with the
    /// ground (a palm's or a fern's frond, a conifer's flat spray); more
    /// are spaced evenly round it from there.
    pub rows: u32,
    /// A leaf's length (m) and its width as a share of it.
    pub size: f64,
    pub width: f64,
    /// Each leaf's size varies by this share either way (0..1).
    pub size_variance: f64,
    /// Linear colours: each leaf takes one between the two, lighter or
    /// darker by `color_variation` (0..1).
    pub color: [f32; 3],
    pub color2: [f32; 3],
    pub color_variation: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flowers {
    /// The share of last-level branch ends that flower (0..1).
    pub share: f64,
    /// More flowers along each last-level branch.
    pub count: u32,
    pub petals: u32,
    /// A petal's length (m) and its width as a share of it.
    pub size: f64,
    pub width: f64,
    /// How far the petals lift from flat (degrees: 0 a daisy, 60 a tulip).
    pub cup: f64,
    /// Linear colours: each flower takes one between the two.
    pub color: [f32; 3],
    pub color2: [f32; 3],
    pub center_color: [f32; 3],
}

/// An authored limb, parent before child. Radii and centres share ring indices.
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pub parent: i32,
    pub path: Vec<DVec3>,
    pub radii: Vec<f64>,
    pub segments: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plant {
    pub seed: u32,
    pub growth: Growth,
    /// Levels of branches past the trunk, 0 to 3.
    pub levels: u32,
    pub level: [Level; LEVELS],
    /// The direction branches bend towards (away, with a negative
    /// strength: a conifer's drooping boughs) and how fast.
    pub force_direction: DVec3,
    pub force_strength: f64,
    pub leaves: Option<Leaves>,
    pub flowers: Option<Flowers>,
    /// Authored trunk ring centres in metres; children grow from this
    /// curve instead of a wandering trunk. Empty uses procedural growth.
    pub path: Vec<DVec3>,
    /// Complete authored skeleton, exclusive with `path` and procedural growth.
    pub branches: Vec<Branch>,
    /// Optional box that keeps centreline rings; foliage can extend beyond it.
    pub bounds: Option<[DVec3; 2]>,
    /// Unit foliage pieces: x across, y along, z facing; transformed by
    /// each leaf/flower's declared length and width. Wind stays generated.
    pub leaf_mesh: Option<Mesh>,
    pub flower_mesh: Option<Mesh>,
}

impl Default for Level {
    fn default() -> Self {
        Level {
            length: 1.0,
            radius: 0.6,
            sections: 4,
            segments: 4,
            taper: 0.6,
            gnarliness: 0.1,
            twist: 0.0,
            children: 3,
            angle: 50.0,
            start: 0.3,
        }
    }
}

impl Default for Leaves {
    fn default() -> Self {
        Leaves {
            shape: LeafShape::Blade,
            count: 10,
            start: 0.1,
            end: 1.0,
            angle: 45.0,
            facing: 0.8,
            rows: 0,
            size: 0.4,
            width: 0.5,
            size_variance: 0.4,
            color: [0.09, 0.24, 0.04],
            color2: [0.17, 0.33, 0.06],
            color_variation: 0.3,
        }
    }
}

impl Default for Flowers {
    fn default() -> Self {
        Flowers {
            share: 1.0,
            count: 0,
            petals: 5,
            size: 0.04,
            width: 0.6,
            cup: 20.0,
            color: [1.0, 1.0, 1.0],
            color2: [1.0, 1.0, 1.0],
            center_color: [1.0, 0.7, 0.05],
        }
    }
}

impl Default for Plant {
    /// A small broadleaf tree, about 6 m.
    fn default() -> Self {
        let level =
            |length, radius, sections, segments, gnarliness, children, angle, start| Level {
                length,
                radius,
                sections,
                segments,
                gnarliness,
                children,
                angle,
                start,
                ..Level::default()
            };
        Plant {
            seed: 1,
            growth: Growth::Deciduous,
            levels: 2,
            level: [
                level(3.2, 0.16, 6, 6, 0.04, 5, 0.0, 0.0),
                level(2.0, 0.6, 5, 4, 0.1, 3, 55.0, 0.45),
                level(1.2, 0.6, 3, 3, 0.12, 2, 50.0, 0.3),
                level(0.6, 0.6, 2, 3, 0.1, 0, 45.0, 0.2),
            ],
            force_direction: DVec3::Y,
            force_strength: 0.01,
            leaves: Some(Leaves::default()),
            flowers: None,
            path: Vec::new(),
            branches: Vec::new(),
            bounds: None,
            leaf_mesh: None,
            flower_mesh: None,
        }
    }
}

/// A grown plant: its wood and what grows on it (leaves and flowers, in
/// vertex colours), each with a vertex's wind attributes beside it
/// (`[pivot x y z, stiffness, anchor x y z, flutter]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlantMesh {
    pub wood: Mesh,
    pub wood_wind: Vec<[f32; 8]>,
    pub leaves: Mesh,
    pub leaf_wind: Vec<[f32; 8]>,
    pub branches: usize,
    pub leaf_count: usize,
    pub flower_count: usize,
}

struct Section {
    origin: DVec3,
    q: DQuat,
    radius: f64,
}

/// What a limb and everything on it sways about.
#[derive(Clone, Copy)]
struct Sway {
    pivot: DVec3,
    stiffness: f64,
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
}

struct Limb {
    sections: Vec<Section>,
    segments: u32,
    base_radius: f64,
    sway: Sway,
}

struct Leaf {
    origin: DVec3,
    q: DQuat,
    size: f64,
    sway: Sway,
}

/// A turn of `angle` round the unit `axis`.
fn turn(axis: DVec3, angle: f64) -> DQuat {
    let (s, c) = double::sin_cos(0.5 * angle);
    DQuat::from_xyzw(axis.x * s, axis.y * s, axis.z * s, c)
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

/// `count` places along a branch from `start` to `end` and turns round it, both
/// stratified (a slot each, jittered) and paired at random, so they are
/// spread without a spiral: each as (where along, the orientation of
/// something leaving the branch there at `angle` degrees).
fn spread(
    sections: &[Section],
    count: u32,
    (start, end): (f64, f64),
    angle: f64,
    rows: u32,
    rng: &mut Rng,
) -> Vec<(f64, Section)> {
    let count = count as usize;
    let offset = rng.next_f64();
    let start = start.clamp(0.0, 1.0);
    let step = (end.clamp(start, 1.0) - start) / count.max(1) as f64;
    let slots = shuffled(count, rng);
    (0..count)
        .map(|i| {
            let at = start + (i as f64 + rng.next_f64()) * step;
            let mut s = along(sections, at);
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
            s.q = (s.q * turn(DVec3::Y, round) * turn(DVec3::X, angle * double::PI / 180.0))
                .normalize();
            (at, s)
        })
        .collect()
}

/// How many branches and leaves `p` grows.
fn counts(p: &Plant) -> (u64, u64) {
    let levels = (p.levels as usize).min(LEVELS - 1);
    let own = u64::from(p.growth == Growth::Deciduous);
    let (mut at, mut branches) = (1u64, 1u64);
    for level in p.level.iter().take(levels) {
        at = at.saturating_mul(u64::from(level.children) + own);
        branches = branches.saturating_add(at);
    }
    let per = p.leaves.map_or(0, |l| u64::from(l.count) + own)
        + p.flowers
            .map_or(0, |f| (u64::from(f.count) + 1) * (u64::from(f.petals) + 1));
    if !p.branches.is_empty() {
        let mut terminal = vec![true; p.branches.len()];
        for b in &p.branches {
            if let Some(parent) = usize::try_from(b.parent)
                .ok()
                .and_then(|i| terminal.get_mut(i))
            {
                *parent = false;
            }
        }
        return (
            p.branches.len() as u64,
            terminal.iter().filter(|b| **b).count() as u64 * per,
        );
    }
    (branches, at.saturating_mul(per))
}

/// Grows `p`. `detail` (0..1, 1 as written) draws the same plant with
/// fewer sections, sides and leaves (each leaf larger, to cover as much).
pub fn plant(p: &Plant, detail: f64) -> Result<PlantMesh, String> {
    grow(p, detail, Leafing::Thinned)
}

/// The same plant as a coarser level of detail, each blade as its kite,
/// two triangles through its base, its widest row and its tip (the full
/// blade's own corners). At a `detail` of 1 it keeps every limb and every
/// leaf and petal where it grows: a level that drops leaves cannot stand
/// in for few long blades (a reed's, a grass's) up close, as the ones it
/// keeps must grow longer to cover as much, while a kite moves none of
/// its outline's ends. Below 1 (down to 1/64) it is a far level: its wood
/// at `detail` (as [`plant`]'s) and only the thickest `detail` of its
/// limbs (the trunk always; the leaves of the others stay), and every
/// `1 / detail`th leaf as a kite, as much larger in area.
pub fn plant_level(p: &Plant, detail: f64) -> Result<PlantMesh, String> {
    grow(p, detail, Leafing::Kites)
}

/// A plant's coarser levels, by the share of its detail each is grown at
/// ([`plant_level`]): every leaf as a kite, then a thirty-second and a
/// sixty-fourth of its limbs and leaves; a pine of 48k triangles draws
/// 31k, 654 and 330. Thinner far levels keep a plant in a model's vertex
/// budget (1/8 put a default pine past 65,536).
pub const PLANT_LEVELS: [f64; 3] = [1.0, 1.0 / 32.0, 1.0 / 64.0];

/// The coarser levels of `full` (grown from `p` at `detail`), finest
/// first: each of [`PLANT_LEVELS`] kept only when it draws fewer triangles
/// than the one before and keeps leaves where `full` has them. The cook's
/// `file.model` chain and og.procgen.plant's `levels` are this list.
pub fn plant_chain(p: &Plant, detail: f64, full: &PlantMesh) -> Result<Vec<PlantMesh>, String> {
    let tris = |m: &PlantMesh| m.wood.triangle_count() + m.leaves.triangle_count();
    let leafy = !full.leaves.indices.is_empty();
    let mut drawn = tris(full);
    let mut out = Vec::new();
    for share in PLANT_LEVELS {
        let level = plant_level(p, detail * share)?;
        if tris(&level) >= drawn || (leafy && level.leaves.indices.is_empty()) {
            continue;
        }
        drawn = tris(&level);
        out.push(level);
    }
    Ok(out)
}

/// How a level draws the leaves and petals.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leafing {
    /// Every `1 / detail`th leaf, each larger, each blade whole.
    Thinned,
    /// Each blade a kite: every leaf at a detail of 1, else as
    /// `Thinned`, and only the thickest limbs.
    Kites,
}

fn grow(p: &Plant, detail: f64, leafing: Leafing) -> Result<PlantMesh, String> {
    if !p.path.is_empty()
        && (p.path.len() < 2
            || p.path.len() > 1025
            || p.path.iter().any(|p| !p.is_finite())
            || p.path
                .windows(2)
                .any(|p| p[0].distance_squared(p[1]) <= 1e-16))
    {
        return Err("plant path needs 2..1025 finite, distinct consecutive ring centres".into());
    }
    if let Some([min, max]) = p.bounds
        && (!min.is_finite() || !max.is_finite() || min.cmpge(max).any())
    {
        return Err("plant bounds need finite min < max on every axis".into());
    }
    if !p.branches.is_empty() && !p.path.is_empty() {
        return Err("plant branches and trunk path are exclusive".into());
    }
    if p.branches.len() > MAX_BRANCHES as usize {
        return Err(format!(
            "plant accepts at most {MAX_BRANCHES} authored branches"
        ));
    }
    let inside = |v: DVec3| {
        p.bounds
            .is_none_or(|[lo, hi]| v.cmpge(lo).all() && v.cmple(hi).all())
    };
    let mut depths = Vec::new();
    let mut children = vec![Vec::new(); p.branches.len()];
    for (i, b) in p.branches.iter().enumerate() {
        if b.path.len() < 2
            || b.path.len() > 1025
            || b.path.len() != b.radii.len()
            || b.path.iter().any(|p| !p.is_finite() || !inside(*p))
            || b.path
                .windows(2)
                .any(|p| p[0].distance_squared(p[1]) <= 1e-16)
            || b.radii.iter().any(|r| !r.is_finite() || *r < 1e-4)
            || !(3..=32).contains(&b.segments)
        {
            return Err(format!(
                "plant branch {i}: needs 2..1025 finite distinct centres inside bounds, a radius >= 0.0001 m per ring, and 3..32 sides"
            ));
        }
        if i == 0 {
            if b.parent != -1 {
                return Err("plant first branch is its sole root (parent -1)".into());
            }
            depths.push(0usize);
        } else {
            let parent = usize::try_from(b.parent)
                .ok()
                .filter(|n| *n < i)
                .ok_or_else(|| format!("plant branch {i}: parent must precede child"))?;
            let attached = p.branches[parent].path.windows(2).any(|p| {
                let d = p[1] - p[0];
                let t = ((b.path[0] - p[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                b.path[0].distance_squared(p[0] + d * t) <= 1e-12
            });
            if !attached {
                return Err(format!(
                    "plant branch {i}: first centre must lie on its parent centreline"
                ));
            }
            children[parent].push(i);
            depths.push(depths[parent] + 1);
        }
    }
    let levels = (p.levels as usize).min(LEVELS - 1);
    let (branches, leaves) = counts(p);
    if branches > MAX_BRANCHES || leaves > MAX_LEAVES {
        return Err(format!(
            "grows {branches} branches and {leaves} leaves and petals (at most {MAX_BRANCHES} and {MAX_LEAVES}): fewer children, levels or leaves"
        ));
    }
    let mut rng = Rng::new(p.seed);
    // Colours and flowers draw from their own sequences, so changing one
    // leaves the plant's shape alone.
    let mut colour = rng.fork("plant colour");
    let mut flowering = rng.fork("plant flowers");
    let mut rolling = rng.fork("plant leaf roll");
    let target = p.force_direction.normalize_or(DVec3::Y);
    let trunk = p.level[0];
    let authored = p.branches.first();
    let root = authored.map_or_else(
        || p.path.first().copied().unwrap_or(DVec3::ZERO),
        |b| b.path[0],
    );
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(Bud {
        origin: root,
        q: DQuat::IDENTITY,
        length: trunk.length.max(0.0),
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
    });
    let mut limbs: Vec<Limb> = Vec::new();
    let mut leaf_list: Vec<Leaf> = Vec::new();
    // Flowers: where, and whether along the branch (smaller) or at its end.
    let mut flower_list: Vec<Leaf> = Vec::new();
    while let Some(bud) = queue.pop_front() {
        let l = p.level[bud.level.min(LEVELS - 1)];
        let authored = bud.authored.map(|i| &p.branches[i]);
        let path = authored.map_or(
            {
                if bud.level == 0 {
                    p.path.as_slice()
                } else {
                    &[]
                }
            },
            |b| b.path.as_slice(),
        );
        let last_level = bud
            .authored
            .map_or(bud.level == levels, |i| children[i].is_empty());
        let step = bud.length / bud.sections as f64;
        let mut sections = Vec::with_capacity(bud.sections as usize + 1);
        let (mut origin, mut q) = (bud.origin, bud.q);
        for i in 0..=bud.sections {
            let t = i as f64 / bud.sections as f64;
            let guided = !path.is_empty();
            if guided {
                origin = path[i as usize];
                let k = (i as usize).min(path.len() - 2);
                let direction = (path[k + 1] - path[k]).normalize();
                let axis = DVec3::Y.cross(direction);
                q = if axis.length_squared() > 1e-16 {
                    turn(axis.normalize(), double::atan2(axis.length(), direction.y))
                } else if direction.y < 0.0 {
                    turn(DVec3::X, double::PI)
                } else {
                    DQuat::IDENTITY
                };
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
            origin += q * DVec3::Y * step;
            // Thin branches wander more (at most four times as much).
            let units = radius / UNIT;
            let g = (1.0 / units.sqrt()).clamp(1.0, 4.0) * l.gnarliness;
            let (gx, gz) = (rng.range(-g, g), rng.range(-g, g));
            q = q * turn(DVec3::X, gx) * turn(DVec3::Z, gz) * turn(DVec3::Y, l.twist);
            // Towards the force's direction (up to `full`), or away from it
            // when negative (up to `PI - full` toward `-target`), never past.
            let up = q * DVec3::Y;
            let axis = up.cross(target);
            let sin_full = axis.length();
            if sin_full > 1e-6 && p.force_strength != 0.0 {
                let full = double::atan2(sin_full, up.dot(target));
                let by = (p.force_strength / units).clamp(-(std::f64::consts::PI - full), full);
                q = turn(axis / sin_full, by) * q;
            }
            q = q.normalize();
        }
        let kept = sections
            .iter()
            .position(|s| !inside(s.origin))
            .unwrap_or(sections.len());
        let clipped = kept != sections.len();
        sections.truncate(kept);
        if sections.len() < 2 {
            continue;
        }
        let last_level = last_level || clipped;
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
        if p.growth == Growth::Deciduous {
            if !last_level && authored.is_none() {
                queue.push_back(Bud {
                    origin: end.0,
                    q: end.1,
                    length: p.level[bud.level + 1].length.max(0.0),
                    radius: end.2,
                    level: bud.level + 1,
                    // Its parent's counts: it grows from its end ring.
                    sections: bud.sections,
                    segments: bud.segments,
                    sway: child_sway(end.0, end.2),
                    authored: None,
                });
            } else if last_level && let Some(lv) = p.leaves.as_ref().filter(|lv| lv.end >= 1.0) {
                let v = lv.size_variance.clamp(0.0, 1.0);
                leaf_list.push(Leaf {
                    origin: end.0,
                    q: end.1,
                    size: lv.size * (1.0 + rng.range(-v, v)),
                    sway: bud.sway,
                });
            }
        }
        if last_level {
            if let Some(lv) = &p.leaves {
                let v = lv.size_variance.clamp(0.0, 1.0);
                for (_, s) in spread(
                    &sections,
                    lv.count,
                    (lv.start, lv.end),
                    lv.angle,
                    lv.rows,
                    &mut rng,
                ) {
                    leaf_list.push(Leaf {
                        origin: s.origin,
                        q: s.q,
                        size: lv.size * (1.0 + rng.range(-v, v)),
                        sway: bud.sway,
                    });
                }
            }
            if let Some(f) = &p.flowers {
                if flowering.next_f64() < f.share {
                    flower_list.push(Leaf {
                        origin: end.0,
                        q: end.1,
                        size: f.size,
                        sway: bud.sway,
                    });
                }
                for (_, s) in spread(&sections, f.count, (0.2, 1.0), 70.0, 0, &mut flowering) {
                    flower_list.push(Leaf {
                        origin: s.origin,
                        q: s.q,
                        size: f.size,
                        sway: bud.sway,
                    });
                }
            }
        } else if let Some(i) = bud.authored {
            for &child in &children[i] {
                let b = &p.branches[child];
                queue.push_back(Bud {
                    origin: b.path[0],
                    q: DQuat::IDENTITY,
                    length: 0.0,
                    radius: b.radii[0],
                    level: depths[child],
                    sections: b.path.len() as u32 - 1,
                    segments: b.segments,
                    sway: child_sway(b.path[0], b.radii[0]),
                    authored: Some(child),
                });
            }
        } else {
            let c = p.level[bud.level + 1];
            for (at, s) in spread(&sections, l.children, (c.start, 1.0), c.angle, 0, &mut rng) {
                let radius = (c.radius * s.radius).max(1e-4);
                queue.push_back(Bud {
                    origin: s.origin,
                    q: s.q,
                    length: c.length.max(0.0)
                        * if p.growth == Growth::Evergreen {
                            1.0 - at
                        } else {
                            1.0
                        },
                    radius,
                    level: bud.level + 1,
                    sections: c.sections.max(1),
                    segments: c.segments.max(3),
                    sway: child_sway(s.origin, radius),
                    authored: None,
                });
            }
        }
        limbs.push(Limb {
            sections,
            segments: bud.segments,
            base_radius: bud.radius,
            sway: bud.sway,
        });
    }

    let detail = if detail.is_finite() {
        detail.clamp(1.0 / 64.0, 1.0)
    } else {
        1.0
    };
    let stride = (1.0 / detail).round().max(1.0) as usize;
    let mut out = PlantMesh {
        branches: limbs.len(),
        ..PlantMesh::default()
    };
    let kite = leafing == Leafing::Kites;
    // A far level keeps the thickest limbs: the twigs it drops are under
    // a pixel where it draws, and their leaves stay.
    let mut kept = vec![true; limbs.len()];
    if kite && stride > 1 {
        let mut order: Vec<usize> = (1..limbs.len()).collect();
        order.sort_by(|a, b| {
            limbs[*b]
                .base_radius
                .total_cmp(&limbs[*a].base_radius)
                .then(a.cmp(b))
        });
        let keep = ((limbs.len() as f64 * detail).ceil() as usize).max(1) - 1;
        for &i in &order[keep.min(order.len())..] {
            kept[i] = false;
        }
    }
    for (limb, _) in limbs.iter().zip(&kept).filter(|(_, k)| **k) {
        wood(&mut out, limb, stride, detail);
    }
    if let Some(lv) = &p.leaves {
        // Fewer leaves cover as much: each as much larger in area.
        let scale = (stride as f64).sqrt();
        for leaf in leaf_list.iter().step_by(stride) {
            let u = colour.next_f64() as f32;
            let shade =
                1.0 + lv.color_variation.clamp(0.0, 1.0) * (colour.next_f64() as f32 - 0.5) * 0.6;
            let c: [f32; 3] =
                std::array::from_fn(|k| (lv.color[k] + (lv.color2[k] - lv.color[k]) * u) * shade);
            let wind = wind_of(leaf.sway, leaf.origin, 1.0);
            let (len, width) = (leaf.size * scale, leaf.size * scale * lv.width);
            let q = skyward(leaf.q, lv.facing, rolling.range(-0.5, 0.5));
            if let Some(mesh) = &p.leaf_mesh {
                custom_piece(&mut out, mesh, leaf.origin, q, [width, len, width], c, wind);
                out.leaf_count += 1;
                continue;
            }
            match lv.shape {
                LeafShape::Blade => {
                    let outline = (LEAF, kite);
                    blade(&mut out, leaf.origin, q, len, width, outline, c, wind)
                }
                LeafShape::Card => card(&mut out, leaf.origin, q, len, width, c, wind),
                LeafShape::Cross => {
                    card(&mut out, leaf.origin, leaf.q, len, width, c, wind);
                    let q = leaf.q * turn(DVec3::Y, 0.5 * double::PI);
                    card(&mut out, leaf.origin, q, len, width, c, wind);
                }
                // A far level's tuft is one kite over its cone: its
                // needles are under a pixel there. At full detail a tuft
                // stays needles (a kite welds onto no needle's corners, so
                // that level only added vertices; the chain drops it).
                LeafShape::Needles if kite && stride > 1 => {
                    blade(&mut out, leaf.origin, q, len, width, (LEAF, true), c, wind)
                }
                LeafShape::Needles => needles(&mut out, leaf.origin, q, len, width, c, wind),
                // A far level's cluster is its face-on card alone: the
                // crossed one adds little coverage at a few pixels.
                LeafShape::Tuft => {
                    card(&mut out, leaf.origin, q, len, width, c, wind);
                    if !(kite && stride > 1) {
                        let q = q * turn(DVec3::Y, 0.5 * double::PI);
                        card(&mut out, leaf.origin, q, len, width, c, wind);
                    }
                }
            }
            out.leaf_count += 1;
        }
    }
    if let Some(f) = &p.flowers {
        let petals = f.petals.clamp(1, 32);
        let lift = -(0.5 * double::PI - f.cup.clamp(0.0, 90.0) * double::PI / 180.0);
        for flower in &flower_list {
            let u = colour.next_f64() as f32;
            let c: [f32; 3] = std::array::from_fn(|k| f.color[k] + (f.color2[k] - f.color[k]) * u);
            let wind = wind_of(flower.sway, flower.origin, 0.6);
            if let Some(mesh) = &p.flower_mesh {
                custom_piece(
                    &mut out,
                    mesh,
                    flower.origin,
                    flower.q,
                    [flower.size * f.width, flower.size, flower.size * f.width],
                    c,
                    wind,
                );
                out.flower_count += 1;
                continue;
            }
            let offset = double::TAU * colour.next_f64();
            for k in 0..petals {
                let round = offset + double::TAU * f64::from(k) / f64::from(petals);
                let q = flower.q * turn(DVec3::Y, round) * turn(DVec3::X, lift);
                blade(
                    &mut out,
                    flower.origin,
                    q,
                    flower.size,
                    flower.size * f.width,
                    (PETAL, kite),
                    c,
                    wind,
                );
            }
            centre(
                &mut out,
                flower.origin,
                flower.q,
                flower.size,
                f.center_color,
                wind,
            );
            out.flower_count += 1;
        }
    }
    Ok(out)
}

/// `q` rolled about its own length so its face turns `facing` (0..1) of
/// the way to the sky, and `jitter` radians past that.
fn skyward(q: DQuat, facing: f64, jitter: f64) -> DQuat {
    let (y, z) = (q * DVec3::Y, q * DVec3::Z);
    // The sky's direction in the plane the face can turn in.
    let flat = DVec3::Y - y * y.y;
    let facing = facing.clamp(0.0, 1.0);
    if flat.length_squared() < 1e-8 || facing == 0.0 {
        return q;
    }
    let flat = flat.normalize();
    let roll = double::atan2(z.cross(flat).dot(y), z.dot(flat));
    (turn(y, roll * facing + jitter * facing) * q).normalize()
}

fn wind_of(sway: Sway, anchor: DVec3, flutter: f32) -> [f32; 8] {
    let (p, a) = (sway.pivot.as_vec3(), anchor.as_vec3());
    [p.x, p.y, p.z, sway.stiffness as f32, a.x, a.y, a.z, flutter]
}

/// One limb's rings, every `stride`th section (its ends always), as a
/// tube open at both ends: uv u round it (a whole number of metres, so a
/// bark texture meets itself), v along it in metres.
fn wood(out: &mut PlantMesh, limb: &Limb, stride: usize, detail: f64) {
    let segments = ((f64::from(limb.segments) * detail).round() as usize).max(3);
    let wraps = (double::TAU * limb.base_radius).round().max(1.0);
    let last = limb.sections.len() - 1;
    let mut rings: Vec<usize> = (0..=last).step_by(stride).collect();
    if rings.last() != Some(&last) {
        rings.push(last);
    }
    let m = &mut out.wood;
    let first = m.positions.len() as u32;
    let wind = wind_of(limb.sway, DVec3::ZERO, 0.0);
    let wind = [wind[0], wind[1], wind[2], wind[3], 0.0, 0.0, 0.0, 0.0];
    let mut v = 0.0;
    for (k, &i) in rings.iter().enumerate() {
        let s = &limb.sections[i];
        if k > 0 {
            v += s.origin.distance(limb.sections[rings[k - 1]].origin);
        }
        for j in 0..=segments {
            let (sin, cos) = double::sin_cos(double::TAU * (j % segments) as f64 / segments as f64);
            let n = s.q * DVec3::new(cos, 0.0, sin);
            m.positions
                .push((s.origin + n * s.radius).as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
            m.uvs
                .push([(j as f64 / segments as f64 * wraps) as f32, v as f32]);
            out.wood_wind.push(wind);
        }
    }
    let n = segments as u32 + 1;
    for i in 0..rings.len() as u32 - 1 {
        for j in 0..segments as u32 {
            let a = first + i * n + j;
            let (b, c, d) = (a + 1, a + n, a + n + 1);
            m.indices.extend([a, c, b, b, c, d]);
        }
    }
}

/// Vertices of a leaf-like piece at `origin` turned by `q`: x across it,
/// y along it, z its face.
fn piece(
    out: &mut PlantMesh,
    origin: DVec3,
    q: DQuat,
    verts: &[(DVec3, DVec3, [f32; 2], f32)],
    tris: &[u32],
    color: [f32; 3],
    wind: [f32; 8],
) {
    let m = &mut out.leaves;
    let first = m.positions.len() as u32;
    for (p, n, uv, shade) in verts {
        m.positions.push((origin + q * *p).as_vec3().to_array());
        m.normals
            .push((q * *n).normalize_or(DVec3::Y).as_vec3().to_array());
        m.uvs.push(*uv);
        m.colors
            .push([color[0] * shade, color[1] * shade, color[2] * shade, 1.0]);
        out.leaf_wind.push(wind);
    }
    m.indices.extend(tris.iter().map(|i| first + i));
}

#[allow(clippy::too_many_arguments)]
fn custom_piece(
    out: &mut PlantMesh,
    mesh: &Mesh,
    origin: DVec3,
    q: DQuat,
    scale: [f64; 3],
    color: [f32; 3],
    wind: [f32; 8],
) {
    let scale = DVec3::from(scale).max(DVec3::splat(1e-8));
    let verts: Vec<_> = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            (
                DVec3::from(p.map(f64::from)) * scale,
                (DVec3::from(mesh.normals[i].map(f64::from)) / scale).normalize_or(DVec3::Y),
                mesh.uvs[i],
                1.0,
            )
        })
        .collect();
    let first = out.leaves.positions.len();
    piece(out, origin, q, &verts, &mesh.indices, color, wind);
    for (i, c) in mesh.colors.iter().enumerate() {
        for (v, c) in out.leaves.colors[first + i].iter_mut().zip(c) {
            *v *= c;
        }
    }
}

/// A blade's edge at two heights, as (along, across, shade), and how far
/// along its tip is.
type Outline = ([(f64, f64, f32); 2], f64);
/// A leaf: widest under its middle, a pointed tip.
const LEAF: Outline = ([(0.3, 0.92, 0.95), (0.68, 0.74, 1.05)], 1.0);
/// A petal: widest near its end, which is blunt.
const PETAL: Outline = ([(0.45, 0.62, 0.95), (0.84, 1.0, 1.03)], 1.0);

/// A leaf or petal cupped along its midrib, darker at its stem: six
/// vertices, four triangles; as a kite (`kite`), its widest row alone:
/// four vertices, two triangles.
#[allow(clippy::too_many_arguments)]
fn blade(
    out: &mut PlantMesh,
    origin: DVec3,
    q: DQuat,
    length: f64,
    width: f64,
    ((rows, tip), kite): (Outline, bool),
    color: [f32; 3],
    wind: [f32; 8],
) {
    let (w, cup) = (0.5 * width, 0.12 * width);
    let mut verts = vec![(DVec3::ZERO, DVec3::Z, [0.5, 1.0], 0.7)];
    let widest = if rows[1].1 > rows[0].1 { 1 } else { 0 };
    let rows = rows
        .iter()
        .enumerate()
        .filter(|&(k, _)| !kite || k == widest)
        .map(|(_, r)| *r);
    for (along, across, shade) in rows {
        for side in [-1.0, 1.0] {
            verts.push((
                DVec3::new(side * across * w, along * length, cup * across),
                DVec3::new(-side * 0.35, 0.0, 1.0),
                [0.5 + 0.5 * (side * across) as f32, 1.0 - along as f32],
                shade,
            ));
        }
    }
    verts.push((
        DVec3::new(0.0, tip * length, -cup),
        DVec3::new(0.0, 0.2, 1.0),
        [0.5, 0.0],
        1.12,
    ));
    let tris: &[u32] = match kite {
        true => &[0, 2, 1, 1, 2, 3],
        false => &[0, 2, 1, 1, 2, 4, 1, 4, 3, 3, 4, 5],
    };
    piece(out, origin, q, &verts, tris, color, wind);
}

/// How many needles a tuft holds, and each one's width as a share of its
/// length (a pine needle is about 1.5 mm across and 10 cm long).
const NEEDLES: u32 = 4;
const NEEDLE_WIDTH: f64 = 0.04;

/// A tuft of [`NEEDLES`] needles from `origin`, each `length` long, fanned
/// round the tuft's stem (y) in a cone whose half-width at their tips is
/// `spread` of their length, the first along the face (z): each a sliver
/// from the shared root to its tip, widest a little short of it. Normals
/// lean out of the cone and up the face, as a needle lit from either side.
#[allow(clippy::too_many_arguments)]
fn needles(
    out: &mut PlantMesh,
    origin: DVec3,
    q: DQuat,
    length: f64,
    spread: f64,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let mut verts = vec![(DVec3::ZERO, DVec3::Z, [0.5, 1.0], 0.75)];
    let mut tris = Vec::new();
    let w = 0.5 * NEEDLE_WIDTH * length;
    for k in 0..NEEDLES {
        let (sin, cos) = double::sin_cos(double::TAU * f64::from(k) / f64::from(NEEDLES));
        let out_dir = DVec3::new(sin, 0.0, cos);
        let tip = (DVec3::Y + out_dir * spread.clamp(0.0, 2.0)).normalize() * length;
        let side = DVec3::Y.cross(out_dir);
        let normal = (out_dir + DVec3::Z * 0.5).normalize();
        let first = verts.len() as u32;
        verts.push((tip * 0.85 + side * w, normal, [1.0, 0.15], 1.0));
        verts.push((tip, normal, [0.5, 0.0], 1.1));
        tris.extend([0, first, first + 1]);
    }
    piece(out, origin, q, &verts, &tris, color, wind);
}

/// A quad for a leaf texture, its stem at the bottom of the image.
fn card(
    out: &mut PlantMesh,
    origin: DVec3,
    q: DQuat,
    length: f64,
    width: f64,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let w = 0.5 * width;
    piece(
        out,
        origin,
        q,
        &[
            (DVec3::new(-w, length, 0.0), DVec3::Z, [0.0, 0.0], 1.0),
            (DVec3::new(-w, 0.0, 0.0), DVec3::Z, [0.0, 1.0], 1.0),
            (DVec3::new(w, 0.0, 0.0), DVec3::Z, [1.0, 1.0], 1.0),
            (DVec3::new(w, length, 0.0), DVec3::Z, [1.0, 0.0], 1.0),
        ],
        &[0, 1, 2, 0, 2, 3],
        color,
        wind,
    );
}

/// A [`LeafShape::Tuft`]'s texture's side, in texels: a needle about
/// 1.5 mm across on a 40 cm card is two texels wide.
pub const TUFT_TEXELS: u32 = 256;

/// A pine branchlet's needles for [`LeafShape::Tuft`] cards, as
/// [`TUFT_TEXELS`]² RGBA8 rows from the top (sRGB colour, straight alpha
/// its coverage): a twig up from the bottom's middle, ranks of needles
/// angled up and out from either side of it and a bud at its tip, each
/// tapering to its point and a little lighter or darker than the next.
/// The colour is near white, for the leaf's vertex colour to tint;
/// uncovered texels carry a middling needle's, so filtering and mips
/// keep the edge's colour.
pub fn tuft_texture() -> Vec<u8> {
    let n = TUFT_TEXELS as usize;
    let size = n as f64;
    let mut rng = Rng::new(0x7f1e);
    // Straight colour (luminance) and coverage per texel.
    let mut lum = vec![0.82f64; n * n];
    let mut cover = vec![0.0f64; n * n];
    let mut stroke = |a: [f64; 2], b: [f64; 2], width: f64, shade: f64| {
        let (a, b) = ([a[0] * size, a[1] * size], [b[0] * size, b[1] * size]);
        let half = 0.5 * width * size;
        let lo = [a[0].min(b[0]) - half - 1.0, a[1].min(b[1]) - half - 1.0];
        let hi = [a[0].max(b[0]) + half + 1.0, a[1].max(b[1]) + half + 1.0];
        let d = [b[0] - a[0], b[1] - a[1]];
        let len2 = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
        for y in (lo[1].max(0.0) as usize)..(hi[1].min(size) as usize) {
            for x in (lo[0].max(0.0) as usize)..(hi[0].min(size) as usize) {
                let p = [x as f64 + 0.5 - a[0], y as f64 + 0.5 - a[1]];
                let t = ((p[0] * d[0] + p[1] * d[1]) / len2).clamp(0.0, 1.0);
                let (ex, ey) = (p[0] - d[0] * t, p[1] - d[1] * t);
                let dist = (ex * ex + ey * ey).sqrt();
                // Full width to two thirds along, then to its point.
                let w = half * (1.0 - ((t - 0.66) / 0.34).max(0.0)).max(0.15);
                let c = (w - dist + 0.5).clamp(0.0, 1.0);
                if c <= 0.0 {
                    continue;
                }
                let i = y * n + x;
                let a = c + cover[i] * (1.0 - c);
                lum[i] = (shade * c + lum[i] * cover[i] * (1.0 - c)) / a;
                cover[i] = a;
            }
        }
    };
    // The twig, leaning a little, from the foot to near the top.
    let tip = [0.5 + rng.range(-0.04, 0.04), 0.15];
    stroke([0.5, 1.0], tip, 0.012, 0.55);
    let at = |t: f64| [0.5 + (tip[0] - 0.5) * t, 1.0 + (tip[1] - 1.0) * t];
    let needle = |rng: &mut Rng, from: [f64; 2], angle: f64, length: f64| {
        let (s, c) = double::sin_cos(angle);
        // Kept inside the card with a texel to spare.
        let mut l = length;
        for _ in 0..8 {
            let e = [from[0] + s * l, from[1] - c * l];
            if e[0] > 0.01 && e[0] < 0.99 && e[1] > 0.01 {
                break;
            }
            l *= 0.85;
        }
        (
            from,
            [from[0] + s * l, from[1] - c * l],
            rng.range(0.009, 0.012),
            rng.range(0.78, 1.0),
        )
    };
    let mut strokes = Vec::new();
    // Along the twig: ranks of needles, a pair (one each side) every
    // 1/RANKS of its length from near its foot, angled 35 to 55 degrees
    // from it and longest at mid twig, each rank a little apart from the
    // next so the gaps between them stay open down the texture's mips (a
    // dense fill read as one leaf from a few metres).
    const RANKS: u32 = 26;
    for k in 0..RANKS {
        let t = 0.08 + 0.9 * (f64::from(k) + rng.range(0.0, 0.4)) / f64::from(RANKS);
        let length = rng.range(0.36, 0.44) * (1.0 - 0.5 * (t - 0.45).abs());
        for side in [1.0, -1.0] {
            let angle = side * rng.range(35.0, 55.0).to_radians();
            let length = length * rng.range(0.9, 1.0);
            strokes.push(needle(&mut rng, at(t), angle, length));
        }
    }
    // The bud at its tip: a few short needles.
    for k in 0..7 {
        let angle = (-30.0 + 10.0 * f64::from(k) + rng.range(-3.0, 3.0)).to_radians();
        let length = rng.range(0.1, 0.14);
        strokes.push(needle(&mut rng, tip, angle, length));
    }
    for (a, b, w, shade) in strokes {
        stroke(a, b, w, shade);
    }
    let q = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    lum.iter()
        .zip(&cover)
        .flat_map(|(l, c)| [q(*l), q(*l), q(*l), q(*c)])
        .collect()
}

/// A flower's centre: a hexagon facing along its stem, a little above
/// the petals' roots.
fn centre(
    out: &mut PlantMesh,
    origin: DVec3,
    q: DQuat,
    size: f64,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let (r, lift) = (0.22 * size, 0.06 * size);
    let mut verts = vec![(DVec3::new(0.0, lift * 1.5, 0.0), DVec3::Y, [0.5, 0.5], 1.0)];
    let mut tris = Vec::new();
    for k in 0..6u32 {
        let (sin, cos) = double::sin_cos(double::TAU * f64::from(k) / 6.0);
        verts.push((
            DVec3::new(cos * r, lift, sin * r),
            DVec3::new(0.4 * cos, 1.0, 0.4 * sin),
            [0.5 + 0.5 * cos as f32, 0.5 + 0.5 * sin as f32],
            0.85,
        ));
        tris.extend([0, 1 + (k + 1) % 6, 1 + k]);
    }
    piece(out, origin, q, &verts, &tris, color, wind);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ways this could fail: a seed grows another plant on another run (a
    /// hash map's order, libm), two seeds grow the same one, or the
    /// colours' and flowers' draws move the wood.
    #[test]
    fn a_seed_names_one_plant_and_colours_and_flowers_leave_its_shape_alone() {
        let p = Plant::default();
        let a = plant(&p, 1.0).unwrap();
        assert_eq!(a, plant(&p, 1.0).unwrap());
        let other = plant(
            &Plant {
                seed: 2,
                ..p.clone()
            },
            1.0,
        )
        .unwrap();
        assert_ne!(a.wood.positions, other.wood.positions);
        let mut flowered = p;
        flowered.flowers = Some(Flowers::default());
        flowered.leaves = Some(Leaves {
            color: [1.0, 0.0, 0.0],
            ..Leaves::default()
        });
        let f = plant(&flowered, 1.0).unwrap();
        assert_eq!(a.wood, f.wood);
        assert_eq!(
            a.leaves.positions[..],
            f.leaves.positions[..a.leaves.positions.len()]
        );
        assert!(f.flower_count > 0 && a.flower_count == 0);
    }
}
