//! The guides' motion: Verlet steps at 120 Hz or finer with pinned roots,
//! then sweeps of length, shape, contact and self-contact constraints. The
//! same inputs give the same guides on every host; the solver never sees
//! the camera.

use super::grow::{GroomStyle, Root, perpendicular};
use super::strands::{GroomCapsule, StrandCoat};
use glam::{IVec3, Vec3};
use std::sync::Arc;

/// Constraint sweeps a substep; the last one only restores lengths.
const SWEEPS: usize = 6;

/// A coat: its guides, simulated by [`Groom::step`], and the strands
/// around them ([`Groom::coat`]).
#[derive(Clone, Debug)]
pub struct Groom {
    coat: Arc<StrandCoat>,
    roots: Vec<Root>,
    /// Rest edges in their guide's root frame, and as the scalp turns them.
    edges: Vec<Vec3>,
    rest: Vec<Vec3>,
    lengths: Vec<f32>,
    surface: Vec<Vec3>,
    guides: Vec<Vec3>,
    previous: Vec<Vec3>,
    stiffness: f32,
    drag: f32,
    separation: Option<Separation>,
    capsules: Vec<GroomCapsule>,
    last_dt: f32,
}

/// What moves a coat through one [`Groom::step`], in the scalp's space.
#[derive(Clone, Debug)]
pub struct GroomForces {
    pub gravity: Vec3,
    pub wind: Vec3,
    pub capsules: Vec<GroomCapsule>,
}

impl Groom {
    pub(super) fn at_rest(
        coat: StrandCoat,
        roots: Vec<Root>,
        edges: Vec<Vec3>,
        surface: Vec<Vec3>,
        style: &GroomStyle,
    ) -> Result<Groom, String> {
        let nodes = roots.len() * (coat.segments as usize + 1);
        let mut groom = Groom {
            rest: edges.clone(),
            lengths: edges.iter().map(|e| e.length()).collect(),
            guides: vec![Vec3::ZERO; nodes],
            previous: vec![Vec3::ZERO; nodes],
            separation: (style.separation > 0.0)
                .then(|| Separation::new(nodes, coat.segments as usize + 1, style.separation)),
            coat: Arc::new(coat),
            roots,
            edges,
            surface,
            stiffness: style.stiffness,
            drag: style.drag,
            capsules: Vec::new(),
            last_dt: 0.0,
        };
        groom.reset(None)?;
        Ok(groom)
    }

    pub fn coat(&self) -> &Arc<StrandCoat> {
        &self.coat
    }

    /// The guides' points from root to tip, `segments + 1` a guide.
    pub fn guides(&self) -> &[Vec3] {
        &self.guides
    }

    /// The scalp's vertices as last given.
    pub fn surface(&self) -> &[Vec3] {
        &self.surface
    }

    pub fn capsules(&self) -> &[GroomCapsule] {
        &self.capsules
    }

    /// Moves the scalp and turns the rest edges with it. Changes nothing
    /// where it refuses.
    fn bind(&mut self, surface: &[Vec3]) -> Result<(), String> {
        if surface.len() != self.surface.len() || !surface.iter().all(|p| p.is_finite()) {
            return Err(format!(
                "positions needs the scalp's {} vertices, all finite",
                self.surface.len()
            ));
        }
        let frames: Vec<_> = self.roots.iter().map(|r| r.frame(surface)).collect();
        if frames.iter().any(|f| f[2] == Vec3::ZERO) {
            return Err("a guide's root triangle has collapsed".into());
        }
        self.surface.copy_from_slice(surface);
        let segments = self.coat.segments as usize;
        for (i, (rest, e)) in self.rest.iter_mut().zip(&self.edges).enumerate() {
            let [x, y, z] = frames[i / segments];
            *rest = x * e.x + y * e.y + z * e.z;
        }
        Ok(())
    }

    /// Returns to the rest pose on `surface` (`None`: where it is), at rest.
    pub fn reset(&mut self, surface: Option<&[Vec3]>) -> Result<(), String> {
        let here = self.surface.clone();
        self.bind(surface.unwrap_or(&here))?;
        let segments = self.coat.segments as usize;
        for (g, root) in self.roots.iter().enumerate() {
            let guide = &mut self.guides[g * (segments + 1)..][..segments + 1];
            guide[0] = root.position(&self.surface);
            for j in 0..segments {
                guide[j + 1] = guide[j] + self.rest[g * segments + j];
            }
        }
        self.previous.copy_from_slice(&self.guides);
        self.last_dt = 0.0;
        self.capsules.clear();
        Ok(())
    }

    /// Advances the guides by `dt` seconds, on `surface` where it moved.
    pub fn step(
        &mut self,
        dt: f32,
        surface: Option<&[Vec3]>,
        forces: GroomForces,
    ) -> Result<(), String> {
        let GroomForces {
            gravity,
            wind,
            capsules,
        } = forces;
        if !(dt > 0.0 && dt <= 0.1) || !gravity.is_finite() || !wind.is_finite() {
            return Err("dt must lie in (0, 0.1], gravity and wind be finite".into());
        }
        if capsules.iter().any(|c| {
            !c.a.is_finite() || !c.b.is_finite() || !(c.radius >= 0.0 && c.radius.is_finite())
        }) {
            return Err("a capsule needs finite ends and a radius of at least 0".into());
        }
        if let Some(surface) = surface {
            self.bind(surface)?;
        }
        self.capsules = capsules;
        let steps = (dt * 120.0).ceil();
        let h = dt / steps;
        let damping = 1.0 / (1.0 + self.drag * h);
        let push = (gravity + wind * self.drag) * (h * h * damping);
        for tick in 0..steps as u32 {
            let keep = damping
                * if self.last_dt > 0.0 {
                    h / self.last_dt
                } else {
                    1.0
                };
            self.last_dt = h;
            self.advance(keep, push, 1.0 / (steps - tick as f32));
            if let Some(s) = &mut self.separation {
                s.gather(&self.guides);
            }
            for sweep in 0..SWEEPS {
                let last = sweep + 1 == SWEEPS;
                // Alternate with length projection: a push along the strand
                // would otherwise be undone before it could part the locks.
                if !last && let Some(s) = &self.separation {
                    s.apply(&mut self.guides);
                }
                self.sweep(last);
            }
        }
        Ok(())
    }

    /// One Verlet step; the roots go `share` of the way to the scalp.
    fn advance(&mut self, keep: f32, push: Vec3, share: f32) {
        let stride = self.coat.segments as usize + 1;
        let guides = self.guides.chunks_exact_mut(stride);
        let previous = self.previous.chunks_exact_mut(stride);
        for ((guide, before), root) in guides.zip(previous).zip(&self.roots) {
            guide[0] = guide[0].lerp(root.position(&self.surface), share);
            for (p, q) in guide.iter_mut().zip(before).skip(1) {
                let now = *p;
                *p = now + (now - *q) * keep + push;
                *q = now;
            }
        }
    }

    /// One pass from every root to its tip.
    fn sweep(&mut self, last: bool) {
        let segments = self.coat.segments as usize;
        let clearance = 0.5 * self.coat.width;
        let guides = self.guides.chunks_exact_mut(segments + 1);
        let previous = self.previous.chunks_exact_mut(segments + 1);
        let rest = self.rest.chunks_exact(segments);
        let lengths = self.lengths.chunks_exact(segments);
        for (((guide, before), rest), lengths) in guides.zip(previous).zip(rest).zip(lengths) {
            for j in 1..=segments {
                let (a, b) = (guide[j - 1], guide[j]);
                let rest = rest[j - 1];
                // Groom attraction falls off toward the free end. The last
                // sweep propagates exact lengths outward from the pinned root.
                let bend = if last {
                    0.0
                } else {
                    self.stiffness * if j == 1 { 1.0 } else { 0.16 / j as f32 }
                };
                let edge = (b - a).lerp(rest, bend);
                let length = edge.length();
                let edge = if length > 0.0 {
                    edge * (lengths[j - 1] / length)
                } else {
                    rest
                };
                let alone = j == 1 || last;
                let shift = (a + edge - b) * if alone { 1.0 } else { 0.5 };
                if !alone {
                    guide[j - 1] = a - shift;
                }
                // Final length cleanup moves only the child. Transport its
                // history too, or this one-sided correction pumps energy
                // into the free end of a long chain even in still air.
                if last {
                    before[j] += shift;
                }
                guide[j] = outside(b + shift, &self.capsules, clearance);
            }
        }
    }
}

/// `p` moved out of the capsules it is in.
pub(super) fn outside(mut p: Vec3, capsules: &[GroomCapsule], clearance: f32) -> Vec3 {
    for c in capsules {
        let axis = c.b - c.a;
        let square = axis.length_squared();
        let t = if square > 0.0 {
            ((p - c.a).dot(axis) / square).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let centre = c.a + axis * t;
        let (delta, reach) = (p - centre, c.radius + clearance);
        let d = delta.length();
        if d < reach {
            let n = if d > 0.0 {
                delta / d
            } else if square > 0.0 {
                perpendicular(axis.normalize())
            } else {
                Vec3::Y
            };
            p = centre + n * reach;
        }
    }
    p
}

/// Keeps the moving nodes of different guides `gap` apart. `gather` lists
/// the pairs within twice that once a substep, through a hashed grid;
/// `apply` then relaxes the list between the length sweeps, whose
/// corrections are smaller than the spare gap. Adjacent segments of the same
/// guide belong together; only different locks repel one another.
#[derive(Clone, Debug)]
struct Separation {
    stride: usize,
    gap: f32,
    /// The last node entered in each bucket, the one entered before each
    /// node, and each node's cell.
    head: Vec<u32>,
    next: Vec<u32>,
    cell: Vec<IVec3>,
    pairs: Vec<[u32; 2]>,
}

const NONE: u32 = u32::MAX;

impl Separation {
    fn new(nodes: usize, stride: usize, gap: f32) -> Self {
        Separation {
            stride,
            gap,
            head: vec![NONE; (2 * nodes).next_power_of_two()],
            next: vec![NONE; nodes],
            cell: vec![IVec3::ZERO; nodes],
            pairs: Vec::new(),
        }
    }

    fn bucket(&self, c: IVec3) -> usize {
        let h = c.x.wrapping_mul(73_856_093)
            ^ c.y.wrapping_mul(19_349_663)
            ^ c.z.wrapping_mul(83_492_791);
        let h = h as u32;
        (h ^ (h >> 15)) as usize & (self.head.len() - 1)
    }

    fn gather(&mut self, p: &[Vec3]) {
        let reach = 2.0 * self.gap;
        self.head.fill(NONE);
        self.pairs.clear();
        for base in (0..p.len()).step_by(self.stride) {
            // A guide's nodes enter the grid after all of them have looked.
            for i in base + 1..base + self.stride {
                let c = (p[i] / reach).floor().as_ivec3();
                self.cell[i] = c;
                for x in -1..=1 {
                    for y in -1..=1 {
                        for z in -1..=1 {
                            let near = c.wrapping_add(IVec3::new(x, y, z));
                            let mut j = self.head[self.bucket(near)];
                            while j != NONE {
                                if self.cell[j as usize] == near
                                    && p[i].distance_squared(p[j as usize]) < reach * reach
                                {
                                    self.pairs.push([i as u32, j]);
                                }
                                j = self.next[j as usize];
                            }
                        }
                    }
                }
            }
            for i in base + 1..base + self.stride {
                let bucket = self.bucket(self.cell[i]);
                self.next[i] = std::mem::replace(&mut self.head[bucket], i as u32);
            }
        }
    }

    fn apply(&self, p: &mut [Vec3]) {
        for &[i, j] in &self.pairs {
            let delta = p[i as usize] - p[j as usize];
            let square = delta.length_squared();
            if square >= self.gap * self.gap {
                continue;
            }
            let d = square.sqrt();
            let away = if d > 0.0 { delta / d } else { Vec3::Y };
            let push = away * (0.5 * (self.gap - d));
            p[i as usize] += push;
            p[j as usize] -= push;
        }
    }
}
