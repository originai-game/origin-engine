//! World-space socket poses at simulation ticks. A frame may substitute its
//! interpolated head, but never writes back to the history.
use super::{Playing, VfxDrawKind};
use glam::Vec3;
use og_core::IdMap;
use og_render::{Ribbon, RibbonPoint, TrailStyle};
use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Pose {
    tick: u64,
    tip: Vec3,
    axis: Vec3,
}

#[derive(Clone, Default)]
pub(crate) struct Sweeps(IdMap<u64, VecDeque<Pose>>);

impl Sweeps {
    pub(super) fn record(&mut self, playing: &[Playing<'_>], rate: f32) {
        let mut live = IdMap::new();
        for p in playing
            .iter()
            .filter(|p| p.layer.is_none() && p.axis != Vec3::ZERO)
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
                let mut poses = self.0.remove(&d.id).unwrap_or_default();
                let span = (lifetime * rate).ceil() as u64;
                poses
                    .retain(|q| q.tick >= p.start && q.tick <= p.clock && p.clock - q.tick <= span);
                if sampling && poses.back().is_none_or(|q| q.tick < p.clock) {
                    if poses
                        .back()
                        .is_some_and(|q| discontinuous(q.tip, position, width[0]))
                    {
                        poses.clear();
                    }
                    poses.push_back(Pose {
                        tick: p.clock,
                        tip: position,
                        axis: p.axis,
                    });
                    if poses.len() > og_render::MAX_TRAIL_POINTS as usize {
                        poses.pop_front();
                    }
                }
                live.insert(d.id, poses);
            }
        }
        self.0 = live;
    }

    pub(crate) fn fingerprint(&self, put: &mut impl FnMut(&[u8])) {
        for (id, poses) in &self.0 {
            put(&id.to_le_bytes());
            for p in poses {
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
        style: &TrailStyle,
    ) -> Option<Ribbon> {
        let history = self.0.get(&id)?;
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
                if discontinuous(last.tip, q.tip, width) {
                    break;
                }
                if last.tip.distance(q.tip) < style.min_distance && last.axis.dot(q.axis) > 0.9999 {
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
        let mut points = Vec::new();
        for (i, pair) in path.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let prev = path[i.saturating_sub(1)];
            let next = path[(i + 2).min(path.len() - 1)];
            let travel = a
                .tip
                .distance(b.tip)
                .max((a.tip + a.axis * width).distance(b.tip + b.axis * width));
            let steps = (travel / 0.08).ceil().clamp(1.0, 8.0) as usize;
            for k in usize::from(i != 0)..=steps {
                let t = k as f32 / steps as f32;
                let age = ((clock - a.tick) as f32 + (a.tick - b.tick) as f32 * t) / span;
                let f = age.min(1.0);
                let tip = curve(prev.tip, a.tip, b.tip, next.tip, t);
                let axis = curve(prev.axis, a.axis, b.axis, next.axis, t).normalize_or(a.axis);
                let w = style.width.eval(f);
                let mut color = style.color.eval(f);
                color[3] *= 1.0 - f * f;
                points.push(RibbonPoint {
                    position: tip + axis * (w * 0.5),
                    axis,
                    width: w,
                    color,
                });
            }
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

fn discontinuous(a: Vec3, b: Vec3, width: f32) -> bool {
    a.distance(b) > 2.0 * width.max(1.0)
}

// Limit the tangents to this chord: a long preceding step must not pull
// a short stopping segment back past its endpoints.
fn curve(prev: Vec3, a: Vec3, b: Vec3, next: Vec3, t: f32) -> Vec3 {
    let length = a.distance(b);
    let m = ((b - prev) * 0.5).clamp_length_max(length);
    let n = ((next - a) * 0.5).clamp_length_max(length);
    a.lerp(b, t * t * (3.0 - 2.0 * t)) + (m * (1.0 - t) - n * t) * (t * (1.0 - t))
}

#[test]
fn swept_trail_keeps_both_edges_when_turning_and_breaks_on_a_jump() {
    let mut sweeps = Sweeps::default();
    sweeps.0.insert(
        1,
        VecDeque::from([Pose {
            tick: 4,
            tip: Vec3::X,
            axis: Vec3::NEG_X,
        }]),
    );
    let style = TrailStyle {
        width: og_render::Curve::linear(1.0, 1.0),
        ..Default::default()
    };
    let draw = |tip| sweeps.ribbon(1, 5, 60.0, Some((tip, Vec3::NEG_Y)), &style);
    let strip = draw(Vec3::Y).unwrap();
    assert!(strip.points.len() > 2);
    for (point, tip) in [
        (&strip.points[0], Vec3::Y),
        (strip.points.last().unwrap(), Vec3::X),
    ] {
        let across = point.axis * (point.width * 0.5);
        assert_eq!(point.position - across, tip);
        assert_eq!(point.position + across, Vec3::ZERO);
    }
    assert!(draw(Vec3::Y * 10.0).is_none());
}
