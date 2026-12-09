//! Tactical spatial queries (EQS ring/grid point generators & scorers) and
//! combat attack-ticket coordination (`TicketPool`).

use og_core::Result;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::glam::Vec3;
use og_core::math::{cos, sin};
use std::collections::BTreeMap;

/// Candidate spatial point generator for EQS queries.
#[derive(Clone, Debug, PartialEq)]
pub enum EqsGenerator {
    /// Concentric rings around `origin` on the XZ plane.
    Ring {
        inner_radius: f32,
        outer_radius: f32,
        rings: u32,
        points_per_ring: u32,
    },
    /// Square grid around `origin` on the XZ plane.
    Grid { half_extent: f32, spacing: f32 },
}

/// Deterministic EQS query specification.
#[derive(Clone, Debug, PartialEq)]
pub struct EqsQuery {
    pub origin: Vec3,
    pub target: Vec3,
    pub target_forward: Vec3,
    pub generator: EqsGenerator,
    /// Preferred distance from `target` (scored linearly down with error).
    pub ideal_distance: f32,
    pub distance_weight: f32,
    /// Weight for dot product between `(point - target).normalize()` and `target_forward`
    /// (`> 0` prefers in front, `< 0` prefers flanking/behind).
    pub facing_weight: f32,
    /// Require clear line-of-sight (`los_fn` returns true) when `require_los` is true.
    pub require_los: bool,
    /// Require point to be on navmesh (`nav_fn` returns `Some(snapped)`) when `require_nav` is true.
    pub require_nav: bool,
    /// Maximum scored points returned (`0` = all passing points).
    pub limit: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqsPoint {
    pub position: Vec3,
    pub score: f32,
    pub distance: f32,
    pub visible: bool,
}

/// Evaluates an EQS query deterministically using pluggable nav-snap and LOS tests.
pub fn run_eqs(
    q: &EqsQuery,
    mut nav_snap: impl FnMut(Vec3) -> Option<Vec3>,
    mut los: impl FnMut(Vec3, Vec3) -> bool,
) -> Vec<EqsPoint> {
    let mut raw = Vec::new();
    match q.generator {
        EqsGenerator::Ring {
            inner_radius,
            outer_radius,
            rings,
            points_per_ring,
        } => {
            let rings = rings.clamp(1, 16);
            let ppr = points_per_ring.clamp(1, 64);
            let r0 = inner_radius.max(0.0);
            let r1 = outer_radius.max(r0);
            for ri in 0..rings {
                let t = if rings == 1 {
                    1.0
                } else {
                    ri as f32 / (rings - 1) as f32
                };
                let rad = r0 + (r1 - r0) * t;
                for pi in 0..ppr {
                    let angle = (pi as f32 / ppr as f32) * core::f32::consts::TAU;
                    raw.push(Vec3::new(
                        q.origin.x + cos(angle) * rad,
                        q.origin.y,
                        q.origin.z + sin(angle) * rad,
                    ));
                }
            }
        }
        EqsGenerator::Grid {
            half_extent,
            spacing,
        } => {
            let step = spacing.max(0.25);
            let half = half_extent.max(0.0);
            let n = ((half / step).floor() as i32).clamp(0, 16);
            for gx in -n..=n {
                for gz in -n..=n {
                    raw.push(Vec3::new(
                        q.origin.x + gx as f32 * step,
                        q.origin.y,
                        q.origin.z + gz as f32 * step,
                    ));
                }
            }
        }
    }

    let fwd = if q.target_forward.length_squared() > 1e-8 {
        q.target_forward.normalize()
    } else {
        Vec3::Z
    };

    let mut scored = Vec::with_capacity(raw.len());
    for pt in raw {
        let pos = if q.require_nav {
            let Some(snapped) = nav_snap(pt) else {
                continue;
            };
            snapped
        } else {
            pt
        };
        let visible = if q.require_los {
            los(pos, q.target)
        } else {
            true
        };
        if q.require_los && !visible {
            continue;
        }
        let delta = pos - q.target;
        let dist = delta.length();
        let dir = if dist > 1e-6 {
            delta / dist
        } else {
            Vec3::ZERO
        };
        let dist_score = -((dist - q.ideal_distance).abs()) * q.distance_weight;
        let facing_score = dir.dot(fwd) * q.facing_weight;
        scored.push(EqsPoint {
            position: pos,
            score: dist_score + facing_score,
            distance: dist,
            visible,
        });
    }

    // Highest score first; deterministic tie-break by distance then coordinates.
    scored.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.distance.total_cmp(&b.distance))
            .then_with(|| a.position.x.total_cmp(&b.position.x))
            .then_with(|| a.position.z.total_cmp(&b.position.z))
    });
    if q.limit > 0 && scored.len() > q.limit as usize {
        scored.truncate(q.limit as usize);
    }
    scored
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ticket {
    pub attacker: u64,
    pub weight: u32,
    pub remaining_ticks: u32,
}

/// Per-target concurrent attack-ticket coordinator (prevents enemy dogpiling).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TicketPool {
    /// target entity -> (budget, active tickets in deterministic attacker order)
    by_target: BTreeMap<u64, (u32, Vec<Ticket>)>,
}

impl TicketPool {
    /// Requests a ticket of `weight` against `target` (default `budget` if none set yet).
    /// Returns true if granted (or refreshed for an already-holding attacker).
    pub fn request(
        &mut self,
        target: u64,
        attacker: u64,
        budget: u32,
        weight: u32,
        ttl_ticks: u32,
    ) -> bool {
        if target == 0 || attacker == 0 || weight == 0 {
            return false;
        }
        let entry = self
            .by_target
            .entry(target)
            .or_insert_with(|| (budget.max(1), Vec::new()));
        if budget > 0 {
            entry.0 = budget;
        }
        let used: u32 = entry
            .1
            .iter()
            .filter(|t| t.attacker != attacker)
            .map(|t| t.weight)
            .sum();
        if used.saturating_add(weight) > entry.0 {
            return false;
        }
        if let Some(existing) = entry.1.iter_mut().find(|t| t.attacker == attacker) {
            existing.weight = weight;
            existing.remaining_ticks = ttl_ticks;
        } else {
            entry.1.push(Ticket {
                attacker,
                weight,
                remaining_ticks: ttl_ticks,
            });
            entry.1.sort_by_key(|t| t.attacker);
        }
        true
    }

    /// Releases `attacker`'s ticket on `target` (or on ALL targets when `target == 0`).
    pub fn release(&mut self, target: u64, attacker: u64) -> bool {
        let mut released = false;
        if target != 0 {
            if let Some((_, list)) = self.by_target.get_mut(&target) {
                let before = list.len();
                list.retain(|t| t.attacker != attacker);
                released = list.len() != before;
                if list.is_empty() {
                    self.by_target.remove(&target);
                }
            }
            return released;
        }
        self.by_target.retain(|_, (_, list)| {
            let before = list.len();
            list.retain(|t| t.attacker != attacker);
            if list.len() != before {
                released = true;
            }
            !list.is_empty()
        });
        released
    }

    pub fn tick(&mut self) {
        self.by_target.retain(|_, (_, list)| {
            list.retain_mut(|t| {
                if t.remaining_ticks == 0 {
                    return true;
                }
                t.remaining_ticks -= 1;
                t.remaining_ticks > 0
            });
            !list.is_empty()
        });
    }

    pub fn is_empty(&self) -> bool {
        self.by_target.is_empty()
    }

    pub fn encode(&self, w: &mut ByteWriter<'_>) {
        w.u32(self.by_target.len() as u32);
        for (&target, (budget, list)) in &self.by_target {
            w.u64(target);
            w.u32(*budget);
            w.u32(list.len() as u32);
            for t in list {
                w.u64(t.attacker);
                w.u32(t.weight);
                w.u32(t.remaining_ticks);
            }
        }
    }

    pub fn decode(r: &mut ByteReader<'_>) -> Result<Self> {
        let mut by_target = BTreeMap::new();
        for _ in 0..r.u32()? {
            let target = r.u64()?;
            let budget = r.u32()?;
            let n = r.u32()?;
            let mut list = Vec::with_capacity(n.min(64) as usize);
            for _ in 0..n {
                list.push(Ticket {
                    attacker: r.u64()?,
                    weight: r.u32()?,
                    remaining_ticks: r.u32()?,
                });
            }
            if !list.is_empty() {
                by_target.insert(target, (budget, list));
            }
        }
        Ok(Self { by_target })
    }
}
