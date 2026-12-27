//! Where the points of ropes, cloths and soft bodies meet solids: what stops
//! them, and what they give the bodies they strike.

use crate::xpbd::{SolidBody, Solids, Surface};
use og_core::glam::Vec3;

/// A dynamic body something soft pushes, with the velocity it has given it
/// so far this tick. The body itself answers once the tick's soft step ends,
/// so without this every point and every substep would strike it anew.
#[derive(Clone, Debug)]
pub(crate) struct Mover {
    pub entity: u64,
    solid: SolidBody,
    linear: Vec3,
    angular: Vec3,
    /// How many of a fluid's particles share it this substep, each moving it
    /// by that much of its mass: together they never move it further than one
    /// would.
    pub sharing: f32,
}

impl Mover {
    /// The place of the body `entity` among `movers`.
    pub fn of(entity: u64, movers: &mut Vec<Mover>, solids: &dyn Solids) -> Option<usize> {
        movers.iter().position(|m| m.entity == entity).or_else(|| {
            movers.push(Mover {
                entity,
                solid: solids.body(entity)?,
                linear: Vec3::ZERO,
                angular: Vec3::ZERO,
                sharing: 0.0,
            });
            Some(movers.len() - 1)
        })
    }
    /// Its inverse mass at `q` along `normal`.
    pub fn give(&self, q: Vec3, normal: Vec3) -> f32 {
        let b = &self.solid;
        let turn = (q - b.com).cross(normal);
        (b.inverse_mass * normal).dot(normal) + turn.dot(b.inverse_inertia * turn)
    }
    pub fn at(&self, q: Vec3) -> Vec3 {
        self.linear + self.angular.cross(q - self.solid.com)
    }
    pub fn push(&mut self, q: Vec3, impulse: Vec3) {
        self.linear += impulse * self.solid.inverse_mass;
        self.angular += self.solid.inverse_inertia * (q - self.solid.com).cross(impulse);
    }
}

/// How often a point pushed out of one solid looks for the next, in a corner.
const CORNERS: usize = 4;
/// How often the points that strike a body share it out among them, there and
/// back in turn: in one pass the first of them would push it hardest.
const PASSES: usize = 6;
/// What a point stands off a surface by that has just pushed it out.
const PUSHED: f32 = 1e-6;

/// One point on one surface.
#[derive(Debug)]
struct Contact {
    point: usize,
    on: Surface,
    mover: Option<usize>,
    /// What stops the point there: of its mass and the body's, inverse.
    give: f32,
    /// The impulse on the point along the normal, so far this substep.
    impulse: f32,
    /// All of the impulse on it.
    push: Vec3,
}

#[derive(Debug, Default)]
pub(crate) struct Touch {
    movers: Vec<Mover>,
    found: Vec<(usize, Surface)>,
    corner: Vec<Surface>,
    contacts: Vec<Contact>,
}

impl Touch {
    /// Before a tick's first substep.
    pub fn begin(&mut self) {
        self.movers.clear();
    }

    /// Ends a substep: each point that moved from `before` stops at what it
    /// met, `radius` off it, and takes the velocity that leaves it. `w` is
    /// each point's inverse mass, 0 for one that is held. With `pushes` a
    /// dynamic body it strikes takes the rest of its momentum; without, one
    /// is as good as a wall. A point loses `friction` of its sliding over the
    /// surface it is pressed on hardest, once, however many it touches.
    #[allow(clippy::too_many_arguments)]
    pub fn meet(
        &mut self,
        solids: &dyn Solids,
        before: &[Vec3],
        points: &mut [Vec3],
        velocities: &mut [Vec3],
        w: &[f32],
        radius: f32,
        friction: f32,
        pushes: bool,
    ) {
        for (i, &from) in before.iter().enumerate() {
            if w[i] > 0.0 {
                points[i] = passable(solids, from, points[i], radius, false);
            }
        }
        self.found.clear();
        self.contacts.clear();
        let free = || (0..w.len()).filter(|&i| w[i] > 0.0);
        let found = &mut self.found;
        let mut places = free().map(|i| (before[i], points[i]));
        solids.surfaces(&mut places, radius, &mut |k, s| found.push((k, s)));
        let mut at = 0;
        for (k, i) in free().enumerate() {
            self.corner.clear();
            // `surfaces` counts the points it was given: here, the free ones.
            while let Some(&(_, s)) = self.found.get(at).filter(|f| f.0 == k) {
                self.corner.push(s);
                at += 1;
            }
            if !self.corner.is_empty() {
                self.stand(solids, i, &mut points[i], w[i], radius, pushes);
            }
        }
        self.strike(velocities, w);
        if friction > 0.0 {
            self.rub(velocities, w, friction);
        }
        for c in &self.contacts {
            if let Some(m) = c.mover
                && c.push != Vec3::ZERO
            {
                solids.reaction(self.movers[m].entity, c.on.point, -c.push, Vec3::ZERO);
            }
        }
    }

    /// Puts the point `i` at `p` clear of the surfaces in `corner` and of any
    /// that lie beyond them.
    fn stand(
        &mut self,
        solids: &dyn Solids,
        i: usize,
        p: &mut Vec3,
        w: f32,
        radius: f32,
        pushes: bool,
    ) {
        let free = *p;
        for round in 0..CORNERS {
            let mut pushed = false;
            for &on in &self.corner {
                // Measured anew: the one before may have moved it.
                let depth = radius - (*p - on.point).dot(on.normal);
                *p += on.normal * depth.max(0.0);
                pushed |= depth > PUSHED;
                if round > 0 && depth <= PUSHED {
                    continue;
                }
                let mover = on.body.filter(|_| pushes);
                let mover = mover.and_then(|e| Mover::of(e, &mut self.movers, solids));
                let body = mover.map_or(0.0, |m| self.movers[m].give(on.point, on.normal));
                self.contacts.push(Contact {
                    point: i,
                    on,
                    mover,
                    give: w + body,
                    impulse: 0.0,
                    push: Vec3::ZERO,
                });
            }
            if !pushed || round + 1 == CORNERS {
                break;
            }
            self.corner.clear();
            let corner = &mut self.corner;
            solids.surfaces(&mut std::iter::once((free, *p)), radius, &mut |_, s| {
                corner.push(s)
            });
        }
        // Pushed out of one solid, it does not pass through another.
        *p = passable(solids, free, *p, radius, true);
    }

    /// Takes from the points' velocities what drives them into the surfaces
    /// they are on. A body they strike goes on with them, each by its mass.
    fn strike(&mut self, velocities: &mut [Vec3], w: &[f32]) {
        let shared = self.contacts.iter().any(|c| c.mover.is_some());
        let n = self.contacts.len();
        for pass in 0..if shared { PASSES } else { 1 } {
            for k in 0..n {
                let k = if pass % 2 == 0 { k } else { n - 1 - k };
                let c = &mut self.contacts[k];
                let on = &c.on;
                let own = c.mover.map_or(Vec3::ZERO, |m| self.movers[m].at(on.point));
                let v = &mut velocities[c.point];
                let into = -(*v - on.velocity - own).dot(on.normal);
                let next = (c.impulse + into / c.give).max(0.0);
                let impulse = on.normal * (next - c.impulse);
                c.impulse = next;
                c.push += impulse;
                *v += impulse * w[c.point];
                if let Some(m) = c.mover {
                    self.movers[m].push(on.point, -impulse);
                }
            }
        }
    }

    /// Slows each point over the surface it is pressed on hardest, and a body
    /// there goes along with it.
    fn rub(&mut self, velocities: &mut [Vec3], w: &[f32], friction: f32) {
        for of in self.contacts.chunk_by_mut(|a, b| a.point == b.point) {
            let c = of
                .iter_mut()
                .reduce(|a, b| if b.impulse > a.impulse { b } else { a });
            let Some(c) = c.filter(|c| c.impulse > 0.0) else {
                continue;
            };
            let on = &c.on;
            let own = c.mover.map_or(Vec3::ZERO, |m| self.movers[m].at(on.point));
            let v = &mut velocities[c.point];
            let relative = *v - on.velocity - own;
            let sliding = relative - on.normal * relative.dot(on.normal);
            let speed = sliding.length();
            if speed <= 1e-9 {
                continue;
            }
            let along = sliding / speed;
            let give = w[c.point]
                + c.mover
                    .map_or(0.0, |m| self.movers[m].give(on.point, along));
            let impulse = along * (-friction * speed / give);
            c.push += impulse;
            *v += impulse * w[c.point];
            if let Some(m) = c.mover {
                self.movers[m].push(on.point, -impulse);
            }
        }
    }
}

/// Where a point on its way from `from` to `to` gets to. One that stood clear
/// of a surface and goes less than half its radius is not past it yet.
fn passable(solids: &dyn Solids, from: Vec3, to: Vec3, radius: f32, leaving: bool) -> Vec3 {
    if (to - from).length_squared() <= 0.25 * radius * radius {
        return to;
    }
    let mut to = [to];
    solids.sweep_points(&[from], &mut to, leaving);
    to[0]
}
