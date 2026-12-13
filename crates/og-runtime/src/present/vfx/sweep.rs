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
    Missing,
}

impl Edge {
    pub(super) fn span(self, tip: Vec3) -> Option<Vec3> {
        let span = match self {
            Self::Camera | Self::Missing => return None,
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
    axis: Vec3,
}

#[derive(Clone, Default)]
struct Sweep {
    poses: VecDeque<Pose>,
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
    pub(super) fn record(&mut self, playing: &[Playing<'_>], rate: f32) {
        let mut live = IdMap::new();
        for p in playing
            .iter()
            .filter(|p| !matches!(p.edge, Edge::Camera | Edge::Missing))
        {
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
                let Some(axis) = edge.span(position) else {
                    continue;
                };
                let pose = Pose {
                    tick: p.clock,
                    tip: position,
                    axis,
                };
                let mut poses = self.0.remove(&d.id).unwrap_or_default().poses;
                let span = (lifetime * rate).ceil() as u64;
                poses
                    .retain(|q| q.tick >= p.start && q.tick <= p.clock && p.clock - q.tick <= span);
                if sampling && poses.back().is_none_or(|q| q.tick < p.clock) {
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
            .filter_map(|(id, Sweep { poses, source })| {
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
