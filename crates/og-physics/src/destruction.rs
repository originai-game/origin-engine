//! Destruction, with no ECS, rapier or renderer dependency: the state one
//! destructible keeps while it breaks ([`Instance`]: the health of every
//! bond, its anchors and its chunks) over a prefractured asset
//! ([`FractureAsset`], og-physics-data), radial damage, the stress solver
//! of NVIDIA Blast ([`stress`]), the support graph's islands, and the 2D
//! pixel terrain ([`terrain2d`]), and a prop's tick over them ([`prop`]).
//! og-runtime's `destruction` system drives it from the world.
//!
//! Arithmetic uses `+ - * /` and `sqrt` in fixed orders: the same
//! bits on every host, so a fracture replays.

pub mod prop;
pub mod stress;
pub mod terrain2d;

use glam::Vec3;
pub use og_physics_data::fracture::{Bond, Chunk, FractureAsset, NO_MATERIAL, NONE};
use serde::{Deserialize, Serialize};
use stress::{AngLin6, Section, SolverBond, SolverNode, StressLimits, StressProcessor};

/// How much more damage a chunk takes before it shatters than a bond of
/// its cross-section before it breaks.
pub const SHATTER: f32 = 3.0;

/// How one destructible's material answers damage and load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    /// Damage a square metre of bond takes before it breaks (N·s/m²: an
    /// impulse of that many newton-seconds through 1 m² breaks it).
    pub toughness: f32,
    /// The stress solver's limits (Pa).
    pub limits: StressLimits,
    /// kg/m³: the chunks' mass for the stress solver.
    pub density: f32,
}

/// A radial damage: `amount` at `point` (the destructible's local space),
/// all of it within `min_radius`, falling linearly to nothing at
/// `max_radius` (Blast's `NvBlastExtRadialDamageDesc` falloff).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Damage {
    pub point: Vec3,
    pub min_radius: f32,
    pub max_radius: f32,
    pub amount: f32,
}

impl Damage {
    pub fn at(&self, p: Vec3) -> f32 {
        if !self.point.is_finite()
            || !self.min_radius.is_finite()
            || !self.max_radius.is_finite()
            || !self.amount.is_finite()
            || self.min_radius < 0.0
            || self.min_radius > self.max_radius
            || self.max_radius <= 0.0
            || self.amount <= 0.0
        {
            return 0.0;
        }
        let d = (p - self.point).length();
        if d <= self.min_radius {
            self.amount
        } else if d >= self.max_radius {
            0.0
        } else {
            self.amount * (self.max_radius - d) / (self.max_radius - self.min_radius)
        }
    }
}

/// Where something holds up a chunk of an island no anchor holds: a loose
/// island resting on a pier, a pile or the ground, for
/// [`Instance::stress`]. In the model's space, as the chunk's own points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Support {
    pub chunk: u32,
    /// Where it bears on the chunk.
    pub point: Vec3,
    /// The area it bears on (m², before the destructible's scale).
    pub area: f32,
}

/// One connected group of support chunks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Island {
    /// Its support chunks, ascending; the first names it.
    pub chunks: Vec<u32>,
    /// Held by an intact anchor bond.
    pub anchored: bool,
}

/// The state of one destructible while it breaks: world state (saved,
/// hashed, restored by its owner's state block).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    /// Per bond: its remaining health, 1 intact to 0 broken (the share of
    /// its area that still holds: Blast's bond health as effective area).
    pub bonds: Vec<f32>,
    /// Per support chunk: the health of its anchor bond (0 none or broken).
    pub anchors: Vec<f32>,
    /// Per chunk: damage taken (N·s), which shatters a loose chunk with
    /// children into them once past [`Instance::chunk_health`].
    pub chunk_damage: Vec<f32>,
    /// Per support chunk: shattered into its children.
    pub shattered: Vec<bool>,
    /// Damage or a break since the stress solver last found the graph at
    /// rest: it runs again.
    pub dirty: bool,
    /// Physical bond forces from the last solve, keyed by (kind, asset index).
    /// Saved with the instance so a capped solve resumes identically after restore.
    pub impulses: Vec<(u8, u32, AngLin6)>,
    pub supports: Vec<Support>,
    /// Local force (N) and moment about each loaded chunk's centre (N·m).
    contacts: Vec<(u32, AngLin6)>,
    pending: Option<Box<(Problem, stress::Progress)>>,
}

/// Finish the load that began the solve even under continuous fire. Keep
/// the inputs, not the derived matrix, and never roll back a later hit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Problem {
    chunks: Vec<u32>,
    bonds: Vec<f32>,
    anchors: Vec<f32>,
    gravity: Vec3,
    scale: f32,
    density: f32,
    limits: StressLimits,
    iterations: u32,
    supports: Vec<Support>,
    contacts: Vec<(u32, AngLin6)>,
}

impl Instance {
    pub fn new(a: &FractureAsset) -> Instance {
        Instance {
            bonds: vec![1.0; a.bonds.len()],
            anchors: a.chunks[..a.support as usize]
                .iter()
                .map(|c| if c.anchor_area > 0.0 { 1.0 } else { 0.0 })
                .collect(),
            chunk_damage: vec![0.0; a.chunks.len()],
            shattered: vec![false; a.support as usize],
            dirty: false,
            impulses: Vec::new(),
            supports: Vec::new(),
            contacts: Vec::new(),
            pending: None,
        }
    }

    /// Ignore solver jitter relative to the last accepted load, never to the
    /// preceding sample: a slowly moving load must eventually wake the graph.
    pub fn set_contacts(&mut self, contacts: Vec<(u32, AngLin6)>) {
        // A centred load can have zero moment. Ignore centre-of-pressure
        // drift below a millimetre even there.
        if self.contacts.len() != contacts.len()
            || self.contacts.iter().zip(&contacts).any(|((i, a), (j, b))| {
                let force2 = a.lin.length_squared();
                i != j
                    || a.lin.distance_squared(b.lin) > 0.0001 * force2
                    || a.ang.distance_squared(b.ang)
                        > (0.0001 * a.ang.length_squared()).max(0.000001 * force2)
            })
        {
            self.contacts = contacts;
            self.dirty = true;
        }
    }

    /// Whether nothing has broken yet.
    pub fn intact(&self) -> bool {
        self.bonds.iter().all(|&h| h > 0.0) && !self.shattered.iter().any(|&s| s)
    }

    /// The damage a chunk takes before it shatters into its children: its
    /// cross-section (volume^(2/3), scaled by `scale`²) times toughness,
    /// times [`SHATTER`]: a hit that breaks the bonds round a chunk does
    /// not by itself break the chunk.
    pub fn chunk_health(a: &FractureAsset, chunk: u32, scale: f32, toughness: f32) -> f32 {
        SHATTER * sq_cube_root(a.chunks[chunk as usize].volume) * scale * scale * toughness
    }

    /// Applies a radial damage to every intact bond, anchor and chunk it
    /// reaches (`scale`: the destructible's uniform scale, so areas are in
    /// square metres). `place` maps a point of the model's space, on chunk
    /// `c` (a bond's first chunk, an anchor's, a chunk's own), to the
    /// damage's space: the chunks of a broken prop have moved apart, each
    /// with its own transform. Answers whether anything took damage; a
    /// bond whose health reaches 0 is broken.
    pub fn damage(
        &mut self,
        a: &FractureAsset,
        d: &Damage,
        scale: f32,
        m: &Material,
        place: &dyn Fn(u32, Vec3) -> Vec3,
        exposed: &[bool],
    ) -> bool {
        let mut any = false;
        let tough = m.toughness.max(1e-6);
        for (k, b) in a.bonds.iter().enumerate() {
            let h = &mut self.bonds[k];
            if *h <= 0.0
                || (!exposed.is_empty() && !exposed[b.a as usize] && !exposed[b.b as usize])
            {
                continue;
            }
            let amount = d.at(place(b.a, b.centroid));
            if amount > 0.0 {
                *h = (*h - amount / (b.area * scale * scale * tough)).max(0.0);
                any = true;
            }
        }
        for (i, c) in a.chunks[..a.support as usize].iter().enumerate() {
            let h = &mut self.anchors[i];
            if *h <= 0.0 || (!exposed.is_empty() && !exposed[i]) {
                continue;
            }
            let amount = d.at(place(i as u32, c.anchor_centroid));
            if amount > 0.0 {
                *h = (*h - amount / (c.anchor_area * scale * scale * tough)).max(0.0);
                any = true;
            }
        }
        for (i, c) in a.chunks.iter().enumerate() {
            if !exposed.is_empty() && !exposed[i] {
                continue;
            }
            let amount = d.at(place(i as u32, c.centroid));
            if amount > 0.0 {
                self.chunk_damage[i] += amount;
                any = true;
            }
        }
        self.dirty |= any;
        any
    }

    /// The chunks of anchored `islands` that nothing bears from below:
    /// no standing block under it across a bed joint (a bond facing down,
    /// within 45° of `-up`: a cracked joint bears as well as a sound one,
    /// the brick still sits on the brick) and no foundation (an intact
    /// anchor under it). Masonry held only from its side, by the blocks
    /// beside it or a tie-in, falls. What bears a block off its middle, and
    /// what holds it down there, is [`Instance::stress`]'s to judge.
    pub fn unsupported(&self, a: &FractureAsset, islands: &[Island], up: Vec3) -> Vec<u32> {
        let mut standing = vec![false; a.support as usize];
        for &c in islands
            .iter()
            .filter(|i| i.anchored)
            .flat_map(|i| &i.chunks)
        {
            standing[c as usize] = true;
        }
        // A foundation: an intact anchor lying under the block (one anchor
        // stands for all of a chunk's faces on the world, so a corner
        // block's lies under it and to its side).
        let mut borne: Vec<bool> = (0..a.support as usize)
            .map(|c| {
                let ch = &a.chunks[c];
                let below = ch.hull.iter().map(|h| -h.dot(up)).fold(0.0f32, f32::max);
                self.anchors[c] > 0.0
                    && ch.anchor_area > 0.0
                    && (ch.centroid - ch.anchor_centroid).dot(up) > 0.25 * below
            })
            .collect();
        for b in &a.bonds {
            let rise = b.normal.dot(up);
            if rise >= 0.7 {
                borne[b.b as usize] |= standing[b.a as usize];
            } else if rise <= -0.7 {
                borne[b.a as usize] |= standing[b.b as usize];
            }
        }
        (0..a.support)
            .filter(|&c| standing[c as usize] && !borne[c as usize])
            .collect()
    }

    /// Frees chunk `c` from the graph: every bond it has and its anchor
    /// break, so it falls on its own.
    pub fn free(&mut self, a: &FractureAsset, c: u32) {
        for (k, b) in a.bonds.iter().enumerate() {
            if b.a == c || b.b == c {
                self.bonds[k] = 0.0;
            }
        }
        self.anchors[c as usize] = 0.0;
        self.dirty = true;
    }

    /// The islands of the support graph: support chunks (not shattered)
    /// joined by intact bonds, each anchored when one of its chunks keeps
    /// an intact anchor; ordered by their first chunk.
    pub fn islands(&self, a: &FractureAsset) -> Vec<Island> {
        let n = a.support as usize;
        let mut parent: Vec<u32> = (0..n as u32).collect();
        fn find(p: &mut [u32], mut i: u32) -> u32 {
            while p[i as usize] != i {
                p[i as usize] = p[p[i as usize] as usize];
                i = p[i as usize];
            }
            i
        }
        for (k, b) in a.bonds.iter().enumerate() {
            if self.bonds[k] > 0.0 && !self.shattered[b.a as usize] && !self.shattered[b.b as usize]
            {
                let (x, y) = (find(&mut parent, b.a), find(&mut parent, b.b));
                if x != y {
                    parent[x.max(y) as usize] = x.min(y);
                }
            }
        }
        let mut out: Vec<Island> = Vec::new();
        let mut at: Vec<usize> = vec![usize::MAX; n];
        for i in 0..n as u32 {
            if self.shattered[i as usize] {
                continue;
            }
            let r = find(&mut parent, i) as usize;
            if at[r] == usize::MAX {
                at[r] = out.len();
                out.push(Island {
                    chunks: Vec::new(),
                    anchored: false,
                });
            }
            let isl = &mut out[at[r]];
            isl.chunks.push(i);
            isl.anchored |= self.anchors[i as usize] > 0.0;
        }
        out
    }

    /// Runs the stress solver over the islands that are held up (anchored,
    /// or with a chunk among `supports`) under `gravity` (local space,
    /// m/s²) and damages the bonds and anchors it finds past their elastic
    /// limits (bonds only: anchors and supports carry what they are given;
    /// damage breaks anchors). `islands` is [`Instance::islands`] or some
    /// of them. Answers how many bonds broke; clears `dirty` when nothing
    /// took damage (the graph is at rest).
    ///
    /// `budget` is the tick's solver work left in weighted 6×6 block
    /// operations. Finish the current joint, pivot or round, then resume
    /// next tick. Never apply damage from a half-finished solve.
    #[allow(clippy::too_many_arguments)]
    pub fn stress(
        &mut self,
        a: &FractureAsset,
        islands: &[Island],
        supports: &[Support],
        gravity: Vec3,
        scale: f32,
        m: &Material,
        iterations: u32,
        budget: &mut u64,
    ) -> u32 {
        self.supports = supports.to_vec();
        if *budget == 0 {
            return 0;
        }
        let held = |i: &&Island| i.anchored || supports.iter().any(|s| i.chunks.contains(&s.chunk));
        let current = Problem {
            chunks: islands
                .iter()
                .filter(held)
                .flat_map(|i| i.chunks.iter().copied())
                .collect(),
            bonds: self.bonds.clone(),
            anchors: self.anchors.clone(),
            gravity,
            scale,
            density: m.density,
            limits: m.limits,
            iterations,
            supports: supports.to_vec(),
            contacts: self.contacts.clone(),
        };
        let (graph, resume, changed) = match self.pending.take_if(|p| {
            if supports.is_empty() {
                p.0.supports.is_empty()
            } else {
                !p.0.supports.is_empty() && p.0.chunks == current.chunks
            }
        }) {
            Some(p) => {
                let changed = p.0 != current;
                (p.0, Some(p.1), changed)
            }
            None => (current, None, false),
        };
        let Problem {
            gravity,
            scale,
            density,
            limits,
            iterations,
            ..
        } = graph;
        let s2 = scale * scale;
        let mut node_of = vec![NONE; a.support as usize];
        // Every chunk of a held island, then the world under each anchor
        // and support.
        let mut nodes = Vec::new();
        let mut loads = Vec::new();
        for &c in &graph.chunks {
            let ch = &a.chunks[c as usize];
            let mass = ch.volume * s2 * scale * density;
            node_of[c as usize] = nodes.len() as u32;
            nodes.push(SolverNode {
                com: ch.centroid * scale,
                fixed: false,
            });
            loads.push(AngLin6 {
                ang: Vec3::ZERO,
                lin: gravity * mass,
            });
        }
        for &(chunk, load) in &graph.contacts {
            if let Some(node) = loads.get_mut(node_of[chunk as usize] as usize) {
                node.lin += load.lin;
                node.ang += load.ang;
            }
        }
        if nodes.is_empty() {
            self.dirty = false;
            return 0;
        }
        // (bond kind, index): 0 a bond, 1 an anchor.
        let mut which: Vec<(u8, u32)> = Vec::new();
        let mut bonds: Vec<SolverBond> = Vec::new();
        for (k, b) in a.bonds.iter().enumerate() {
            let (na, nb) = (node_of[b.a as usize], node_of[b.b as usize]);
            if graph.bonds[k] <= 0.0 || na == NONE || nb == NONE {
                continue;
            }
            let (area, inertia) = (s2 * graph.bonds[k], s2 * s2 * graph.bonds[k]);
            bonds.push(SolverBond {
                nodes: [na, nb],
                centroid: b.centroid * scale,
                section: Section {
                    normal: b.normal,
                    axis: b.section_axis,
                    area: b.area * area,
                    inertia: b.section_inertia.map(|i| i * inertia),
                    reach: b.section_reach.map(|r| r * scale),
                },
                contact: limits.masonry().then_some(limits.friction),
            });
            which.push((0, k as u32));
        }
        for (i, c) in a.chunks[..a.support as usize].iter().enumerate() {
            let n = node_of[i];
            if n == NONE || graph.anchors[i] <= 0.0 {
                continue;
            }
            let world = nodes.len() as u32;
            nodes.push(SolverNode {
                com: c.anchor_centroid * scale,
                fixed: true,
            });
            loads.push(AngLin6::default());
            // From the world towards the chunk.
            bonds.push(SolverBond {
                nodes: [world, n],
                centroid: c.anchor_centroid * scale,
                section: Section::square(c.anchor_normal, c.anchor_area * graph.anchors[i] * s2),
                contact: Some(limits.friction),
            });
            which.push((1, i as u32));
        }
        // What a loose island rests on: the world as an anchor that never
        // breaks (kind 2).
        for sp in &graph.supports {
            let n = node_of[sp.chunk as usize];
            if n == NONE {
                continue;
            }
            let c = &a.chunks[sp.chunk as usize];
            let world = nodes.len() as u32;
            nodes.push(SolverNode {
                com: sp.point * scale,
                fixed: true,
            });
            loads.push(AngLin6::default());
            let normal = (c.centroid - sp.point).normalize_or_zero();
            bonds.push(SolverBond {
                nodes: [world, n],
                centroid: sp.point * scale,
                section: Section::square(normal, sp.area * s2),
                contact: Some(limits.friction),
            });
            which.push((2, sp.chunk));
        }
        let sp = StressProcessor::prepare(&nodes, &bonds);
        // Sort previous impulses stably by (kind, idx) so warm-start lookup is
        // O(log B) while preserving first-match tie-breaking.
        if !self.impulses.is_sorted_by_key(|&(k, i, _)| (k, i)) {
            self.impulses.sort_by_key(|&(k, i, _)| (k, i));
        }
        let mut j: Vec<_> = which
            .iter()
            .map(|&(kind, idx)| {
                let pos = self
                    .impulses
                    .partition_point(|&(k, i, _)| (k, i) < (kind, idx));
                match self.impulses.get(pos) {
                    Some(&(k, i, impulse)) if k == kind && i == idx => impulse,
                    _ => AngLin6::default(),
                }
            })
            .collect();
        let (held, owed) = match sp.solve(
            &mut j,
            &loads,
            limits.compression_fatal,
            iterations,
            budget,
            resume,
        ) {
            Ok(answer) => answer,
            Err(work) => {
                self.pending = Some(Box::new((graph, work)));
                self.dirty = true;
                return 0;
            }
        };
        self.impulses.clear();
        for (&(kind, idx), &impulse) in which.iter().zip(&j) {
            self.impulses.push((kind, idx, impulse));
        }
        // During separation open the moving joints and crush contacts
        // already past their fatal load. Do not accumulate partial wear
        // from trial forces until the remaining structure balances.
        let most = owed.iter().copied().fold(0.0, f32::max);
        let parts = |k: usize| !held && iterations == 0 && most > 0.0 && owed[k] >= 0.5 * most;
        let mut broke = 0;
        let mut damaged = false;
        for (k, (kind, idx)) in which.iter().enumerate() {
            if (*kind == 0 && self.bonds[*idx as usize] <= 0.0)
                || (*kind == 1 && self.anchors[*idx as usize] <= 0.0)
            {
                continue;
            }
            let section = &bonds[k].section;
            // A foundation is a contact, not glue. A separating load with
            // no compressive reaction opens it instead of suspending a chunk.
            if *kind == 1
                && (parts(k)
                    || j[k].lin.dot(section.normal) >= 0.0 && gravity.dot(section.normal) > 0.0)
            {
                self.anchors[*idx as usize] = 0.0;
                damaged = true;
                broke += 1;
                continue;
            }
            let mult = if parts(k) {
                1.0
            } else {
                limits.damage(stress::bond_stress(j[k], &bonds[k]))
            };
            if mult <= 0.0 || (!held && iterations == 0 && mult < 1.0) {
                continue;
            }
            // Only bonds between chunks give way under load: an anchor is
            // the world the prop is built into (a foundation, the walls a
            // wall is tied into), as strong as it is, and a support is
            // what a loose island rests on. Damage breaks anchors.
            let h = match kind {
                0 => &mut self.bonds[*idx as usize],
                _ => continue,
            };
            damaged = true;
            // Blast: the bond loses health × multiplier; at or past the
            // fatal limit (multiplier ≥ 1) it breaks.
            *h = if mult >= 1.0 {
                0.0
            } else {
                (*h - *h * mult).max(0.0)
            };
            if *h < 1e-3 {
                *h = 0.0;
                broke += 1;
            }
        }
        self.dirty = changed || damaged || !held;
        broke
    }
}

/// The cube root of `x` ≥ 0 without `powf` (not the same bits on every
/// host): Kahan's bit estimate, then Newton's method.
pub fn cube_root(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut r = f32::from_bits(x.to_bits() / 3 + 709_921_077);
    for _ in 0..4 {
        r = (2.0 * r + x / (r * r)) / 3.0;
    }
    r
}

/// x^(2/3), as [`cube_root`].
fn sq_cube_root(x: f32) -> f32 {
    let r = cube_root(x);
    r * r
}
