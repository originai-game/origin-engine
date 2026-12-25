//! World-space socket poses at simulation ticks. A frame may substitute its
//! interpolated head, but never writes back to the history.
use super::{Playing, VfxDrawKind};
use glam::Vec3;
use og_core::IdMap;
use og_render::{Ribbon, RibbonPoint, TrailStyle};
use std::collections::VecDeque;

#[derive(Clone, Copy)]
pub(super) enum Edge {
    Camera,
    Axis(Vec3),
    Socket(Vec3),
    /// Lies on what is this far under it.
    Ground(f32),
    Missing,
}

impl Edge {
    pub(super) fn span(self, tip: Vec3) -> Option<Vec3> {
        let span = match self {
            Self::Camera | Self::Missing | Self::Ground(_) => return None,
            Self::Axis(axis) => axis,
            Self::Socket(end) => end - tip,
        };
        (span.length_squared() > 1e-12).then_some(span)
    }
}

#[derive(Clone, Copy)]
struct Pose {
    tick: u64,
    tip: Vec3,
    /// Across the strip; out of the ground, for one that lies on it.
    axis: Vec3,
    /// It left the ground, or jumped, on the way here.
    broken: bool,
}

/// How far a strip on the ground lies over it (m).
const LIFT: f32 = 0.015;

#[derive(Clone, Default)]
struct Sweep {
    poses: VecDeque<Pose>,
    /// On the ground at its last tick.
    down: bool,
    #[cfg(not(feature = "publish"))]
    source: Source,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Default)]
struct Source {
    entity: u64,
    element: usize,
    start: u64,
    sockets: bool,
    sampling: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Sweeps(IdMap<u64, Sweep>);

impl Sweeps {
    /// `ground` finds what is under a point, no further down than it says, that
    /// is not the effect's own: where, and out of it.
    pub(super) fn record(
        &mut self,
        playing: &[Playing<'_>],
        rate: f32,
        mut ground: impl FnMut(&Playing<'_>, Vec3, f32) -> Option<(Vec3, Vec3)>,
    ) {
        let mut live = IdMap::new();
        for p in playing.iter().filter(|p| {
            !matches!(p.edge, Edge::Camera | Edge::Missing) || !p.anchored_edges.is_empty()
        }) {
            for d in &p.draws {
                let VfxDrawKind::Trail {
                    position,
                    lifetime,
                    sampling,
                    width,
                    ..
                } = d.kind
                else {
                    continue;
                };
                let edge = p.anchored_edges.get(&d.element).copied().unwrap_or(p.edge);
                let Sweep {
                    mut poses, down, ..
                } = self.0.remove(&d.id).unwrap_or_default();
                let mut landed = false;
                let (tip, axis) = if let Edge::Ground(reach) = edge {
                    let found = sampling.then(|| ground(p, position, reach)).flatten();
                    landed = found.is_some();
                    found.map_or((position, Vec3::ZERO), |(at, up)| (at + up * LIFT, up))
                } else {
                    let Some(axis) = edge.span(position) else {
                        continue;
                    };
                    (position, axis)
                };
                let on_ground = matches!(edge, Edge::Ground(_));
                let mut pose = Pose {
                    tick: p.clock,
                    tip,
                    axis,
                    broken: on_ground && !down,
                };
                let span = (lifetime * rate).ceil() as u64;
                poses
                    .retain(|q| q.tick >= p.start && q.tick <= p.clock && p.clock - q.tick <= span);
                if on_ground {
                    if landed && poses.back().is_none_or(|q| q.tick < p.clock) {
                        let step = poses.back().map(|q| q.tip.distance(tip));
                        pose.broken |= step.is_none_or(|s| s > 2.0 * width[0].max(1.0));
                        // One that stands still draws no further.
                        if pose.broken || step.is_some_and(|s| s >= (width[0] * 0.5).max(0.02)) {
                            poses.push_back(pose);
                        }
                        if poses.len() > og_render::MAX_TRAIL_POINTS as usize {
                            poses.pop_front();
                        }
                    }
                } else if sampling && poses.back().is_none_or(|q| q.tick < p.clock) {
                    if poses
                        .back()
                        .is_some_and(|q| q.discontinuous(pose, width[0]))
                    {
                        poses.clear();
                    }
                    poses.push_back(pose);
                    if poses.len() > og_render::MAX_TRAIL_POINTS as usize {
                        poses.pop_front();
                    }
                }
                live.insert(
                    d.id,
                    Sweep {
                        poses,
                        down: landed,
                        #[cfg(not(feature = "publish"))]
                        source: Source {
                            entity: p.entity,
                            element: d.element,
                            start: p.start,
                            sockets: matches!(edge, Edge::Socket(_)),
                            sampling,
                        },
                    },
                );
            }
        }
        self.0 = live;
    }

    #[cfg(not(feature = "publish"))]
    pub(crate) fn dump(&self, rate: f32) -> Vec<serde_json::Value> {
        self.0
            .iter()
            .filter_map(|(id, Sweep { poses, source, .. })| {
                let first = poses.front()?;
                let ticks: Vec<_> = poses.iter().map(|p| p.tick - source.start).collect();
                let motion: Vec<_> = poses
                    .iter()
                    .map(|p| {
                        let v = p.tip - first.tip;
                        [v.x, v.y, v.z, p.axis.x, p.axis.y, p.axis.z]
                    })
                    .collect();
                Some(serde_json::json!({
                    "id": id.to_string(), "entity": source.entity, "element": source.element,
                    "sampling": source.sampling, "sockets": source.sockets,
                    "tick": first.tick, "ticks": ticks, "rate": rate,
                    "origin": first.tip.to_array(), "motion": motion,
                }))
            })
            .collect()
    }

    pub(crate) fn fingerprint(&self, put: &mut impl FnMut(&[u8])) {
        for (id, sweep) in &self.0 {
            put(&id.to_le_bytes());
            for p in &sweep.poses {
                put(&p.tick.to_le_bytes());
                for v in p.tip.to_array().into_iter().chain(p.axis.to_array()) {
                    put(&v.to_le_bytes());
                }
            }
        }
    }

    /// The strip a trail on the ground has left, its head drawn at `head`.
    pub(super) fn mark(
        &self,
        id: u64,
        clock: u64,
        rate: f32,
        head: Option<Vec3>,
        style: &TrailStyle,
    ) -> Option<Ribbon> {
        let Sweep { poses, down, .. } = self.0.get(&id)?;
        let span = (rate * style.lifetime).max(1.0);
        let mut path: Vec<Pose> = Vec::with_capacity(poses.len() + 1);
        if let (Some(head), Some(last), true) = (head, poses.back(), *down) {
            path.push(Pose {
                tick: clock,
                tip: head - last.axis * (head - last.tip).dot(last.axis),
                axis: last.axis,
                broken: false,
            });
        }
        path.extend(poses.iter().rev().copied());
        // A frame between two ticks may stand short of the last pose.
        if path.len() > 2 && (path[0].tip - path[1].tip).dot(path[1].tip - path[2].tip) < 0.0 {
            path.remove(1);
        }
        if path.len() < 2 {
            return None;
        }
        let mut points = Vec::with_capacity(path.len());
        // Of the unbroken run the point is in: metres from its near end.
        let mut run = 0;
        while run < path.len() {
            let end = (run..path.len())
                .find(|&i| path[i].broken)
                .map_or(path.len(), |i| i + 1);
            let piece = &path[run..end];
            let mut far: f32 = piece.windows(2).map(|p| p[0].tip.distance(p[1].tip)).sum();
            let mut near = 0.0;
            for (i, p) in piece.iter().enumerate() {
                let before = piece[i.saturating_sub(1)].tip;
                let after = piece[(i + 1).min(piece.len() - 1)].tip;
                if i > 0 {
                    let step = before.distance(p.tip);
                    near += step;
                    far -= step;
                }
                let age = (clock.saturating_sub(p.tick) as f32 / span).min(1.0);
                let width = style.width.eval(age);
                let mut color = style.color.eval(age);
                // It comes and goes over its own width, except under what
                // still draws it.
                let ends = if run == 0 && head.is_some() && *down {
                    far
                } else {
                    near.min(far)
                };
                color[3] *= (1.0 - age * age) * (ends / width.max(1e-3)).clamp(0.0, 1.0);
                let axis = p.axis.cross(before - after).normalize_or_zero();
                let point = |width, color| RibbonPoint {
                    position: p.tip,
                    axis,
                    width,
                    color,
                };
                // Runs are joined by a strip of no width.
                if i == 0 && run > 0 {
                    points.push(point(0.0, [0.0; 4]));
                }
                points.push(point(width, color));
                if i + 1 == piece.len() && end < path.len() {
                    points.push(point(0.0, [0.0; 4]));
                }
            }
            run = end;
        }
        Some(Ribbon {
            points,
            texture: style.texture,
            uv: style.uv,
            look: style.look,
            effect: style.effect,
        })
    }

    pub(super) fn ribbon(
        &self,
        id: u64,
        clock: u64,
        rate: f32,
        head: Option<(Vec3, Vec3)>,
        edge: Edge,
        style: &TrailStyle,
    ) -> Option<Ribbon> {
        let history = &self.0.get(&id)?.poses;
        let mut path = Vec::with_capacity(history.len() + 1);
        if let Some((tip, axis)) = head {
            path.push(Pose {
                tick: clock,
                tip,
                axis,
                broken: false,
            });
        }
        let span = (rate * style.lifetime).max(1.0);
        let width = style.width.eval(0.0);
        for &q in history.iter().rev() {
            if let Some(last) = path.last() {
                if q.tick >= last.tick {
                    continue;
                }
                if last.discontinuous(q, width) {
                    break;
                }
                if last.travel(q, width) <= style.min_distance {
                    continue;
                }
            }
            path.push(q);
            if clock.saturating_sub(q.tick) as f32 >= span {
                break;
            }
        }
        if path.len() < 2 {
            return None;
        }
        let length: f32 = path.windows(2).map(|p| p[0].travel(p[1], width)).sum();
        let mut distance = 0.0;
        let mut points = Vec::new();
        for (i, pair) in path.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let prev = path[i.saturating_sub(1)];
            let next = path[(i + 2).min(path.len() - 1)];
            let travel = a.travel(b, width);
            let steps = (travel / 0.08).ceil().clamp(1.0, 8.0) as usize;
            let steps = if i == 0 || i + 2 == path.len() {
                steps.max(4)
            } else {
                steps
            };
            for k in usize::from(i != 0)..=steps {
                let t = k as f32 / steps as f32;
                let age = ((clock - a.tick) as f32 + (a.tick - b.tick) as f32 * t) / span;
                let f = age.min(1.0);
                let tip = curve(prev.tip, a.tip, b.tip, next.tip, t);
                let across = match edge {
                    Edge::Socket(_) => curve(prev.end(), a.end(), b.end(), next.end(), t) - tip,
                    _ => curve(prev.axis, a.axis, b.axis, next.axis, t).normalize_or(a.axis),
                };
                let axis = across.normalize_or_zero();
                let mut color = style.color.eval(f);
                // Close on the tip path. Bright additive cores still show a
                // straight cut if only their alpha is attenuated.
                let u = (distance + t * travel) / length;
                let fade = (u / 0.26).min((1.0 - u) / 0.38).clamp(0.0, 1.0);
                let taper = fade * fade * (3.0 - 2.0 * fade);
                let w = style.width.eval(f) * across.length() * taper;
                color[3] *= (1.0 - f * f) * taper;
                points.push(RibbonPoint {
                    position: tip + axis * (w * 0.5),
                    axis,
                    width: w,
                    color,
                });
            }
            distance += travel;
        }
        Some(Ribbon {
            points,
            texture: style.texture,
            uv: style.uv,
            look: style.look,
            effect: style.effect,
        })
    }
}

impl Pose {
    fn end(self) -> Vec3 {
        self.tip + self.axis
    }

    fn travel(self, other: Self, width: f32) -> f32 {
        self.tip
            .distance(other.tip)
            .max((self.tip + self.axis * width).distance(other.tip + other.axis * width))
    }

    fn discontinuous(self, other: Self, width: f32) -> bool {
        self.tip
            .distance(other.tip)
            .max(self.end().distance(other.end()))
            > 2.0 * width.max(1.0)
    }
}

// Both sides of a knot need the same derivative, including when a fast
// swing brakes abruptly. Limit it by the shorter adjacent step.
fn tangent(before: Vec3, after: Vec3) -> Vec3 {
    let limit = before.length().min(after.length());
    ((before + after) * 0.5).clamp_length_max(limit)
}

fn curve(prev: Vec3, a: Vec3, b: Vec3, next: Vec3, t: f32) -> Vec3 {
    let m = tangent(a - prev, b - a);
    let n = tangent(b - a, next - b);
    a.lerp(b, t * t * (3.0 - 2.0 * t)) + (m * (1.0 - t) - n * t) * (t * (1.0 - t))
}

#[test]
fn braking_at_a_turn_has_one_velocity_on_both_sides() {
    let (a, b, c) = (-Vec3::X, Vec3::ZERO, Vec3::Y * 0.1);
    let dt = 0.001;
    let arrival = (b - curve(a, a, b, c, 1.0 - dt)) / dt;
    let departure = (curve(a, b, c, c, dt) - b) / dt;
    assert!(arrival.abs_diff_eq(departure, 0.004));
    assert!(departure.length() > 0.09);
}

#[test]
fn swept_trail_keeps_both_edges_when_turning_and_breaks_on_a_jump() {
    let mut sweeps = Sweeps::default();
    sweeps.0.insert(
        1,
        Sweep {
            poses: VecDeque::from([Pose {
                tick: 4,
                tip: Vec3::X,
                axis: Vec3::NEG_X,
                broken: false,
            }]),
            ..Default::default()
        },
    );
    let style = TrailStyle {
        width: og_render::Curve::linear(1.0, 1.0),
        ..Default::default()
    };
    let draw = |tip| {
        sweeps.ribbon(
            1,
            5,
            60.0,
            Some((tip, Vec3::NEG_Y)),
            Edge::Axis(Vec3::NEG_Y),
            &style,
        )
    };
    let strip = draw(Vec3::Y).unwrap();
    assert!(strip.points.len() > 2);
    for (point, tip) in [
        (&strip.points[0], Vec3::Y),
        (strip.points.last().unwrap(), Vec3::X),
    ] {
        assert_eq!(point.position, tip);
        assert_eq!(point.width, 0.0);
    }
    assert!(draw(Vec3::Y * 10.0).is_none());
    let mid = &strip.points[strip.points.len() / 2];
    assert!((mid.width - 1.0).abs() < 1e-5);
    assert!((mid.position - mid.axis * 0.5).abs_diff_eq(Vec3::new(0.5, 0.5, 0.0), 1e-5));
    let socket = |end| {
        let edge = Edge::Socket(end);
        sweeps.ribbon(
            1,
            5,
            60.0,
            Some((Vec3::X, edge.span(Vec3::X)?)),
            edge,
            &style,
        )
    };
    assert!(socket(Vec3::X).is_none());
    assert!(socket(Vec3::Y * 10.0).is_none());
    let strip = socket(Vec3::X * 0.75).unwrap();
    let mid = &strip.points[strip.points.len() / 2];
    assert_eq!(mid.width, 0.625);
    assert_eq!(mid.position - mid.axis * 0.3125, Vec3::X);
    assert_eq!(mid.position + mid.axis * 0.3125, Vec3::X * 0.375);
    assert_eq!(strip.points[0].color[3], 0.0);
    assert_eq!(strip.points.last().unwrap().color[3], 0.0);
    assert!(strip.points.iter().any(|p| p.color[3] > 0.0));
}
