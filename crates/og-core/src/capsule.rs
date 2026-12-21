//! Capsules what hangs on a body (og.Garment, og.groom) is kept out of:
//! nearest surface, and contact along a motion.

use crate::math::{closest_on_segment, segment_t};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// A tapered capsule: its radius goes from `a`'s to `b`'s. Equal ends give a
/// sphere, two radii of 0 nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Capsule {
    pub a: Vec3,
    pub b: Vec3,
    pub radius_a: f32,
    pub radius_b: f32,
}

impl Capsule {
    /// How far `p` is outside the capsule grown by `padding` (negative
    /// inside), the way out, and how far along the axis its nearest sphere
    /// lies.
    pub fn surface(&self, p: Vec3, padding: f32) -> (f32, Vec3, f32) {
        let axis = self.b - self.a;
        let length = axis.length();
        let (ra, rb) = (self.radius_a.max(0.0), self.radius_b.max(0.0));
        if ra.max(rb) == 0.0 {
            return (f32::INFINITY, Vec3::ZERO, 0.);
        }
        let along = if length > 1e-9 {
            axis / length
        } else {
            Vec3::Y
        };
        let d = p - self.a;
        let u = d.dot(along);
        let dr = rb - ra;
        let t = if length <= dr.abs() {
            if rb > ra { 1.0 } else { 0.0 }
        } else {
            let lean = if dr == 0.0 {
                0.0
            } else {
                dr * (d - along * u).length() / (length * length - dr * dr).sqrt()
            };
            ((u + lean) / length).clamp(0.0, 1.0)
        };
        let center = self.a + axis * t;
        let radius = ra + dr * t + padding;
        let delta = p - center;
        let len = delta.length();
        let normal = if len > 1e-9 {
            delta / len
        } else {
            along
                .cross(if along.x.abs() < along.y.abs() {
                    Vec3::X
                } else {
                    Vec3::Y
                })
                .normalize_or_zero()
        };
        (len - radius, normal, t)
    }

    pub fn interpolate(self, end: Self, t: f32) -> Self {
        Self {
            a: self.a.lerp(end.a, t),
            b: self.b.lerp(end.b, t),
            radius_a: self.radius_a + t * (end.radius_a - self.radius_a),
            radius_b: self.radius_b + t * (end.radius_b - self.radius_b),
        }
    }

    /// Where a point that went `from`–`to` while the capsule went to `end`
    /// ends up if it met it on the way, and the way out. The first contact
    /// plane goes on with the capsule, so the point keeps its slip along it.
    // Advances by the gap over an upper bound on the closing speed.
    pub fn sweep(self, end: Self, from: Vec3, to: Vec3, padding: f32) -> Option<(Vec3, Vec3)> {
        let travel = to - from;
        let speed = ((end.a - self.a - travel).length() + (end.radius_a - self.radius_a).abs())
            .max((end.b - self.b - travel).length() + (end.radius_b - self.radius_b).abs());
        if speed < 1e-6 {
            return None;
        }
        let mut t = 0.;
        for _ in 0..16 {
            let (gap, normal, u) = self.interpolate(end, t).surface(from.lerp(to, t), padding);
            if gap <= 1e-6 {
                let radius = end.radius_a + u * (end.radius_b - end.radius_a) + padding;
                let depth = radius - (to - end.a.lerp(end.b, u)).dot(normal);
                return (depth > 0.).then_some((to + normal * depth, normal));
            }
            t += gap / speed;
            if t >= 1. {
                break;
            }
        }
        None
    }

    /// Where an edge whose ends went `from`–`to` meets the capsule on its way
    /// to `end`: how far along the edge, the way out there and how far that
    /// point still has to go.
    pub fn sweep_edge(
        self,
        end: Self,
        from: [Vec3; 2],
        to: [Vec3; 2],
        padding: f32,
    ) -> Option<(f32, Vec3, f32)> {
        let speed = |i: usize| {
            let travel = to[i] - from[i];
            ((end.a - self.a - travel).length() + (end.radius_a - self.radius_a).abs())
                .max((end.b - self.b - travel).length() + (end.radius_b - self.radius_b).abs())
        };
        let speed = speed(0).max(speed(1));
        let mut t = 0.0;
        for i in 1..=16 {
            let capsule = self.interpolate(end, t);
            let edge = [from[0].lerp(to[0], t), from[1].lerp(to[1], t)];
            let s = nearest_on_edge(edge, [capsule.a, capsule.b]);
            let (gap, normal, u) = capsule.surface(edge[0].lerp(edge[1], s), padding);
            // Still short of it after the last step is as good as touching.
            if gap <= 1e-6 || i == 16 {
                let radius = end.radius_a + u * (end.radius_b - end.radius_a) + padding;
                let depth = radius - (to[0].lerp(to[1], s) - end.a.lerp(end.b, u)).dot(normal);
                return (depth > 1e-6).then_some((s, normal, depth));
            }
            t += gap / speed.max(1e-9);
            if t >= 1.0 {
                break;
            }
        }
        None
    }
}

/// How far along `edge` its point nearest the segment `other` lies.
fn nearest_on_edge(edge: [Vec3; 2], other: [Vec3; 2]) -> f32 {
    let (u, v, w) = (edge[1] - edge[0], other[1] - other[0], edge[0] - other[0]);
    let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
    let across = uu * vv - uv * uv;
    let s = if across > 1e-6 * uu * vv {
        ((uv * v.dot(w) - vv * u.dot(w)) / across).clamp(0.0, 1.0)
    } else {
        0.5
    };
    // The nearest point may lie past an end of `other`.
    let on = closest_on_segment(edge[0] + u * s, other[0], other[1]);
    segment_t(on, edge[0], edge[1])
}
