//! The leaves that come down from the trees that shed
//! ([`crate::foliage::LeafFall`]): out of the crowns near the eye, as many as
//! their season lets go and more as the wind takes hold of them, each falling
//! as a blade does ([`crate::particles::blade`]) until it lies. The trees of
//! one species in a square of ground are one system, which starts anew when
//! they do and nothing else, so what is in the air is the scene's and the
//! tick's.

use super::cover::canopy::Trees;
use crate::particles::InternalSystem;
use crate::particles::blade::LIES;
use crate::{
    ColorCurve, EmitterShape, FxLook, ParticleCollision, ParticleEmitter, ParticleNoise,
    ParticleRender, RenderScene,
};
use glam::{DVec3, IVec2, Mat4, Vec3};
use og_core::hash::{splitmix64, unit24};
use std::collections::BTreeMap;
use std::sync::Arc;

const ID_TAG: u64 = 0x1eaf << 48;
/// A square's side and how far from the eye its middle may lie (m).
const SIDE: f64 = 16.0;
const FAR: f64 = 40.0;
/// How many of its own lengths off one is still seen to fall.
const SEEN: f64 = 700.0;
/// The most leaves there is room for at once.
const MOST: u32 = 256_000;
/// The most that leave a square metre of crown, seen from above, in a second:
/// in a storm, where their fall is at its height.
const LEAVES: f32 = 0.2;
/// How much of the wind they ride.
const RIDES: f32 = 0.7;
/// How much nearer (m) one that falls already counts than one that does not.
const HELD: f64 = 4.0;
/// The share of that in still air, and the wind that takes them all (m/s).
const STILL: f32 = 0.35;
const STORM: f32 = 12.0;
/// How fast all but the slowest come down on the way (m/s): those are gone
/// before they land.
const SINKS: f32 = 1.4;
/// The points in a crown they leave from.
const TWIGS: usize = 48;

#[derive(Default)]
pub(crate) struct Falling {
    scene: u64,
    /// The trees and the place of the eye the squares were told from.
    read: Option<(Arc<[Trees]>, IVec2, Vec3)>,
    squares: Vec<Square>,
}

/// A crown's middle in the world, its radius, half its height and how high its
/// top stands over its tree's foot (m).
type Crown = (DVec3, f32, f32, f32);

/// The crowns of one species in one square.
struct Square {
    key: (u32, IVec2),
    /// What its crowns are, as they stand in the world.
    crowns: u64,
    /// The world's point its system stands at, and their mean middle and how
    /// much ground they cover (m²) and how far the highest leaf has to fall.
    foot: DVec3,
    middle: Vec3,
    covers: f32,
    high: f32,
    points: Arc<[[f32; 4]]>,
    radius: f32,
    /// Since when leaves fall from it, while any that do pass the eye.
    start: Option<u64>,
}

impl Falling {
    /// Adds the leaves falling from `trees` near `eye` to `out`.
    pub(crate) fn raise(
        &mut self,
        scene: &RenderScene,
        trees: &Arc<[Trees]>,
        eye: Vec3,
        out: &mut Vec<InternalSystem>,
    ) {
        if self.scene != scene.id() {
            *self = Falling {
                scene: scene.id(),
                ..Falling::default()
            };
        }
        let origin = scene.frame.origin;
        let world = eye.as_dvec3() + origin.as_dvec3();
        let near = IVec2::new(
            (world.x / 4.0).floor() as i32,
            (world.z / 4.0).floor() as i32,
        );
        let same = (self.read.as_ref())
            .is_some_and(|(t, n, o)| Arc::ptr_eq(t, trees) && *n == near && *o == origin);
        if !same {
            self.read = Some((trees.clone(), near, origin));
            self.look(trees, world, origin.as_dvec3());
        }
        let air = scene.atmosphere.air(origin);
        let drift = RIDES * air.wind.with_y(0.0);
        // Those whose leaves the wind brings within sight, the nearest first.
        let mut passing = Vec::with_capacity(self.squares.len());
        for (i, s) in self.squares.iter().enumerate() {
            let fall = scene.world.leaf_falls.get(s.key.0 as usize);
            let Some(fall) = fall.filter(|f| f.amount * f.share > 0.0) else {
                continue;
            };
            let seen = (SEEN * f64::from(fall.length)).min(FAR);
            let life = s.high / (SINKS * fall.weight.sqrt()) + LIES[1];
            // None is followed past what it can be seen from.
            let way = f64::from(drift.length() * life).min(FAR + seen);
            let along = drift.as_dvec3().normalize_or_zero();
            let to = (world - s.foot).with_y(0.0);
            let off = (to - along * to.dot(along).clamp(0.0, way)).length();
            if off <= seen + 0.5 * SIDE {
                let near = off - if s.start.is_some() { HELD } else { 0.0 };
                passing.push((near, i, fall, life, seen));
            }
        }
        passing.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut room = MOST;
        let mut falls = vec![false; self.squares.len()];
        for (_, i, fall, life, seen) in passing {
            let s = &mut self.squares[i];
            let rate = LEAVES * s.covers * fall.amount;
            let most = (rate * life).ceil() as u32 + 1;
            // All of a square's or none: room that changed would start it anew.
            if most > room {
                continue;
            }
            room -= most;
            falls[i] = true;
            let start = *s.start.get_or_insert(scene.frame.tick);
            let foot = (s.foot - origin.as_dvec3()).as_vec3();
            let at = foot + s.middle;
            let blows = (air.motors.iter())
                .fold(air.wind_at(at, air.axis), |v, m| v + m.at(at, air.axis))
                .length();
            let life = life.min((FAR + seen) as f32 / drift.length().max(1e-3));
            let id = splitmix64(
                s.crowns
                    ^ splitmix64(u64::from(s.key.0) << 32 | u64::from(s.key.1.x as u32))
                    ^ s.key.1.y as u64,
            );
            let pulls = (blows / STORM).clamp(0.0, 1.0);
            out.push(InternalSystem {
                id: ID_TAG | (id & 0x0000_ffff_ffff_ffff),
                seed: id,
                transform: Mat4::from_translation(foot),
                start,
                points: Some(s.points.clone()),
                emitter: ParticleEmitter {
                    max_particles: most,
                    rate,
                    emission: fall.share * (STILL + (1.0 - STILL) * pulls * pulls.sqrt()),
                    shape: EmitterShape::Points { radius: s.radius },
                    speed: [0.0; 2],
                    lifetime: [0.9 * life, life],
                    size: [0.8 * fall.length, 1.15 * fall.length],
                    blade: BLADE * (fall.length * fall.width).sqrt(),
                    blade_weight: fall.weight,
                    rotation_degrees: [-180.0, 180.0],
                    angular_velocity_degrees: [-120.0, 120.0],
                    gravity: Vec3::Y * -9.81,
                    drag: 1.0,
                    wind: RIDES,
                    noise: ParticleNoise {
                        strength: 2.0,
                        frequency: 0.35,
                        scroll: 0.5,
                    },
                    color_over_life: fades(fall.colors[0]),
                    random_color_over_life: Some(fades(fall.colors[1])),
                    look: Some(FxLook::Surface {
                        roughness: 1.0,
                        translucency: fall.translucency,
                    }),
                    collision: Some(ParticleCollision {
                        bounce: 0.0,
                        friction: 1.0,
                        ..ParticleCollision::default()
                    }),
                    render: ParticleRender::Mesh { mesh: fall.mesh },
                    ..ParticleEmitter::default()
                },
            });
        }
        for (s, falls) in self.squares.iter_mut().zip(falls) {
            if !falls {
                s.start = None;
            }
        }
    }

    /// Tells the squares about `eye` (in the world) from `trees`, in the
    /// frame's space at `origin`. One whose crowns stand as they did keeps
    /// what falls from them.
    fn look(&mut self, trees: &[Trees], eye: DVec3, origin: DVec3) {
        let mut found: BTreeMap<(u32, [i32; 2]), Vec<Crown>> = BTreeMap::new();
        for t in trees {
            let sheds = t.stood.crown.sheds;
            if sheds == [None; 2] {
                continue;
            }
            let (scale, ..) = t.transform.to_scale_rotation_translation();
            let scale = scale.abs().max_element();
            let (lo, hi) = (t.stood.lo, t.stood.hi);
            let middle = t.transform.transform_point3(0.5 * (lo + hi)).as_dvec3() + origin;
            let off = (middle - eye).with_y(0.0).length();
            if off > FAR + SIDE + f64::from(scale * (hi - lo).length()) {
                continue;
            }
            let crown = &t.stood.crown;
            let depth = (crown.top - crown.middle.y) / crown.radius.max(1e-3);
            let top = crown.top / crown.radius.max(1e-3);
            for (at, r) in &t.stood.crowns {
                let at = t.transform.transform_point3(*at).as_dvec3() + origin;
                let square = [(at.x / SIDE).floor() as i32, (at.z / SIDE).floor() as i32];
                let r = r * scale;
                for species in sheds.into_iter().flatten() {
                    let crowns = found.entry((species, square)).or_default();
                    crowns.push((at, r, r * depth, r * top));
                }
            }
        }
        let mut was = std::mem::take(&mut self.squares);
        let away = |k: IVec2| {
            let middle = (k.as_dvec2() + 0.5) * SIDE;
            middle.distance(glam::DVec2::new(eye.x, eye.z))
        };
        for ((species, square), crowns) in found {
            let key = (species, IVec2::from(square));
            if away(key.1) > FAR {
                continue;
            }
            let words = crowns.iter().flat_map(|(at, r, d, _)| {
                let places = (*at * 100.0).round().to_array().map(|v| v as i64 as u64);
                let sizes = u64::from(r.to_bits()) << 32 | u64::from(d.to_bits());
                places.into_iter().chain([sizes])
            });
            let digest = og_core::hash::hash_words(words.collect::<Vec<_>>());
            let held = (was.iter()).position(|s| s.key == key && s.crowns == digest);
            self.squares.push(match held {
                Some(i) => was.swap_remove(i),
                None => Square::new(key, digest, &crowns),
            });
        }
    }
}

/// A leaf turns in the air as a plate so many times across as its length and
/// width's mean: it is cupped, and heavier at its stem.
const BLADE: f32 = 1.5;

impl Square {
    fn new(key: (u32, IVec2), digest: u64, crowns: &[Crown]) -> Square {
        let low = (crowns.iter()).fold(f64::MAX, |m, (at, _, d, _)| m.min(at.y - f64::from(*d)));
        let n = crowns.len() as f64;
        let mean = crowns.iter().map(|c| c.0).sum::<DVec3>() / n;
        let foot = mean.with_y(low);
        let mut points = Vec::with_capacity(crowns.len() * TWIGS * 2);
        let (mut covers, mut high, mut radius) = (0.0, 0.0f32, 0.0f32);
        let mut lot = digest;
        let mut draw = || {
            lot = splitmix64(lot);
            unit24((lot >> 32) as u32)
        };
        for (at, r, d, top) in crowns {
            let middle = (*at - foot).as_vec3();
            covers += std::f32::consts::PI * r * r;
            high = high.max(*top);
            for _ in 0..TWIGS {
                // In the crown's outer half, where the leaves are.
                let up = 2.0 * draw() - 1.0;
                let (s, c) = og_core::math::sin_cos(std::f32::consts::TAU * draw());
                let round = (1.0 - up * up).sqrt();
                let out = 0.55 + 0.4 * draw();
                let p = middle + Vec3::new(c * round * r, up * d, s * round * r) * out;
                radius = radius.max(p.length());
                points.push(p.extend(0.0).to_array());
                points.push([0.0, 1.0, 0.0, 0.0]);
            }
        }
        Square {
            key,
            crowns: digest,
            foot,
            middle: (mean - foot).as_vec3(),
            covers,
            // The ground falls away under some.
            high: 1.25 * high,
            points: points.into(),
            radius,
            start: None,
        }
    }
}

/// A leaf of colour `c` all its life, until it is gone.
fn fades(c: Vec3) -> ColorCurve {
    ColorCurve::new(&[
        (0.0, c.extend(1.0).to_array()),
        (0.88, c.extend(1.0).to_array()),
        (1.0, c.extend(0.0).to_array()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::cover::canopy::{Shade, Stood};
    use og_render_data::instances::{Instance, InstanceSet};

    /// In a wood that stands evenly all round, petals fall all round the eye
    /// in a breeze, and in a storm from upwind of it.
    #[test]
    fn petals_fall_about_the_eye_and_come_down_the_wind() {
        let trees = (0..400).map(|i| {
            let at = Vec3::new((i % 20 * 8) as f32 - 76.0, 0.0, (i / 20 * 8) as f32 - 76.0);
            Instance::new(at, glam::Quat::IDENTITY, Vec3::ONE, 0, 0)
        });
        let crown = Shade {
            middle: Vec3::Y * 4.0,
            radius: 4.0,
            top: 7.0,
            opacity: 0.8,
            sheds: [Some(0), None],
        };
        let set = Arc::new(InstanceSet::new([0.0; 3], trees.collect()));
        let trees: Arc<[Trees]> = Arc::new([Trees {
            transform: Mat4::IDENTITY,
            stood: Arc::new(Stood::of(set, 0, crown)),
        }]);
        let falls = |speed: f32| {
            let mut scene = RenderScene::new();
            let mesh = scene.add_mesh(og_render_data::shapes::cuboid(Vec3::ONE));
            scene.world.leaf_falls.push(crate::foliage::LeafFall {
                mesh,
                length: 0.012,
                width: 0.01,
                colors: [Vec3::ONE; 2],
                amount: 40.0,
                share: 1.0,
                weight: 0.2,
                translucency: 0.6,
            });
            scene.atmosphere.wind = Some(crate::Wind {
                strength: 0.1,
                direction: Vec3::X,
                speed,
                ..Default::default()
            });
            let mut out = Vec::new();
            Falling::default().raise(&scene, &trees, Vec3::new(1.0, 1.6, 1.0), &mut out);
            let at = out.iter().map(|s| s.transform.w_axis.truncate());
            at.collect::<Vec<_>>()
        };
        let breeze = falls(1.0);
        for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let here = |p: &Vec3| p.x * x > 0.0 && p.z * z > 0.0 && p.length() < 16.0;
            assert!(breeze.iter().any(here), "{x} {z}: {breeze:?}");
        }
        let storm = falls(12.0);
        let far = |p: &Vec3| p.x < -20.0 && p.z.abs() < 16.0;
        assert!(storm.iter().any(far), "{storm:?}");
        assert!(!storm.iter().any(|p| p.x > 32.0), "{storm:?}");
    }
}
