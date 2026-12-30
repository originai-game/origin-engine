//! The stress solver: for a support graph of nodes (chunks, the world)
//! joined by bonds, the bond forces that hold every node against its load
//! (its weight), and from them each bond's compression, tension and shear.
//!
//! The model is that of NVIDIA Blast
//! (`blast/source/shared/stress_solver/` and the bond stress of
//! `blast/source/sdk/extensions/stress/NvBlastExtStressSolver.cpp` of
//! NVIDIA-Omniverse/PhysX, Copyright (c) 2008-2025 NVIDIA Corporation,
//! BSD-3-Clause, `third_party/blast/LICENSE.md`,
//! `third_party/blast/README.md`). The sparse factor uses f64, forces f32.
//!
//! A wall has far more joints than it needs to stand, so endless sets of
//! forces hold it. Blast answers the one of least force, whatever the joints
//! are; this one starts at the least strain energy solution and projects
//! onto the allowed forces of the contacts. A
//! contact only presses: masonry's joints and what the world holds a chunk
//! by. Everything is `+ - * /` and `sqrt` in one order, the same bits on
//! every host.

use glam::Vec3;
use serde::{Deserialize, Serialize};
use wide::f32x4 as V;
mod factor;

// Lanes hold xyz and padding or four limits of one joint. Every node
// and norm still sums in joint order.
fn pack(v: Vec3) -> V {
    V::new([v.x, v.y, v.z, 0.])
}

fn unpack(v: V) -> Vec3 {
    let [x, y, z, _] = v.to_array();
    Vec3::new(x, y, z)
}

fn sq(v: V) -> f32 {
    let [x, y, z, _] = (v * v).to_array();
    x + y + z
}

// Store both cyclic permutations of each lever arm once for the cross products.
fn swizzles(v: V) -> [V; 2] {
    let [x, y, z, w] = v.to_array();
    [V::new([y, z, x, w]), V::new([z, x, y, w])]
}

fn cross(a: [V; 2], b: [V; 2]) -> V {
    a[0] * b[1] - b[0] * a[1]
}

fn mul(m: [V; 3], v: Vec3) -> V {
    m[0] * v.x + m[1] * v.y + m[2] * v.z
}

#[derive(Clone, Copy, Default)]
struct Balance {
    ang: V,
    lin: V,
}

impl Balance {
    fn pack(v: AngLin6) -> Self {
        Self {
            ang: pack(v.ang),
            lin: pack(v.lin),
        }
    }

    fn unpack(self) -> AngLin6 {
        AngLin6 {
            ang: unpack(self.ang),
            lin: unpack(self.lin),
        }
    }
}

/// Blast's `AngLin6`: an angular and a linear part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AngLin6 {
    pub ang: Vec3,
    pub lin: Vec3,
}

impl AngLin6 {
    fn dot(self, o: AngLin6) -> f32 {
        self.ang.dot(o.ang) + self.lin.dot(o.lin)
    }
    fn madd(self, s: f32, o: AngLin6) -> AngLin6 {
        AngLin6 {
            ang: self.ang + o.ang * s,
            lin: self.lin + o.lin * s,
        }
    }
}

/// A node of the support graph.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SolverNode {
    /// Its centre of mass.
    pub com: Vec3,
    /// The world: it takes any force.
    pub fixed: bool,
}

/// How far off a joint's middle, as a share of its reach, a joint that only
/// presses can bear: past it what is left to press on is a corner.
const EDGE: f32 = 0.9;

/// The section of a joint: what it is stiff and strong by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Section {
    pub normal: Vec3,
    /// The way across the joint it spreads least; `normal` × `axis` is the
    /// way it spreads most.
    pub axis: Vec3,
    pub area: f32,
    /// Second moments of area (m⁴) by the spread along `axis` and across it.
    pub inertia: [f32; 2],
    /// How far it reaches from its centroid, along `axis` and across it.
    pub reach: [f32; 2],
}

impl Section {
    /// A square of `area`, for a joint whose outline is not known.
    pub fn square(normal: Vec3, area: f32) -> Section {
        let i = area * area / 12.0;
        Section {
            normal,
            axis: normal.any_orthonormal_vector(),
            area,
            inertia: [i; 2],
            reach: [area.max(0.0).sqrt() / 2.0; 2],
        }
    }

    /// A moment's parts: the twist, and the bending that loads the edges
    /// along `axis` and across it.
    fn parts(&self, moment: Vec3) -> [f32; 3] {
        [
            moment.dot(self.normal),
            moment.dot(self.normal.cross(self.axis)),
            moment.dot(self.axis),
        ]
    }

    fn moment(&self, p: [f32; 3]) -> Vec3 {
        self.normal * p[0] + self.normal.cross(self.axis) * p[1] + self.axis * p[2]
    }
}

/// A joint between two nodes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SolverBond {
    pub nodes: [u32; 2],
    pub centroid: Vec3,
    pub section: Section,
    /// The friction of a joint that only presses: it takes no pull, slides
    /// past that share of its pressure, and bends no further than its
    /// pressure can lie from its middle. None holds every way.
    pub contact: Option<f32>,
}

/// A joint in the solver's own measure, where its force and moment are over
/// the square roots of its area and second moments: the squared length of
/// that is the strain energy the joint stores, so the shortest answer that
/// holds every node is the elastic one.
#[derive(Clone, Copy, Debug, Default)]
struct Coupling {
    node: [u32; 2],
    offset: [[V; 2]; 2],
    lin: f32,
    twist: [V; 3],
    trans: [V; 3],
}

// The same pressure limits govern projection and the work bound.
#[derive(Clone, Copy, Debug, Default)]
struct Limit {
    section: Section,
    lin: f32,
    ang: [f32; 3],
    contact: Option<V>,
}

impl Limit {
    fn untwist(&self, v: Vec3) -> Vec3 {
        let p = self.section.parts(v);
        let over = |a: f32, b: f32| if b > 0.0 { a / b } else { 0.0 };
        self.section.moment([
            over(p[0], self.ang[0]),
            over(p[1], self.ang[1]),
            over(p[2], self.ang[2]),
        ])
    }

    fn parts(&self, y: AngLin6) -> (f32, Vec3, [f32; 3], V) {
        let n = self.section.normal;
        let pull = y.lin.dot(n);
        let tangent = y.lin - n * pull;
        let turn = self.section.parts(y.ang);
        let parts = V::new([tangent.length(), turn[0], turn[1], turn[2]]).abs();
        (pull, tangent, turn, parts)
    }

    /// The nearest force a contact can carry.
    fn press(&self, y: AngLin6) -> AngLin6 {
        let Some(c) = self.contact else {
            return y;
        };
        let n = self.section.normal;
        let (pull, tangent, turn, x) = self.parts(y);
        // The pressure p that brings (p - p0)² + Σ (part - most·p)²₊ lowest.
        let mut pressure = (-pull).max(0.0);
        // An unchanged set of active limits gives the same quotient.
        // Keep the four additions in order for deterministic replay.
        let mut last = 0;
        for _ in 0..8 {
            let active = x.simd_gt(c * pressure);
            if active.to_bitmask() == last {
                break;
            }
            last = active.to_bitmask();
            let sum = |base, terms: V| {
                (active & terms)
                    .to_array()
                    .into_iter()
                    .fold(base, |a, b| a + b)
            };
            let num = sum(-pull, c * x);
            let den = sum(1., c * c);
            pressure = (num / den).max(0.0);
        }
        let max = c * pressure;
        let hold = x.simd_gt(max).select(max / x, V::ONE).to_array();
        AngLin6 {
            ang: self
                .section
                .moment([turn[0] * hold[1], turn[1] * hold[2], turn[2] * hold[3]]),
            lin: tangent * hold[0] - n * pressure,
        }
    }
}

/// The joints of a support graph, prepared once.
#[derive(Clone, Debug, Default)]
pub struct StressProcessor {
    /// Per node, what its force and moment balance are scaled by (0: fixed),
    /// one over the root of what its joints put on that balance.
    scale: Vec<[f32; 2]>,
    couplings: Vec<Coupling>,
    limits: Vec<Limit>,
}

/// Only the iterate and progress counters are state. The factor is a
/// deterministic function of the frozen graph and the paid pivot count.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Progress {
    iterate: Vec<AngLin6>,
    paid: usize,
    #[serde(skip)]
    factor: Box<factor::Factor>,
    taken: u32,
}

impl PartialEq for Progress {
    fn eq(&self, other: &Self) -> bool {
        self.paid == other.paid && self.taken == other.taken && self.iterate == other.iterate
    }
}

impl StressProcessor {
    pub fn prepare(nodes: &[SolverNode], bonds: &[SolverBond]) -> StressProcessor {
        let mut sum = vec![[0.0f32; 2]; nodes.len()];
        let mut couplings = Vec::with_capacity(bonds.len());
        let mut limits = Vec::with_capacity(bonds.len());
        for bond in bonds {
            let s = bond.section;
            let [i, k] = s.inertia;
            let ang = [
                (i + k).max(0.0).sqrt(),
                i.max(0.0).sqrt(),
                k.max(0.0).sqrt(),
            ];
            // Rotate the section's diagonal stiffness into the model frame
            // once, not into and out of the section twice per iteration.
            let basis = glam::Mat3::from_cols(s.normal, s.normal.cross(s.axis), s.axis);
            let twist = basis * glam::Mat3::from_diagonal(ang.into()) * basis.transpose();
            let cols = |m: glam::Mat3| [m.x_axis, m.y_axis, m.z_axis].map(pack);
            let offset = bond.nodes.map(|n| bond.centroid - nodes[n as usize].com);
            let c = Coupling {
                node: bond.nodes,
                offset: offset.map(|o| swizzles(pack(o))),
                lin: s.area.max(0.0).sqrt(),
                twist: cols(twist),
                trans: cols(twist.transpose()),
            };
            limits.push(Limit {
                section: s,
                lin: c.lin,
                ang,
                contact: bond.contact.map(|friction| {
                    // Slide, twist and the two bends per unit of pressure.
                    let over = |a: f32, b: f32| if b > 0.0 { a * c.lin / b } else { 0.0 };
                    let [along, across] = s.reach.map(|r| r * EDGE);
                    V::new([
                        friction,
                        over(friction * 0.5 * (along + across), ang[0]),
                        over(along, ang[1]),
                        over(across, ang[2]),
                    ])
                }),
            });
            for (n, o) in c.node.iter().zip(offset) {
                let t = &mut sum[*n as usize];
                t[0] += s.area;
                t[1] += (i + k) + s.area * o.length_squared();
            }
            couplings.push(c);
        }
        let scale = nodes
            .iter()
            .zip(sum)
            .map(|(n, t)| {
                t.map(|t| {
                    if n.fixed || t <= 0.0 {
                        0.0
                    } else {
                        1.0 / t.sqrt()
                    }
                })
            })
            .collect();
        StressProcessor {
            scale,
            couplings,
            limits,
        }
    }

    /// Douglas–Rachford between the polar contact cone and the virtual
    /// motions Aᵀd doing fixed positive work against b. A separating motion
    /// rules out equilibrium. Otherwise the cone reaction grows in the
    /// direction of a supporting force. Check that force on the graph.
    pub(super) fn solve(
        &self,
        forces: &mut [AngLin6],
        loads: &[AngLin6],
        compression: f32,
        max_iter: u32,
        budget: &mut u64,
        resume: Option<Progress>,
    ) -> Result<(bool, Vec<f32>), Progress> {
        let cap = if max_iter > 0 { max_iter } else { 600 };
        let b: Vec<AngLin6> = loads
            .iter()
            .zip(&self.scale)
            .map(|(l, s)| AngLin6 {
                ang: l.ang * -s[1],
                lin: l.lin * -s[0],
            })
            .collect();
        let enough = 1e-2 * 1e-2 * b.iter().map(|v| v.dot(*v)).sum::<f32>();
        let mut y: Vec<_> = forces
            .iter()
            .zip(&self.limits)
            .map(|(f, c)| {
                c.press(AngLin6 {
                    ang: c.untwist(f.ang),
                    lin: if c.lin > 0.0 {
                        f.lin / c.lin
                    } else {
                        Vec3::ZERO
                    },
                })
            })
            .collect();
        let mut z = vec![Balance::default(); forces.len()];
        let mut s = vec![Balance::default(); b.len()];
        let mut d = vec![AngLin6::default(); b.len()];
        self.balance(&mut d, &b, &y, &mut s);
        if d.iter().map(|v| v.dot(*v)).sum::<f32>() <= enough {
            self.write_forces(forces, &y, 1.);
            return Ok((true, Vec::new()));
        }
        let mut work = resume.unwrap_or_else(|| Progress {
            iterate: Vec::new(),
            paid: 0,
            factor: Box::default(),
            taken: 0,
        });
        if !work.factor.advance(self, &mut work.paid, budget) {
            return Err(work);
        }
        let mut scratch = vec![[0.; 6]; b.len()];
        if work.iterate.is_empty() {
            if *budget == 0 {
                return Err(work);
            }
            *budget = budget.saturating_sub(work.factor.cost);
        }
        if work.factor.seed.is_empty() {
            let mut seed = b.clone();
            work.factor.solve(&mut seed, &mut scratch);
            work.factor.norm = self.on_joints(&mut z, &seed, &mut s);
            if work.factor.norm <= 0. || !work.factor.norm.is_finite() {
                return Ok((false, vec![0.; forces.len()]));
            }
            work.factor.seed = seed;
        }
        if work.iterate.is_empty() {
            work.iterate.extend(z.iter().map(|v| v.unpack()));
        }
        let bounds = self.pressure_bounds(loads, compression);
        let (held, scale) = loop {
            if *budget == 0 {
                return Err(work);
            }
            *budget = budget.saturating_sub(work.factor.cost);
            work.taken += 1;
            for ((q, c), u) in y.iter_mut().zip(&self.limits).zip(&work.iterate) {
                *q = c.press(*u);
            }
            let q2 = self.on_nodes(&mut s, y.iter().copied().map(Balance::pack));
            let qb = s
                .iter()
                .zip(&b)
                .map(|(v, t)| v.unpack().dot(*t))
                .sum::<f32>();
            let scale = if q2 > 0. { (qb / q2).max(0.) } else { 0. };
            if s.iter()
                .zip(&b)
                .map(|(v, t)| {
                    let e = t.madd(-scale, v.unpack());
                    e.dot(e)
                })
                .sum::<f32>()
                <= enough
            {
                break (true, scale);
            }
            // Reflect u through the polar cone, then project onto the
            // affine slice by correcting only along (AAᵀ)⁻¹b.
            self.on_nodes(
                &mut s,
                work.iterate
                    .iter()
                    .zip(&y)
                    .map(|(u, q)| Balance::pack(u.madd(-2., *q))),
            );
            for (v, t) in d.iter_mut().zip(&s) {
                *v = t.unpack();
            }
            work.factor.solve(&mut d, &mut scratch);
            let dot = b.iter().zip(&d).map(|(a, v)| a.dot(*v)).sum::<f32>();
            for (v, t) in d.iter_mut().zip(&work.factor.seed) {
                *v = v.madd(1. - dot / work.factor.norm, *t);
            }
            self.on_joints(&mut z, &d, &mut s);
            if work.taken >= cap
                || bounds
                    .as_ref()
                    .is_some_and(|p| self.separates(&b, &d, &z, p))
            {
                break (false, scale);
            }
            for ((u, v), q) in work.iterate.iter_mut().zip(&z).zip(&y) {
                *u = v.unpack().madd(1., *q);
            }
        };
        self.write_forces(forces, &y, scale);
        let owed = if held {
            Vec::new()
        } else {
            z.iter().map(|o| (sq(o.lin) + sq(o.ang)).sqrt()).collect()
        };
        Ok((held, owed))
    }

    fn write_forces(&self, forces: &mut [AngLin6], y: &[AngLin6], scale: f32) {
        for ((f, y), c) in forces.iter_mut().zip(y).zip(&self.couplings) {
            *f = AngLin6 {
                ang: unpack(mul(c.twist, y.ang * scale)),
                lin: y.lin * scale * c.lin,
            }
        }
    }

    /// What the joint forces `y` leave of `b`.
    fn balance(&self, r: &mut [AngLin6], b: &[AngLin6], y: &[AngLin6], s: &mut [Balance]) {
        self.on_nodes(s, y.iter().copied().map(Balance::pack));
        for ((r, b), result) in r.iter_mut().zip(b).zip(s) {
            *r = b.madd(-1.0, result.unpack());
        }
    }

    /// The joint forces' balance on each node. Accumulate squared norms
    /// as we write the vectors, in the same order as a separate dot pass.
    fn on_nodes(&self, out: &mut [Balance], y: impl Iterator<Item = Balance>) -> f32 {
        out.fill(Balance::default());
        for (c, y) in self.couplings.iter().zip(y) {
            let (lin, ang) = (y.lin * c.lin, mul(c.twist, unpack(y.ang)));
            let [a, b] = c.node.map(|n| n as usize);
            let force = swizzles(lin);
            out[a].lin += lin;
            out[a].ang += ang + cross(c.offset[0], force);
            out[b].lin -= lin;
            out[b].ang -= ang + cross(c.offset[1], force);
        }
        let mut norm = 0.0;
        for (o, s) in out.iter_mut().zip(&self.scale) {
            o.lin *= s[0];
            o.ang *= s[1];
            norm += sq(o.ang) + sq(o.lin);
        }
        norm
    }

    /// The transpose of [`Self::on_nodes`].
    fn on_joints(&self, out: &mut [Balance], x: &[AngLin6], scaled: &mut [Balance]) -> f32 {
        for ((v, x), s) in scaled.iter_mut().zip(x).zip(&self.scale) {
            v.ang = pack(x.ang) * s[1];
            v.lin = pack(x.lin) * s[0];
        }
        let mut norm = 0.0;
        for (o, c) in out.iter_mut().zip(&self.couplings) {
            let [a, b] = c.node.map(|n| scaled[n as usize]);
            let ang = mul(c.trans, unpack(a.ang - b.ang));
            let lin = (a.lin - b.lin + cross(swizzles(a.ang), c.offset[0])
                - cross(swizzles(b.ang), c.offset[1]))
                * c.lin;
            *o = Balance { ang, lin };
            norm += sq(ang) + sq(lin);
        }
        norm
    }

    /// At a single anchor equilibrium bounds its reaction by the load
    /// plus every incident joint at crushing pressure and full friction.
    /// Multiple supports may oppose each other without bound.
    fn pressure_bounds(&self, loads: &[AngLin6], compression: f32) -> Option<Vec<f32>> {
        let mut reactions: Vec<_> = loads.iter().map(|l| l.lin.length()).collect();
        let mut anchored = vec![false; loads.len()];
        for (c, l) in self.couplings.iter().zip(&self.limits) {
            let f = l.contact?.to_array()[0];
            let [a, b] = c.node.map(|n| n as usize);
            if self.scale[a][0] == 0. {
                if std::mem::replace(&mut anchored[b], true) {
                    return None;
                }
            } else {
                let force = compression * c.lin * c.lin * (1. + f * f).sqrt();
                reactions[a] += force;
                reactions[b] += force;
            }
        }
        Some(
            self.couplings
                .iter()
                .map(|c| {
                    let [a, b] = c.node.map(|n| n as usize);
                    if self.scale[a][0] == 0. {
                        reactions[b] / c.lin
                    } else {
                        compression * c.lin
                    }
                })
                .collect(),
        )
    }

    /// If Ay=b then b·d=y·(Aᵀd). Maximise the right side separately
    /// at each contact: open it or take maximum pressure, aligning each
    /// sliding and rotational component with its virtual motion.
    fn separates(&self, b: &[AngLin6], d: &[AngLin6], z: &[Balance], bounds: &[f32]) -> bool {
        let work = b.iter().zip(d).map(|(a, v)| a.dot(*v) as f64).sum::<f64>();
        let mut limit = 0.;
        for ((l, v), p) in self.limits.iter().zip(z).zip(bounds) {
            let u = v.unpack();
            let (pull, _, _, parts) = l.parts(u);
            let shear = (parts * l.contact.expect("bounded contact"))
                .to_array()
                .into_iter()
                .sum::<f32>();
            limit += f64::from(*p) * f64::from((shear - pull).max(0.));
            if work <= limit {
                return false;
            }
        }
        work > 1.001 * limit
    }
}

/// A bond's stress, in pascals: `normal` along the bond normal (negative
/// is compression), `bend` the bending moment's stress at the joint's
/// edges (on one edge it adds to `normal`, on the other it takes from it)
/// and `shear` across it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BondStress {
    pub normal: f32,
    pub bend: f32,
    pub shear: f32,
}

/// A bond's stress from its force: `normal` along the bond normal and
/// `shear` over the area, the twist at the section's far corner, and the
/// bending each way over that way's own reach and second moment.
///
/// One that only presses (`contact`) opens where it would pull, and bears
/// on what stays shut: its `bend` is what that adds to its pressed edge.
pub fn bond_stress(force: AngLin6, bond: &SolverBond) -> BondStress {
    let s = &bond.section;
    if s.area <= 0.0 {
        return BondStress::default();
    }
    let normal = force.lin.dot(s.normal);
    let [twist, along, across] = s.parts(force.ang).map(f32::abs);
    let over = |a: f32, b: f32| if b > 0.0 { a / b } else { 0.0 };
    let [i, k] = s.inertia;
    let corner = (s.reach[0] * s.reach[0] + s.reach[1] * s.reach[1]).sqrt();
    let edge = [over(along * s.reach[0], i), over(across * s.reach[1], k)];
    let pressure = (-normal / s.area).max(0.0);
    let bend = if bond.contact.is_none() {
        edge[0] + edge[1]
    } else {
        // Shut all over, its edge bears 1 + b/p of its mean pressure p; from
        // b = p it opens, and what is left bears more until, bearing at its
        // very edge (b = p·most), it is nothing.
        let peak = |axis: usize| {
            let (b, most) = (
                over(edge[axis], pressure),
                over(s.reach[axis] * s.reach[axis] * s.area, s.inertia[axis]),
            );
            if b <= 1.0 {
                1.0 + b
            } else {
                2.0 * (most - 1.0).max(0.0) / (most - b).max((1.0 - EDGE) * most)
            }
        };
        pressure * (peak(0) * peak(1) - 1.0)
    };
    BondStress {
        normal: normal / s.area,
        bend,
        shear: (force.lin.length_squared() - normal * normal)
            .max(0.0)
            .sqrt()
            / s.area
            + over(twist * corner, i + k),
    }
}

/// The limits of a material, in pascals (`ExtStressSolverSettings`): below
/// the elastic limit a bond holds; between it and the fatal limit it takes
/// damage in proportion; past the fatal limit it breaks at once.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StressLimits {
    pub compression_elastic: f32,
    pub compression_fatal: f32,
    pub tension_elastic: f32,
    pub tension_fatal: f32,
    pub shear_elastic: f32,
    pub shear_fatal: f32,
    /// Mohr–Coulomb friction: the shear a bond holds grows by this much
    /// per pascal of compression across it (tan of the friction angle), so
    /// a joint pressed by what stands on it holds where an unloaded one
    /// slips (masonry's bed joints against its head joints). 0 is none,
    /// Blast's limits as they are.
    pub friction: f32,
}

impl StressLimits {
    /// og.Destructible.strength's limits: `strength` in shear and that times
    /// `tension` (og.Destructible.tension, a fraction) in tension,
    /// thirty times it in compression (masonry's and concrete's ratio at a
    /// game's low strengths: a pier that stands on its weight is not
    /// crushed by it), each fatal at twice its elastic
    /// limit, and `friction` (Mohr–Coulomb); strength 0 none (the solver
    /// breaks nothing).
    pub fn from_strength(strength: f32, friction: f32, tension: f32) -> StressLimits {
        if strength <= 0.0 {
            let inf = f32::INFINITY;
            return StressLimits {
                compression_elastic: inf,
                compression_fatal: inf,
                tension_elastic: inf,
                tension_fatal: inf,
                shear_elastic: inf,
                shear_fatal: inf,
                friction: 0.0,
            };
        }
        StressLimits {
            compression_elastic: strength * 30.0,
            compression_fatal: strength * 60.0,
            tension_elastic: strength * tension,
            tension_fatal: strength * tension * 2.0,
            shear_elastic: strength,
            shear_fatal: strength * 2.0,
            friction: friction.max(0.0),
        }
    }

    /// Whether its joints hold next to nothing pulled apart (a tenth of what
    /// they hold in shear): masonry, which stands by its weight (Heyman).
    pub fn masonry(&self) -> bool {
        self.shear_elastic.is_finite() && self.tension_elastic <= 0.1 * self.shear_elastic
    }

    /// The share of a bond's health a stress takes in one evaluation
    /// (`ExtStressSolverImpl::generateFractureCommand`'s multiplier).
    ///
    /// Blast adds the bending to the normal stress in its own sign, so a
    /// joint in compression only ever sees more compression; here each edge
    /// is judged, `normal` plus and minus `bend`. Friction holds by the
    /// compression of the whole joint.
    pub fn damage(&self, s: BondStress) -> f32 {
        let excess = |s: f32, e: f32, f: f32| {
            if s > e {
                let d = f - e;
                (s - e) / if d > 0.0 { d } else { 1.0 }
            } else {
                0.0
            }
        };
        let compression = (s.bend - s.normal).max(0.0);
        let tension = (s.normal + s.bend).max(0.0);
        let mut m = 0.0;
        if compression > self.compression_elastic {
            m += excess(
                compression,
                self.compression_elastic,
                self.compression_fatal,
            );
        }
        // Masonry's joints open and bear on: they do not break by it.
        if !self.masonry() && tension > self.tension_elastic {
            m += excess(tension, self.tension_elastic, self.tension_fatal);
        }
        // Compression across the bond holds it against shear (Coulomb).
        let held = self.friction * (-s.normal).max(0.0);
        m + excess(s.shear, self.shear_elastic + held, self.shear_fatal + held)
    }
}
