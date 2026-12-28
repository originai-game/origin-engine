//! Soft ground pressed by what moves over it, after the step: every wheel,
//! every foot that comes down and every body that bears on a height field
//! whose ground is soft there ([`crate::Ground::soft`]) leaves its mark
//! ([`og_env::marks::Marks`]), one rule for them all. Nothing collides with
//! the marks: the ground's surface stays where it was. A wheel stands in it
//! as deep as it has pressed it ([`Wheel::bed`](super::VehicleState)), and
//! whoever asks is told how deep a thing stands in it.

use super::sim::{Sim, body_of, contact_point, in_touch};
use super::{rp, unpose, unv, v};
use crate::gather::{Body, Control, Scene};
use crate::schema::*;
use crate::water::WHEEL_WIDTH;
use crate::{FootPrint, Push, PushKind, SurfaceContact};
use og_core::IdMap;
use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use og_ecs::Entity;
use og_env::marks::{Marks, Press, Raised, Soft, Tread};

/// Half a boot across and along (m), and how far a foot lies to its side.
const FOOT: Vec2 = Vec2::new(0.05, 0.14);
const STANCE: f32 = 0.1;
/// Half the length a wheel bears on, a share of its radius.
const BEARS: f32 = 0.3;
/// What a controller without a mass weighs (kg).
const WALKER: f32 = 75.0;
/// Who lays a track that was there before, how far apart it presses (m), and
/// half the length it bears on, a car's wheel's (m).
const LAID: (u64, u32) = (u64::MAX, 0);
const LAYS: f32 = 0.1;
const LAID_LONG: f32 = 0.1;
/// How fast a wheel settles to the ground's give (1/s).
const SETTLES: f32 = 12.0;

/// The print a mover leaves without an og.GroundTread.
const TYRE: Tread = Tread {
    pattern: Tread::LUGS,
    pitch: 0.09,
    depth: 0.012,
};
const BOOT: Tread = Tread {
    pattern: Tread::SOLE,
    pitch: 0.03,
    depth: 0.006,
};

/// `tread` over what a mover has of its own.
fn told(tread: Option<&GroundTread>, half: Vec2, own: Tread) -> (Vec2, Tread) {
    let Some(t) = tread else {
        return (half, own);
    };
    let side = |told: f32, own: f32| if told > 0.0 { told * 0.5 } else { own };
    let tread = Tread {
        pattern: t.pattern,
        pitch: t.pitch.max(0.0),
        depth: t.depth.max(0.0),
    };
    (
        Vec2::new(side(t.width, half.x), side(t.length, half.y)),
        tread,
    )
}

fn level(v: Vec3, or: Vec2) -> Vec2 {
    let v = v.xz();
    if v.length_squared() > 1e-6 {
        v.normalize()
    } else {
        or
    }
}

/// The feet that came down in a tick.
pub(crate) struct Feet<'a> {
    /// The steps told of, by the body they carry.
    pub steps: &'a [(u64, SurfaceContact)],
    /// Whose feet the animation tells of itself, and where they came down.
    pub printed: &'a [Entity],
    pub prints: &'a [FootPrint],
}

impl Sim {
    /// How the ground of `e` gives at a world point of it, if it does.
    fn soft_at(&self, e: u64, point: Vec3) -> Option<Soft> {
        let soft = self.ground_at(e, e, point, Vec3::Y)?.soft;
        (soft.depth > 0.0).then_some(soft)
    }

    /// How deep the ground of `e` is pressed at `point` (m).
    pub(crate) fn pressed_at(&self, e: u64, point: Vec3) -> f32 {
        let marks = &self.ext.marks;
        if marks.is_empty() || self.soft_at(e, point).is_none() {
            return 0.0;
        }
        marks.sunk(point, marks.now())
    }

    /// Whether any registered ground is soft.
    fn gives(&self) -> bool {
        self.grounds.fields.values().any(|g| g.soft)
    }

    /// Whether `e` has a collider in the simulation.
    pub(crate) fn stands(&self, e: u64) -> bool {
        self.placed(e, e).is_some()
    }

    /// The wheels that stand on ground which lets go of its dust or powder.
    pub(crate) fn raised(&self) -> Vec<Raised> {
        let mut out = Vec::new();
        if !self.grounds.fields.values().any(|g| g.dusty) {
            return out;
        }
        for &key in self.vehicles.keys() {
            let Some((wheels, body)) = super::wheels(self, key).zip(self.bodies.get(&key)) else {
                continue;
            };
            let Some(car) = self.world.bodies.get(body.handle) else {
                continue;
            };
            let q = unpose(car.position(), Vec3::ZERO).1;
            for (i, w) in wheels.iter().enumerate().filter(|(_, w)| w.contact) {
                let (e, at) = (w.ground_entity, w.contact_point);
                let Some(soft) = (self.ground_at(e, e, at, Vec3::Y)).map(|g| g.soft) else {
                    continue;
                };
                if soft.dust <= 0.0 {
                    continue;
                }
                let (s, c) = og_core::math::sin_cos(w.steering);
                let goes = unv(car.velocity_at_point(v(at)));
                out.push(Raised {
                    entity: key,
                    wheel: i as u32,
                    at,
                    goes,
                    slides: goes - q * Vec3::new(s, 0.0, c) * (w.angular_velocity * w.radius),
                    dust: soft.dust,
                    powder: soft.powder,
                });
            }
        }
        out
    }

    /// Presses the ground under everything that bears on it.
    pub(crate) fn press_ground(
        &mut self,
        scene: &Scene,
        tracks: &[Push],
        feet: &Feet<'_>,
        gravity: f32,
        dt: f32,
        snow: f32,
    ) {
        if !self.gives() {
            // Wheels come up out of ground that no longer gives.
            if !self.ext.marks.is_empty() {
                self.ext.marks = Default::default();
                self.ext.sunk.clear();
                for (_, car) in self.vehicles.iter_mut() {
                    car.beds().for_each(|(_, bed)| *bed = 0.0);
                }
            }
            return;
        }
        let now = scene.seconds;
        let mut marks = std::mem::take(&mut self.ext.marks);
        marks.snow(snow);
        self.press_tracks(tracks, now, &mut marks);
        let mut sunk = IdMap::new();
        self.press_wheels(scene, dt, now, &mut marks, &mut sunk);
        self.press_feet(scene, feet, gravity, now, &mut marks, &mut sunk);
        self.press_bodies(scene, gravity, dt, now, &mut marks, &mut sunk);
        marks.close(now);
        self.ext.marks = marks;
        self.ext.sunk = sunk;
    }

    /// The tracks laid since the last step, each as the wheel that made it
    /// would have pressed it.
    fn press_tracks(&self, tracks: &[Push], now: f64, marks: &mut Marks) {
        let mut from: Option<Vec3> = None;
        for p in tracks {
            let Some(to) = p.point else { continue };
            if p.kind == PushKind::TrackFrom {
                marks.lift(LAID);
                from = None;
            }
            let start = from.replace(to).unwrap_or(to);
            let way = to - start;
            let steps = (way.length() / LAYS).ceil() as u32;
            for k in 1..=steps {
                let at = start + way * (k as f32 / steps as f32);
                let Some(soft) = self.soft_at(p.entity, at) else {
                    marks.lift(LAID);
                    continue;
                };
                marks.press(
                    &Press {
                        mover: LAID,
                        at,
                        ahead: level(way, Vec2::Y),
                        half: Vec2::new(p.vector.x, LAID_LONG),
                        load: p.vector.y,
                        slide: Vec2::ZERO,
                        rubs: 0.0,
                        tread: TYRE,
                        print: false,
                        soft,
                    },
                    now,
                );
            }
        }
        marks.lift(LAID);
    }

    fn press_wheels(
        &mut self,
        scene: &Scene,
        dt: f32,
        now: f64,
        marks: &mut Marks,
        sunk: &mut IdMap<u64, f32>,
    ) {
        for (e, _) in &scene.vehicles {
            let key = e.to_bits();
            let (Some(wheels), Some(car)) = (
                super::wheels(self, key),
                (self.bodies.get(&key))
                    .and_then(|t| self.world.bodies.get(t.handle))
                    .filter(|b| !b.is_sleeping()),
            ) else {
                // Asleep, it stands as it stood.
                if let Some(&deep) = self.ext.sunk.get(&key) {
                    sunk.insert(key, deep);
                }
                continue;
            };
            let q = unpose(car.position(), Vec3::ZERO).1;
            let mut stands = Vec::with_capacity(wheels.len());
            let mut deepest: Option<f32> = None;
            for (i, w) in wheels.iter().enumerate() {
                let soft = (w.contact)
                    .then(|| self.soft_at(w.ground_entity, w.contact_point))
                    .flatten();
                let Some(soft) = soft else {
                    stands.push(0.0);
                    continue;
                };
                // Under its middle: where a cylinder touches jumps from one
                // edge of it to the other.
                let n = w.contact_normal;
                let off = (w.position - w.contact_point).with_y(0.0);
                let at = w
                    .position
                    .with_y(w.contact_point.y - off.dot(n) / n.y.max(0.2));
                let (s, c) = og_core::math::sin_cos(w.steering);
                let half = Vec2::new(WHEEL_WIDTH * 0.5, BEARS) * w.radius;
                let ahead = level(q * Vec3::new(s, 0.0, c), Vec2::Y);
                // How the tread moves over the ground: as the car does there,
                // less what the wheel rolls.
                let rolls = w.angular_velocity * w.radius;
                let goes = unv(car.velocity_at_point(v(w.contact_point))).xz();
                let slides = goes - ahead * rolls;
                let pace = goes.length().max(rolls.abs()).max(0.5);
                let tread = (scene.treads.get(&w.entity)).or_else(|| scene.treads.get(&key));
                let (half, tread) = told(tread, half, TYRE);
                let sink = marks.press(
                    &Press {
                        mover: (key, i as u32),
                        at,
                        ahead,
                        half,
                        load: w.load,
                        slide: slides / pace,
                        rubs: slides.length() * dt,
                        tread,
                        print: false,
                        soft,
                    },
                    now,
                );
                deepest = Some(deepest.unwrap_or(0.0).max(sink));
                stands.push(sink);
            }
            if let Some(deep) = deepest {
                sunk.insert(key, deep);
            }
            let settles = (SETTLES * dt).min(1.0);
            if let Some(car) = self.vehicles.get_mut(&key) {
                for ((deep, bed), sink) in car.beds().zip(stands) {
                    *deep = sink;
                    *bed += (sink - *bed) * settles;
                    if sink == 0.0 && *bed < 1e-4 {
                        *bed = 0.0;
                    }
                }
            }
        }
    }

    fn press_feet(
        &mut self,
        scene: &Scene,
        feet: &Feet<'_>,
        gravity: f32,
        now: f64,
        marks: &mut Marks,
        sunk: &mut IdMap<u64, f32>,
    ) {
        for b in &scene.bodies {
            let Some(Control::Character(before)) = b.control else {
                continue;
            };
            let key = b.entity.to_bits();
            let mass = if before.mass > 0.0 {
                before.mass
            } else {
                WALKER
            };
            let (half, tread) = told(scene.treads.get(&key), FOOT, BOOT);
            let faces = level(b.quaternion * Vec3::Z, Vec2::Y);
            let own = scene.footed.contains(&b.entity);
            let mut stood = None;
            // Where each foot came down, on what, and which way it points: an
            // animation's own feet, else the controller's strides.
            let printed = feet.printed.contains(&b.entity);
            let prints = (feet.prints.iter().filter(|p| p.body == b.entity))
                .map(|p| (p.foot, p.ground.to_bits(), p.point, level(p.ahead, faces)));
            let strides = (feet
                .steps
                .iter()
                .filter(|(body, _)| !printed && *body == key))
            .map(|(_, s)| {
                (
                    s.part,
                    s.other,
                    s.point,
                    if own { faces } else { level(s.slip, faces) },
                )
            });
            for (part, ground, mut at, ahead) in prints.chain(strides) {
                let Some(soft) = self.soft_at(ground, at) else {
                    continue;
                };
                // A stride's foot is to either side of its way.
                if !own && !printed {
                    let left = !self.ext.left.remove(&key);
                    if left {
                        self.ext.left.insert(key);
                    }
                    let side = ahead.perp() * if left { -STANCE } else { STANCE };
                    at += Vec3::new(side.x, 0.0, side.y);
                }
                let sink = marks.press(
                    &Press {
                        mover: (key, part),
                        at,
                        ahead,
                        half,
                        load: mass * gravity,
                        slide: Vec2::ZERO,
                        rubs: 0.0,
                        tread,
                        print: true,
                        soft,
                    },
                    now,
                );
                stood = Some(sink);
            }
            // Between two steps it stands in the last one's print.
            let before = || self.ext.sunk.get(&key).copied();
            if let Some(deep) = stood.or_else(before) {
                let foot = self.bodies.get(&key).map_or(b.position, |t| t.position);
                let over = |e: u64| self.soft_at(e, foot).is_some();
                if stood.is_some() || (before_ground(b)).is_some_and(over) {
                    sunk.insert(key, deep);
                }
            }
        }
    }

    fn press_bodies(
        &self,
        scene: &Scene,
        gravity: f32,
        dt: f32,
        now: f64,
        marks: &mut Marks,
        sunk: &mut IdMap<u64, f32>,
    ) {
        let w = &self.world;
        for (&ground, placed) in self.statics.iter() {
            let kind = self.grounds.fields.get(&placed.collider.mesh);
            if placed.collider.shape != SHAPE_HEIGHTFIELD || !kind.is_some_and(|g| g.soft) {
                continue;
            }
            let one = [placed.handle];
            let chunks = self.ext.fields.get(&ground).map_or(&one[..], |c| c);
            for &chunk in chunks {
                for pair in w.narrow_phase.contact_pairs_with(chunk) {
                    if !in_touch(pair, w) {
                        continue;
                    }
                    let other = if pair.collider1 == chunk {
                        pair.collider2
                    } else {
                        pair.collider1
                    };
                    let Some(c) = w.colliders.get(other) else {
                        continue;
                    };
                    let Some(rb) = c.parent().and_then(|h| w.bodies.get(h)) else {
                        continue;
                    };
                    let key = body_of(c).to_bits();
                    if !rb.is_dynamic() {
                        continue;
                    }
                    if rb.is_sleeping() {
                        if let Some(&deep) = self.ext.sunk.get(&key) {
                            sunk.insert(key, deep);
                        }
                        continue;
                    }
                    let first = &w.colliders[pair.collider1];
                    let points = pair.manifolds().iter().flat_map(|m| {
                        let on = move |p| contact_point(first, m, p);
                        m.points.iter().filter(|p| p.dist < 0.02).map(on)
                    });
                    let points: Vec<Vec3> = points.collect();
                    if points.is_empty() {
                        continue;
                    }
                    let middle = points.iter().sum::<Vec3>() / points.len() as f32;
                    let Some(soft) = self.soft_at(ground, middle) else {
                        continue;
                    };
                    let q = unpose(rb.position(), Vec3::ZERO).1;
                    let ahead = level(q * Vec3::Z, Vec2::Y);
                    // What it touches, and a little round it: soft ground
                    // closes about a thing before it holds it.
                    let size = c.shape().compute_aabb(&rp::Pose::IDENTITY);
                    let least = 0.2 * unv(size.maxs - size.mins).min_element();
                    let reach = points.iter().fold(Vec2::ZERO, |r, p| {
                        let off = (*p - middle).xz();
                        r.max(Vec2::new(off.dot(ahead.perp()).abs(), off.dot(ahead).abs()))
                    });
                    let half = reach.max(Vec2::splat(least.max(0.02)));
                    let (half, tread) = told(scene.treads.get(&key), half, Tread::default());
                    let velocity = unv(rb.linvel());
                    let slides = unv(rb.velocity_at_point(v(middle))).xz();
                    let bears = pair.total_impulse_magnitude() / dt.max(1e-6);
                    let sink = marks.press(
                        &Press {
                            mover: (key, other.into_raw_parts().0 + 0x100),
                            at: middle,
                            ahead,
                            half,
                            // No more than a hard landing's.
                            load: bears.min(rb.mass() * gravity * 8.0),
                            slide: slides / velocity.length().max(0.1),
                            rubs: slides.length() * dt,
                            tread,
                            print: false,
                            soft,
                        },
                        now,
                    );
                    let deep = sunk.get(&key).copied().unwrap_or(0.0);
                    sunk.insert(key, sink.max(deep));
                }
            }
        }
    }
}

/// The ground a character stood on as the tick began.
fn before_ground(b: &Body) -> Option<u64> {
    match b.control {
        Some(Control::Character(c)) if c.grounded => Some(c.ground_body),
        _ => None,
    }
}
