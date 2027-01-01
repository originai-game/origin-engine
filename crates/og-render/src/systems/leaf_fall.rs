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
/// The most leaves there is room for at once.
const MOST: u32 = 16_000;
/// The most that leave a square metre of crown, seen from above, in a second:
/// in a storm, where their fall is at its height.
const LEAVES: f32 = 0.2;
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

/// A crown's middle in the world, its radius and half its height (m).
type Crown = (DVec3, f32, f32);

/// The crowns of one species in one square.
struct Square {
    key: (u32, IVec2),
    /// What its crowns are, as they stand in the world.
    crowns: u64,
    /// The world's point its system stands at, and their mean middle and how
    /// much ground they cover (m²) and how high the highest leaf hangs.
    foot: DVec3,
    middle: Vec3,
    covers: f32,
    high: f32,
    points: Arc<[[f32; 4]]>,
    radius: f32,
    start: u64,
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
            self.look(trees, world, origin.as_dvec3(), scene.frame.tick);
        }
        let air = scene.atmosphere.air(origin);
        let mut room = MOST;
        for s in &self.squares {
            let Some(fall) = scene.world.leaf_falls.get(s.key.0 as usize) else {
                continue;
            };
            let foot = (s.foot - origin.as_dvec3()).as_vec3();
            let at = foot + s.middle;
            let blows = (air.motors.iter())
                .fold(air.wind_at(at, air.axis), |v, m| v + m.at(at, air.axis))
                .length();
            let life = s.high / SINKS + LIES[1];
            let rate = LEAVES * s.covers * fall.amount;
            let most = (rate * life).ceil() as u32 + 1;
            // All of a square's or none: room that changed would start it anew.
            if most > room || rate <= 0.0 {
                continue;
            }
            room -= most;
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
                start: s.start,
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
                    rotation_degrees: [-180.0, 180.0],
                    angular_velocity_degrees: [-120.0, 120.0],
                    gravity: Vec3::Y * -9.81,
                    drag: 1.0,
                    wind: 0.7,
                    noise: ParticleNoise {
                        strength: 2.0,
                        frequency: 0.35,
                        scroll: 0.5,
                    },
                    color_over_life: fades(fall.colors[0]),
                    random_color_over_life: Some(fades(fall.colors[1])),
                    look: Some(FxLook::Surface {
                        roughness: 1.0,
                        translucency: 0.35,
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
    }

    /// Tells the squares about `eye` (in the world) from `trees`, in the
    /// frame's space at `origin`. One whose crowns stand as they did keeps
    /// what falls from them.
    fn look(&mut self, trees: &[Trees], eye: DVec3, origin: DVec3, tick: u64) {
        let mut found: BTreeMap<(u32, [i32; 2]), Vec<Crown>> = BTreeMap::new();
        for t in trees {
            let Some(species) = t.stood.crown.sheds else {
                continue;
            };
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
            for (at, r) in &t.stood.crowns {
                let at = t.transform.transform_point3(*at).as_dvec3() + origin;
                let square = [(at.x / SIDE).floor() as i32, (at.z / SIDE).floor() as i32];
                let r = r * scale;
                found
                    .entry((species, square))
                    .or_default()
                    .push((at, r, r * depth));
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
            let words = crowns.iter().flat_map(|(at, r, d)| {
                let places = (*at * 100.0).round().to_array().map(|v| v as i64 as u64);
                let sizes = u64::from(r.to_bits()) << 32 | u64::from(d.to_bits());
                places.into_iter().chain([sizes])
            });
            let digest = og_core::hash::hash_words(words.collect::<Vec<_>>());
            let held = (was.iter()).position(|s| s.key == key && s.crowns == digest);
            self.squares.push(match held {
                Some(i) => was.swap_remove(i),
                None => Square::new(key, digest, &crowns, tick),
            });
        }
        // The nearest have their room first.
        self.squares.sort_by(|a, b| {
            let (x, y) = (away(a.key.1), away(b.key.1));
            x.total_cmp(&y).then(a.key.0.cmp(&b.key.0))
        });
    }
}

/// A leaf turns in the air as a plate so many times across as its length and
/// width's mean: it is cupped, and heavier at its stem.
const BLADE: f32 = 1.5;

impl Square {
    fn new(key: (u32, IVec2), digest: u64, crowns: &[Crown], tick: u64) -> Square {
        let low = (crowns.iter()).fold(f64::MAX, |m, (at, _, d)| m.min(at.y - f64::from(*d)));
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
        for (at, r, d) in crowns {
            let middle = (*at - foot).as_vec3();
            covers += std::f32::consts::PI * r * r;
            high = high.max(middle.y + d);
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
            // What hangs low hangs over some height too.
            high: 2.0 * high,
            points: points.into(),
            radius,
            start: tick,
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
