//! What is around a point: every given entity within a range and a cone,
//! with its distance, its angle off a forward direction and whether it is
//! in sight, nearest first. Facts only: which one a game picks is its own
//! rule.

use og_core::glam::Vec3;
use og_core::math;

/// One entity in range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub entity: u64,
    pub distance: f32,
    /// Radians between the forward direction and the direction to it (0
    /// to π); 0 for one at the point itself.
    pub angle: f32,
    /// Whether nothing stands between (true when sight was not asked).
    pub visible: bool,
}

/// Where to look from and how far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    pub from: Vec3,
    /// A unit direction.
    pub forward: Vec3,
    /// How far; 0 finds nothing.
    pub range: f32,
    /// The cone's half angle in radians; 0 (or π and more) takes every
    /// direction.
    pub cone: f32,
}

/// The entities of `points` within `around`, nearest first (equal
/// distances in entity order). `sight` answers whether one at a point is
/// in sight; `None` takes every one as visible.
pub fn candidates(
    around: &Around,
    points: &[(u64, Vec3)],
    sight: Option<&dyn Fn(u64, Vec3) -> bool>,
) -> Vec<Candidate> {
    candidates_limited(around, points, sight, 0)
}

/// `O(N log N)` candidate selection with optional `limit` (`0` = unlimited).
/// Carries world positions directly in the sort tuple (zero `O(N^2)` lookup)
/// and stops issuing `sight` rays as soon as `limit` visible candidates are found.
pub fn candidates_limited(
    around: &Around,
    points: &[(u64, Vec3)],
    sight: Option<&dyn Fn(u64, Vec3) -> bool>,
    limit: u32,
) -> Vec<Candidate> {
    if around.range <= 0.0 || !around.range.is_finite() {
        return Vec::new();
    }
    let range_sq = around.range * around.range;
    let cone = around.cone > 0.0 && around.cone < std::f32::consts::PI;
    let mut ranked: Vec<(f32, u64, f32, Vec3)> = points
        .iter()
        .filter_map(|&(entity, at)| {
            let to = at - around.from;
            let dist_sq = to.length_squared();
            if dist_sq.is_nan() || dist_sq > range_sq {
                return None;
            }
            let distance = dist_sq.sqrt();
            let angle = if distance > 0.0 {
                math::acos((to.dot(around.forward) / distance).clamp(-1.0, 1.0))
            } else {
                0.0
            };
            if cone && angle > around.cone {
                return None;
            }
            Some((dist_sq, entity, angle, at))
        })
        .collect();
    ranked.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let cap = if limit == 0 {
        ranked.len()
    } else {
        (limit as usize).min(ranked.len())
    };
    let mut out = Vec::with_capacity(cap);
    let mut visible_count = 0usize;
    for (dist_sq, entity, angle, at) in ranked {
        let visible = match sight {
            Some(f) => f(entity, at),
            None => true,
        };
        if limit > 0 {
            if visible {
                out.push(Candidate {
                    entity,
                    distance: dist_sq.sqrt(),
                    angle,
                    visible: true,
                });
                visible_count += 1;
                if visible_count >= limit as usize {
                    break;
                }
            }
        } else {
            out.push(Candidate {
                entity,
                distance: dist_sq.sqrt(),
                angle,
                visible,
            });
        }
    }
    out
}
