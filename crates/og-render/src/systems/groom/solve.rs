//! The guides' motion: Verlet steps at 120 Hz or finer with pinned roots,
//! each guide bends as the springy rod it is, then sweeps of length, contact
//! and self-contact constraints. The
//! same inputs give the same guides on every host; the solver never sees
//! the camera. Contacts are swept: a guide meets what crossed its nodes or
//! its edges within a substep, however thin or fast.

use super::grow::{GroomStyle, Root, Scalp};
use super::skin::{Apart, Skin};
use super::strands::StrandCoat;
use glam::{DMat4, DVec3, IVec3, Vec3};
use og_core::capsule::Capsule;
use og_env::air::Air;
use std::sync::Arc;

/// Constraint sweeps a substep; the last one only restores lengths.
const SWEEPS: usize = 6;

/// The guides solved together on a lane: they meet only where they are kept
/// apart ([`Separation`]).
pub(super) const LANE: usize = 16;

/// The least work a step wakes the lanes for, in nodes, those of guides kept
/// apart counted twice: a brow or a lash is solved sooner than they wake.
const WAKES: usize = 768;

/// A coat rests once nothing about a step has changed for this many and no
/// node went further in any than this share of a strand's width: contacts
/// that push against each other never quite stop.
const REST_STEPS: u32 = 8;
const REST_SHARE: f32 = 0.02;

/// How a human hair of 80 µm resists bending: its bending stiffness over its
/// mass a metre (m⁴/s²), E r² / 4 ρ of 4 GPa and 1300 kg/m³.
const HAIR: f32 = 1.23e-3;
/// What soaked hair that no longer drips holds, in its own weight, and how
/// much of its stiffness is left: keratin swells in water, to 1.8 GPa.
const HELD: f32 = 1.0;
const SOAKED: f32 = 0.45;
/// The steps its water is counted in: a coat at rest wakes at each.
const DROPS: f32 = 64.0;

/// How far a guide's nodes rise over its groomed shape, a mean and a share of
/// its length, before nothing holds it up any more.
const HELD_WITHIN: f32 = 0.05;

/// How much of what presses a hair on a contact holds it from sliding there:
/// the friction of hair on skin.
const FRICTION: f32 = 0.3;

/// A tied tip's mass over another node's as a guide springs back: it stays.
const TIED: f32 = 1e6;

/// A coat: its guides, simulated by [`Groom::step`], and the strands
/// around them ([`Groom::coat`]).
#[derive(Clone, Debug)]
pub struct Groom {
    coat: Arc<StrandCoat>,
    roots: Vec<Root>,
    /// Where each guide's tip is held; empty where they hang free.
    ties: Vec<Tie>,
    /// The skin it grows from, which it lies on.
    skin: Skin,
    /// Rest edges in their guide's root frame, and as the scalp turns them.
    edges: Vec<Vec3>,
    rest: Vec<Vec3>,
    /// The gravity it was groomed under, in the scalp's space.
    hang: Vec3,
    /// How far past its groomed shape each edge springs to so that `hang`
    /// leaves it there, in its guide's root frame and as the scalp turns it.
    lifts: Vec<Vec3>,
    lift: Vec<Vec3>,
    lengths: Vec<f32>,
    surface: Vec<Vec3>,
    guides: Vec<Vec3>,
    previous: Vec<Vec3>,
    /// How far each edge gives way to a pull on every node past it (s²).
    give: Vec<f32>,
    /// A single hair beside each guide, with nothing around it to hold it
    /// ([`Groom::float`]), and where it was a substep ago.
    loose: Vec<Vec3>,
    loose_before: Vec<Vec3>,
    drag: f32,
    /// How soaked each guide is, 0 dry to 1.
    water: Vec<f32>,
    separation: Option<Separation>,
    /// The contacts where the last step left them, in the scalp's space.
    capsules: Vec<Capsule>,
    /// Whether they only keep light off a coat that nothing steps.
    rests: bool,
    /// The scalp's space in the world at the last step.
    frame: Option<DMat4>,
    last_dt: f32,
    /// What the last step was given, and how many it has lain still under it.
    given: Option<(f32, GroomForces)>,
    still: u32,
    /// Whether the next step's motion is no motion ([`Groom::cut`]).
    cut: bool,
}

/// What moves a coat through one [`Groom::step`]: in the world where `frame`
/// places the scalp's space in it, else in the scalp's space.
#[derive(Clone, Debug, PartialEq)]
pub struct GroomForces {
    pub frame: Option<DMat4>,
    pub gravity: Vec3,
    /// The air it moves through, asked at each guide's root.
    pub air: Air,
    pub capsules: Vec<Capsule>,
}

/// Where a guide's tip is held: in the frame of the scalp's triangle nearest
/// it, from its first corner.
#[derive(Clone, Copy, Debug)]
struct Tie {
    on: Root,
    offset: Vec3,
}

impl Tie {
    /// Ties `tip` as it lies over `surface`, whose triangles are `corners`.
    fn new(tip: Vec3, corners: &[[u32; 3]], surface: &[Vec3]) -> Option<Tie> {
        let far = |on: &Root| {
            let [a, b, c] = on.corners.map(|i| surface[i as usize]);
            ((a + b + c) / 3.0).distance_squared(tip)
        };
        let on = (corners.iter())
            .map(|&corners| Root {
                corners,
                ..Root::default()
            })
            .filter(|on| on.frame(surface)[2] != Vec3::ZERO)
            .min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let from = tip - on.position(surface);
        let offset = Vec3::from(on.frame(surface).map(|axis| from.dot(axis)));
        Some(Tie { on, offset })
    }

    fn position(&self, surface: &[Vec3]) -> Vec3 {
        let [x, y, z] = self.on.frame(surface);
        let o = self.offset;
        self.on.position(surface) + x * o.x + y * o.y + z * o.z
    }
}

/// A contact's way through one substep, and the box around it.
struct Obstacle {
    start: Capsule,
    end: Capsule,
    /// How far it goes, and how far something may go past it from the front
    /// and still be nearer its front than its back.
    travel: f32,
    radius: f32,
    lo: Vec3,
    hi: Vec3,
}

impl Groom {
    pub(super) fn at_rest(
        coat: StrandCoat,
        roots: Vec<Root>,
        edges: Vec<Vec3>,
        scalp: &Scalp,
        style: &GroomStyle,
    ) -> Result<Groom, String> {
        let nodes = roots.len() * (coat.segments as usize + 1);
        let lengths: Vec<_> = edges.iter().map(|e| e.length()).collect();
        let give: Vec<_> = (lengths.chunks_exact(coat.segments as usize))
            .flat_map(|guide| give(guide, style.stiffness))
            .collect();
        let mut groom = Groom {
            rest: edges.clone(),
            hang: style.hang.unwrap_or(Vec3::ZERO),
            lifts: vec![Vec3::ZERO; edges.len()],
            lift: vec![Vec3::ZERO; edges.len()],
            give,
            lengths,
            guides: vec![Vec3::ZERO; nodes],
            previous: vec![Vec3::ZERO; nodes],
            loose: vec![Vec3::ZERO; nodes],
            loose_before: vec![Vec3::ZERO; nodes],
            separation: (style.separation > 0.0)
                .then(|| Separation::new(nodes, coat.segments as usize + 1, style.separation)),
            skin: Skin::new(
                &scalp.indices,
                &scalp.positions,
                &roots,
                coat.segments as usize + 1,
            ),
            coat: Arc::new(coat),
            water: vec![0.0; roots.len()],
            roots,
            ties: Vec::new(),
            edges,
            surface: scalp.positions.clone(),
            drag: style.drag,
            capsules: Vec::new(),
            rests: false,
            frame: None,
            last_dt: 0.0,
            given: None,
            still: 0,
            cut: false,
        };
        groom.reset(None)?;
        groom.hold();
        if style.tied {
            let stride = groom.coat.segments as usize + 1;
            let tips = groom.guides.iter().skip(stride - 1).step_by(stride);
            groom.ties = tips
                .map(|&tip| Tie::new(tip, scalp.indices.as_chunks().0, &groom.surface))
                .collect::<Option<_>>()
                .ok_or("the scalp has no triangle to tie hair over")?;
        }
        Ok(groom)
    }

    /// Finds what holds the groomed shape up: the weight past each edge no
    /// longer turns it. What pulls along a hanging edge is left, which swings
    /// it back. Hair that does not resist bending cannot be held.
    fn hold(&mut self) {
        let segments = self.coat.segments as usize;
        for (i, e) in self.rest.iter().enumerate() {
            if self.hang == Vec3::ZERO || !self.give[i].is_finite() {
                continue;
            }
            let along = e.normalize_or_zero();
            let turns = self.hang - along * along.dot(self.hang).max(0.0);
            let lift = -turns * (self.give[i] * (segments - i % segments) as f32);
            let frame = self.roots[i / segments].frame(&self.surface);
            self.lift[i] = lift;
            self.lifts[i] = frame.map(|axis| axis.dot(lift)).into();
        }
    }

    pub fn coat(&self) -> &Arc<StrandCoat> {
        &self.coat
    }

    /// The guides' points from root to tip, `segments + 1` a guide.
    pub fn guides(&self) -> &[Vec3] {
        &self.guides
    }

    /// The way out of the skin under each of the guides' points, zero for one
    /// well off it, and how far past where hair lies on it the point is.
    pub(super) fn over(&self) -> impl Iterator<Item = (Vec3, f32)> {
        (self.guides.iter().enumerate()).map(|(i, p)| self.skin.over(i, *p))
    }

    /// The single hairs' points beside the guides', as many.
    pub fn loose(&self) -> &[Vec3] {
        &self.loose
    }

    /// The scalp's vertices as last given.
    pub fn surface(&self) -> &[Vec3] {
        &self.surface
    }

    pub fn capsules(&self) -> &[Capsule] {
        &self.capsules
    }

    pub fn water(&self) -> &[f32] {
        &self.water
    }

    /// Soaks each guide by what `wet` answers for its root: its hair hangs
    /// heavier and softer, moves less with the air and gathers into locks.
    /// Whether any of it changed.
    pub fn soak(&mut self, wet: impl Fn(Vec3) -> f32) -> bool {
        let mut changed = false;
        for (root, water) in self.roots.iter().zip(&mut self.water) {
            let now = (wet(root.position(&self.surface)).clamp(0.0, 1.0) * DROPS).round() / DROPS;
            changed |= now != *water;
            *water = now;
        }
        if changed {
            self.still = 0;
        }
        changed
    }

    /// Lies over `capsules` as it is, for a coat nothing steps: they keep
    /// light off it, and move none of its strands.
    pub fn rest_on(&mut self, capsules: Vec<Capsule>) {
        self.capsules = capsules;
        self.rests = true;
    }

    /// Whether the coat lies over its contacts as it is.
    pub(crate) fn rests(&self) -> bool {
        self.rests
    }

    /// Moves the scalp and turns the rest edges with it. Changes nothing
    /// where it refuses.
    fn bind(&mut self, surface: &[Vec3]) -> Result<(), String> {
        if surface.len() != self.surface.len() || !surface.iter().all(|p| p.is_finite()) {
            return Err(format!(
                "positions needs the scalp's {} vertices, all finite",
                self.surface.len()
            ));
        }
        let frames: Vec<_> = self.roots.iter().map(|r| r.frame(surface)).collect();
        let mut under = self.ties.iter().map(|t| t.on.frame(surface));
        if frames.iter().any(|f| f[2] == Vec3::ZERO) || under.any(|f| f[2] == Vec3::ZERO) {
            return Err("a triangle a guide is held by has collapsed".into());
        }
        self.surface.copy_from_slice(surface);
        let segments = self.coat.segments as usize;
        for (i, [x, y, z]) in (0..self.edges.len()).map(|i| (i, frames[i / segments])) {
            let turned = |e: Vec3| x * e.x + y * e.y + z * e.z;
            self.rest[i] = turned(self.edges[i]);
            self.lift[i] = turned(self.lifts[i]);
        }
        Ok(())
    }

    /// Returns to the rest pose on `surface` (`None`: where it is), at rest.
    pub fn reset(&mut self, surface: Option<&[Vec3]>) -> Result<(), String> {
        let here = self.surface.clone();
        self.bind(surface.unwrap_or(&here))?;
        self.skin.reset(&self.surface);
        let segments = self.coat.segments as usize;
        for (g, root) in self.roots.iter().enumerate() {
            let guide = &mut self.guides[g * (segments + 1)..][..segments + 1];
            guide[0] = root.position(&self.surface);
            for j in 0..segments {
                guide[j + 1] = guide[j] + self.rest[g * segments + j];
            }
            if let Some(tie) = self.ties.get(g) {
                guide[segments] = tie.position(&self.surface);
            }
        }
        self.skin.follow(&self.surface, 1.0, &self.guides, 1.0);
        self.previous.copy_from_slice(&self.guides);
        self.loose.copy_from_slice(&self.guides);
        self.loose_before.copy_from_slice(&self.guides);
        self.last_dt = 0.0;
        self.given = None;
        self.still = 0;
        self.cut = false;
        self.capsules.clear();
        self.frame = None;
        Ok(())
    }

    /// Moves what the coat remembers of the world by `d`: its zero moved.
    pub fn shift(&mut self, d: DVec3) {
        if let Some(frame) = &mut self.frame {
            frame.w_axis += d.extend(0.0);
        }
    }

    /// Says that the scalp and its entity get to where the next step has them by
    /// no motion: a teleport, or an animation that was cut. The hair goes with
    /// them as it hangs, and as fast as it swung.
    pub fn cut(&mut self) {
        self.cut = true;
        self.still = 0;
    }

    /// The guides that pass through a piece of the scalp theirs is not joined to.
    pub fn apart(&self) -> Option<Apart> {
        let segments = self.coat.segments as usize;
        self.skin.apart(|i| {
            let long = self.lengths[i * segments..][..segments].iter().sum();
            (self.roots[i].position(&self.surface), long)
        })
    }

    /// The scalp's space in the world at the last step.
    pub fn frame(&self) -> Option<DMat4> {
        self.frame
    }

    /// Takes each guide along with its root, which lay on `before`.
    fn jump(&mut self, before: &[Vec3]) {
        let stride = self.coat.segments as usize + 1;
        let at = |root: &Root, surface: &[Vec3]| {
            let turn = glam::Mat3::from_cols_array_2d(&root.frame(surface).map(|a| a.to_array()));
            (turn, root.position(surface))
        };
        let ways: Vec<_> = (self.roots.iter())
            .map(|root| {
                let ((was, from), (now, to)) = (at(root, before), at(root, &self.surface));
                let turn = now * was.transpose();
                (turn, to - turn * from)
            })
            .collect();
        let moved = |i: usize, p: Vec3| ways[i / stride].0 * p + ways[i / stride].1;
        for points in [
            &mut self.guides,
            &mut self.previous,
            &mut self.loose,
            &mut self.loose_before,
        ] {
            for (i, p) in points.iter_mut().enumerate() {
                *p = moved(i, *p);
            }
        }
        self.skin.jump(&self.surface, moved);
    }

    /// Goes on from where the guides and contacts were in the world: seen
    /// from the scalp's space at `frame`, they stay behind as it moves.
    fn carry(&mut self, frame: Option<DMat4>) {
        if let (Some(old), Some(new)) = (self.frame, frame)
            && old != new
        {
            let back = new.inverse() * old;
            let moved = |p: &mut Vec3| *p = back.transform_point3(p.as_dvec3()).as_vec3();
            self.guides.iter_mut().for_each(moved);
            self.previous.iter_mut().for_each(moved);
            self.loose.iter_mut().for_each(moved);
            self.loose_before.iter_mut().for_each(moved);
            self.skin.points().for_each(moved);
            for c in &mut self.capsules {
                moved(&mut c.a);
                moved(&mut c.b);
            }
        }
        self.frame = frame;
    }

    /// Advances the guides by `dt` seconds, on `surface` where it moved. A
    /// coat at rest stays exactly where it is until something changes, so
    /// nothing is solved, uploaded or expanded for it.
    pub fn step(
        &mut self,
        dt: f32,
        surface: Option<&[Vec3]>,
        forces: GroomForces,
    ) -> Result<(), String> {
        let given = Some((dt, forces.clone()));
        if self.given != given || surface.is_some_and(|s| s != self.surface) {
            self.still = 0;
        } else if self.still >= REST_STEPS {
            return Ok(());
        }
        let GroomForces {
            frame,
            mut gravity,
            air,
            mut capsules,
        } = forces;
        if !(dt > 0.0 && dt <= 0.1) || !gravity.is_finite() || !air.wind.is_finite() {
            return Err("dt must lie in (0, 0.1], gravity and wind be finite".into());
        }
        if capsules.iter().any(|c| {
            !(c.a.is_finite() && c.b.is_finite())
                || [c.radius_a, c.radius_b]
                    .iter()
                    .any(|r| !(*r >= 0.0 && r.is_finite()))
        }) {
            return Err("a capsule needs finite ends and a radius of at least 0".into());
        }
        let mut size = 1.0;
        if let Some(frame) = frame {
            let inverse = frame.inverse();
            if !frame.is_finite() || !inverse.is_finite() {
                return Err("the entity's world matrix is not finite or has no size".into());
            }
            let scale = frame.to_scale_rotation_translation().0.abs().max_element() as f32;
            size = scale;
            let vector = |v: Vec3| inverse.transform_vector3(v.as_dvec3()).as_vec3();
            let point = |p: Vec3| inverse.transform_point3(p.as_dvec3()).as_vec3();
            gravity = vector(gravity);
            for c in &mut capsules {
                *c = Capsule {
                    a: point(c.a),
                    b: point(c.b),
                    radius_a: c.radius_a / scale,
                    radius_b: c.radius_b / scale,
                };
            }
        }
        let cut = self.cut.then(|| self.surface.clone());
        if let Some(surface) = surface {
            self.bind(surface)?;
        }
        self.given = given;
        match cut {
            Some(before) => {
                self.jump(&before);
                self.frame = frame;
                self.capsules.clone_from(&capsules);
                self.cut = false;
            }
            None => self.carry(frame),
        }
        let start = (self.guides.clone(), self.loose.clone());
        let before = std::mem::replace(&mut self.capsules, capsules);
        let before = if before.len() == self.capsules.len() {
            before
        } else {
            self.capsules.clone()
        };
        let steps = (dt * 120.0).ceil();
        let h = dt / steps;
        let push = self.pushes(gravity, &air, h);
        // It holds against as much of the gravity it was groomed under as there
        // is now: none on a head lying on its side. Water adds to the weight and
        // softens the hair, and leaves the shape it springs to.
        let like = gravity.dot(self.hang).max(0.0) / self.hang.length_squared().max(1e-12);
        let held = like * size.powi(4) / (1.0 + self.drag * h);
        // On the lanes for the whole step: each part is too short to leave
        // them and wake them again.
        let work = self.guides.len() * if self.separation.is_some() { 2 } else { 1 };
        og_lanes::install_from(og_lanes::Site::Groom, work, WAKES, |_| {
            for tick in 0..steps as u32 {
                let keep = if self.last_dt > 0.0 {
                    h / self.last_dt
                } else {
                    1.0
                };
                self.last_dt = h;
                let obstacles =
                    self.obstacles(&before, tick as f32 / steps, (tick + 1) as f32 / steps);
                let share = 1.0 / (steps - tick as f32);
                self.advance(keep, &push, share);
                // A rod's sag grows with the fourth power of its length.
                self.bend(size.powi(4) / (h * h), held);
                self.skin.follow(&self.surface, share, &self.guides, size);
                if let Some(s) = &mut self.separation {
                    s.gather(&self.guides);
                }
                for sweep in 0..SWEEPS {
                    let last = sweep + 1 == SWEEPS;
                    // Alternate with length projection: a push along the strand
                    // would otherwise be undone before it could part the locks.
                    if !last && let Some(s) = &self.separation {
                        s.apply(&mut self.guides);
                    }
                    // Every other sweep, the last too, keeps the edges out as well.
                    self.sweep(last, sweep % 2 == 1, &obstacles);
                }
                self.float(keep, h, gravity, HAIR / size.powi(4), &push);
            }
        });
        let near = (REST_SHARE * self.coat.width).powi(2);
        let mut moves = (self.guides.iter().zip(&start.0)).chain(self.loose.iter().zip(&start.1));
        let lies = moves.all(|(a, b)| a.distance_squared(*b) <= near);
        self.still = if lies { self.still + 1 } else { 0 };
        Ok(())
    }

    /// What a substep of `h` seconds adds to the way of each guide's nodes, in
    /// the scalp's space, by `gravity` and the air at its root, and how much
    /// of their own way it leaves them. What water a hair holds the air has to
    /// move with it.
    fn pushes(&self, gravity: Vec3, air: &Air, h: f32) -> Vec<(Vec3, f32)> {
        let world = self.frame.map(|f| (f, f.inverse()));
        let blown = |root: &Root| {
            let at = root.position(&self.surface);
            let Some((frame, inverse)) = world else {
                return air.at(at);
            };
            let u = air.at(frame.transform_point3(at.as_dvec3()).as_vec3());
            inverse.transform_vector3(u.as_dvec3()).as_vec3()
        };
        let push = |(root, water): (&Root, &f32)| {
            let drag = self.drag / (1.0 + HELD * water);
            let damping = 1.0 / (1.0 + drag * h);
            ((gravity + blown(root) * drag) * (h * h * damping), damping)
        };
        self.roots.iter().zip(&self.water).map(push).collect()
    }

    /// One Verlet step, each guide's nodes going its `push` further; the roots
    /// and tied tips go `share` of the way to where the scalp has them.
    fn advance(&mut self, keep: f32, push: &[(Vec3, f32)], share: f32) {
        let stride = self.coat.segments as usize + 1;
        let guides = self.guides.chunks_exact_mut(stride);
        let previous = self.previous.chunks_exact_mut(stride);
        for (((guide, before), root), (push, damping)) in
            guides.zip(previous).zip(&self.roots).zip(push)
        {
            let keep = keep * damping;
            before[0] = guide[0];
            guide[0] = guide[0].lerp(root.position(&self.surface), share);
            for (p, q) in guide.iter_mut().zip(before).skip(1) {
                let now = *p;
                *p = now + (now - *q) * keep + *push;
                *q = now;
            }
        }
        for (g, tie) in self.ties.iter().enumerate() {
            let tip = (g + 1) * stride - 1;
            let held = self.previous[tip];
            self.guides[tip] = held.lerp(tie.position(&self.surface), share);
        }
    }

    /// Springs every guide back towards its groomed shape, all of its nodes at
    /// once: the implicit step of a chain whose edges give way by `give`,
    /// `rate` of it in this step, and held up by `held` of its lift. What rises
    /// over its groomed shape loses that: hair weighs nothing to a head that
    /// falls, and a lift that stayed would throw it up. Solved from the tip to the
    /// root and back.
    fn bend(&mut self, rate: f32, held: f32) {
        let segments = self.coat.segments as usize;
        let up = -self.hang.normalize_or_zero();
        let tied = !self.ties.is_empty();
        let mut chain = vec![(0.0, Vec3::ZERO); segments];
        let guides = self.guides.chunks_exact_mut(segments + 1);
        let rest = (self.rest.chunks_exact(segments)).zip(self.lift.chunks_exact(segments));
        let shapes = rest.zip(self.lengths.chunks_exact(segments));
        let give = self.give.chunks_exact(segments).zip(&self.water);
        for ((guide, ((rest, lift), lengths)), (give, water)) in guides.zip(shapes).zip(give) {
            let rate = rate * (1.0 + HELD * water) / (1.0 - (1.0 - SOAKED) * water);
            let (mut at, mut over) = (guide[0], 0.0);
            for (p, e) in guide[1..].iter().zip(rest) {
                at += *e;
                over += (*p - at).dot(up);
            }
            let whole = lengths.iter().sum::<f32>() * segments as f32;
            let risen = (over / (HELD_WITHIN * whole)).clamp(0.0, 1.0);
            let held = held * (1.0 - risen * risen * (3.0 - 2.0 * risen));
            let edges = || rest.iter().zip(lift).map(|(e, l)| *e + *l * held);
            // From here on nodes are ways from where the held shape has them.
            let mut at = guide[0];
            for (p, e) in guide[1..].iter_mut().zip(edges()) {
                at += e;
                *p -= at;
            }
            // What an edge carries: how many nodes past it follow it, and
            // the sum of their ways.
            let held = if tied { TIED } else { 0.0 };
            let (mut mass, mut way) = (held, guide[segments] * held);
            for j in (0..segments).rev() {
                (mass, way) = (mass + 1.0, way + guide[j + 1]);
                let held = 1.0 / (1.0 + give[j] * rate * mass);
                chain[j] = (held, way * ((1.0 - held) / mass));
                (mass, way) = (mass * held, way * held);
            }
            let (mut at, mut from) = (guide[0], Vec3::ZERO);
            for ((p, e), (held, free)) in guide[1..].iter_mut().zip(edges()).zip(&chain) {
                at += e;
                from = *free + from * *held;
                *p = at + from;
            }
        }
    }

    /// One step of the single hairs: each hangs beside its guide as a
    /// pendulum of its own length and springs back as the rod it is, so it
    /// lags where the lock starts, swings past where it stops and gives way to
    /// the wind the lock withstands. `spring` is a hair's [`HAIR`] here, `push`
    /// the guides' ([`Groom::pushes`]).
    fn float(&mut self, keep: f32, h: f32, gravity: Vec3, spring: f32, push: &[(Vec3, f32)]) {
        let segments = self.coat.segments as usize;
        let guides = self.guides.chunks_exact(segments + 1);
        let loose = self.loose.chunks_exact_mut(segments + 1);
        let before = self.loose_before.chunks_exact_mut(segments + 1);
        let lengths = self.lengths.chunks_exact(segments);
        let tied = !self.ties.is_empty();
        let hairs = guides.zip(loose).zip(before).zip(lengths).zip(push);
        for ((((guide, loose), before), lengths), (push, damping)) in hairs {
            // (What gravity does to it is its pull back to where it hangs.)
            let push = *push - gravity * (h * h * damping);
            let keep = keep * damping;
            (before[0], loose[0]) = (loose[0], guide[0]);
            let mut passed = 0.0;
            let whole: f32 = lengths.iter().sum();
            for j in 1..=segments {
                if tied && j == segments {
                    (before[j], loose[j]) = (loose[j], guide[j]);
                    break;
                }
                passed += lengths[j - 1];
                // A tied one swings from its nearer end.
                let hung = if tied {
                    passed.min(whole - passed)
                } else {
                    passed
                };
                // The slowest a pendulum and a rod held at one end swing.
                let pull = h * h * (gravity.length() / hung + 12.4 * spring / hung.powi(4));
                let now = loose[j];
                let free = now + (now - before[j]) * keep + push;
                let at = (free + guide[j] * pull) / (1.0 + pull);
                // Its length is kept from the root outwards, and what that
                // moves its past moves too, as in the guides' last sweep.
                let edge = (at - loose[j - 1]).normalize_or(guide[j] - guide[j - 1]);
                let kept = loose[j - 1] + edge * lengths[j - 1];
                before[j] = now + (kept - at);
                loose[j] = kept;
            }
        }
    }

    /// The contacts from `t0` to `t1` of the way from `before` to where they
    /// are.
    fn obstacles(&self, before: &[Capsule], t0: f32, t1: f32) -> Vec<Obstacle> {
        let clearance = 0.5 * self.coat.width;
        before
            .iter()
            .zip(&self.capsules)
            .map(|(&a, &b)| {
                let (start, end) = (a.interpolate(b, t0), a.interpolate(b, t1));
                let reach = [start.radius_a, start.radius_b, end.radius_a, end.radius_b]
                    .into_iter()
                    .fold(0.0, f32::max)
                    + clearance;
                let far = |a: Vec3, b: Vec3, ra: f32, rb: f32| a.distance(b) + (ra - rb).abs();
                Obstacle {
                    start,
                    end,
                    travel: far(start.a, end.a, start.radius_a, end.radius_a).max(far(
                        start.b,
                        end.b,
                        start.radius_b,
                        end.radius_b,
                    )),
                    radius: end.radius_a.min(end.radius_b),
                    lo: start.a.min(start.b).min(end.a).min(end.b) - reach,
                    hi: start.a.max(start.b).max(end.a).max(end.b) + reach,
                }
            })
            .collect()
    }

    /// One pass from every root to its tip.
    fn sweep(&mut self, last: bool, edges: bool, obstacles: &[Obstacle]) {
        let segments = self.coat.segments as usize;
        let clearance = 0.5 * self.coat.width;
        // A tied guide has no free end to pass its length on to.
        let tied = !self.ties.is_empty();
        let last = last && !tied;
        let nodes = LANE * (segments + 1);
        let guides = self.guides.chunks_mut(nodes);
        let previous = self.previous.chunks_mut(nodes);
        let mut lanes: Vec<_> = guides.zip(previous).enumerate().collect();
        let (all_rest, all_lengths, skin) = (&self.rest, &self.lengths, &self.skin);
        og_lanes::for_each_mut(
            og_lanes::Site::Groom,
            &mut lanes,
            1,
            |(lane, (guides, previous))| {
                let guides = guides.chunks_exact_mut(segments + 1);
                let previous = previous.chunks_exact_mut(segments + 1);
                for (g, (guide, before)) in (*lane * LANE..).zip(guides.zip(previous)) {
                    let rest = &all_rest[g * segments..][..segments];
                    let lengths = &all_lengths[g * segments..][..segments];
                    let mut from = before[0];
                    let tip = guide[segments];
                    for j in 1..=segments {
                        let (a, b) = (guide[j - 1], guide[j]);
                        let rest = rest[j - 1];
                        // The last sweep propagates exact lengths outward from the
                        // pinned root.
                        let edge = b - a;
                        let length = edge.length();
                        let edge = if length > 0.0 {
                            edge * (lengths[j - 1] / length)
                        } else {
                            rest
                        };
                        let alone = j == 1 || last;
                        let shift = (a + edge - b) * if alone { 1.0 } else { 0.5 };
                        if !alone {
                            let held = tied && j == segments;
                            guide[j - 1] = a - shift * if held { 2.0 } else { 1.0 };
                        }
                        let start = before[j];
                        // Final length cleanup moves only the child. Transport its
                        // history too, or this one-sided correction pumps energy
                        // into the free end of a long chain even in still air.
                        if last {
                            before[j] += shift;
                        }
                        let mut ends = [guide[j - 1], b + shift];
                        for k in usize::from(alone)..2 {
                            let i = g * (segments + 1) + j - 1 + k;
                            if let Some((push, carried)) = skin.push(i, ends[k]) {
                                ends[k] = hold(ends[k] + push, [from, start][k] + carried, push);
                            }
                        }
                        let mut reach = span([from, start], ends);
                        for o in obstacles {
                            if reach[0].cmpgt(o.hi).any() || reach[1].cmplt(o.lo).any() {
                                continue;
                            }
                            clear(o, [from, start], &mut ends, alone, edges, clearance);
                            reach = span([from, start], ends);
                        }
                        [guide[j - 1], guide[j]] = ends;
                        from = start;
                    }
                    if tied {
                        guide[segments] = tip;
                    }
                }
            },
        );
    }
}

/// How far each edge of a guide gives way to a pull on every node past it, a
/// node's mass being 1: as much as a rod of its length, held at the root and
/// bent by its own weight, has turned there. So a hair sags as far in 4 edges
/// as in 40, a short one hardly and a long one until it hangs.
fn give(lengths: &[f32], stiffness: f32) -> impl Iterator<Item = f32> {
    let whole: f32 = lengths.iter().sum();
    let count = lengths.len();
    let soft = (1.0 - stiffness) / (3.0 * stiffness * HAIR);
    let mut passed = 0.0;
    lengths.iter().enumerate().map(move |(j, length)| {
        let left = whole - passed - 0.5 * length;
        passed += length;
        length * (whole.powi(3) - left.powi(3)) * soft / (6.0 * (count - j) as f32)
    })
}

/// The box around an edge that went from `from` to `to`.
fn span(from: [Vec3; 2], to: [Vec3; 2]) -> [Vec3; 2] {
    [
        from[0].min(from[1]).min(to[0]).min(to[1]),
        from[0].max(from[1]).max(to[0]).max(to[1]),
    ]
}

/// Moves an edge that went from `from` to `to` in a substep out of what it
/// met on the way: its far end, and its near one too unless it is `held`.
/// Only what goes further than a contact's radius can pass through it, so
/// the rest looks at where it ends alone.
/// Without `edge` only its far end is looked at.
fn clear(
    o: &Obstacle,
    from: [Vec3; 2],
    to: &mut [Vec3; 2],
    held: bool,
    edge: bool,
    clearance: f32,
) {
    let free = *to;
    part(o, from, to, held, edge, clearance);
    for k in usize::from(held)..2 {
        let at = o.end.surface(to[k], clearance).2;
        let carried = (o.end.a - o.start.a).lerp(o.end.b - o.start.b, at);
        to[k] = hold(to[k], from[k] + carried, to[k] - free[k]);
    }
}

/// Where what `push`ed a point out to `to` holds it from sliding, on a contact
/// that would have carried it to `rest`.
fn hold(to: Vec3, rest: Vec3, push: Vec3) -> Vec3 {
    let pressed = push.length();
    if pressed <= 0.0 {
        return to;
    }
    let slip = (to - rest).reject_from_normalized(push / pressed);
    let slid = slip.length();
    if slid <= 0.0 {
        return to;
    }
    to - slip * (FRICTION * pressed / slid).min(1.0)
}

/// [`clear`] without friction.
fn part(o: &Obstacle, from: [Vec3; 2], to: &mut [Vec3; 2], held: bool, edge: bool, clearance: f32) {
    let travel = (to[0].distance_squared(from[0])).max(to[1].distance_squared(from[1]));
    let fast = o.travel + travel.sqrt() > o.radius;
    let swept = if fast {
        o.start.sweep(o.end, from[1], to[1], clearance)
    } else {
        None
    };
    if let Some((p, _)) = swept {
        to[1] = p;
    } else {
        let (gap, normal, _) = o.end.surface(to[1], clearance);
        if gap < 0.0 {
            to[1] -= normal * gap;
        } else if !fast && gap * gap > to[0].distance_squared(to[1]) {
            return;
        }
    }
    if !edge {
        return;
    }
    let inside = |to: [Vec3; 2]| o.end.sweep_edge(o.end, to, to, clearance);
    let mut hit = if fast {
        o.start.sweep_edge(o.end, from, *to, clearance)
    } else {
        None
    }
    .or_else(|| inside(*to));
    // A turned edge meets the capsule elsewhere along itself: look again.
    for _ in 0..3 {
        let Some((s, normal, depth)) = hit else {
            break;
        };
        if held {
            // Turn the edge about its near end, as far as it reaches. How
            // deep that end lies (a root on the scalp) no turn can change.
            let depth = depth + o.end.surface(to[0], clearance).0.min(0.0);
            if depth <= 1e-6 {
                break;
            }
            let length = to[0].distance(to[1]);
            let goal = to[0].lerp(to[1], s).dot(normal) + depth;
            for _ in 0..4 {
                let short = goal - to[0].lerp(to[1], s).dot(normal);
                if short < 1e-6 {
                    break;
                }
                let far = to[1] + normal * (short / s.max(0.25));
                to[1] = to[0] + (far - to[0]).normalize_or_zero() * length;
            }
        } else {
            let push = normal * (depth / ((1.0 - s) * (1.0 - s) + s * s));
            to[0] += push * (1.0 - s);
            to[1] += push * s;
        }
        hit = inside(*to);
    }
}

/// `p` moved out of the capsules it is in.
pub(super) fn outside(mut p: Vec3, capsules: &[Capsule], clearance: f32) -> Vec3 {
    for c in capsules {
        let (gap, normal, _) = c.surface(p, clearance);
        if gap < 0.0 {
            p -= normal * gap;
        }
    }
    p
}

/// `edge` moved out of the capsules it is in, with its far end first; a `held`
/// near end stays.
pub(super) fn outside_edge(
    [mut a, b]: [Vec3; 2],
    held: bool,
    capsules: &[Capsule],
    clearance: f32,
) -> [Vec3; 2] {
    let mut b = outside(b, capsules, clearance);
    for c in capsules {
        let Some((s, normal, depth)) = c.sweep_edge(*c, [a, b], [a, b], clearance) else {
            continue;
        };
        if held {
            b += normal * (depth / s.max(0.25));
        } else {
            let push = normal * (depth / ((1.0 - s) * (1.0 - s) + s * s));
            a += push * (1.0 - s);
            b += push * s;
        }
    }
    [a, b]
}

/// Keeps the moving nodes of different guides `gap` apart. `gather` lists
/// the pairs within twice that once a substep, through a hashed grid;
/// `apply` then relaxes the list between the length sweeps, whose
/// corrections are smaller than the spare gap. Adjacent segments of the same
/// guide belong together; only different locks repel one another.
#[derive(Clone, Debug)]
struct Separation {
    stride: usize,
    gap: f32,
    /// The last node entered in each bucket, the one entered before each
    /// node, and each node's cell.
    head: Vec<u32>,
    next: Vec<u32>,
    cell: Vec<IVec3>,
    pairs: Vec<[u32; 2]>,
}

const NONE: u32 = u32::MAX;

/// A cell and those around it.
const NEAR: [IVec3; 27] = {
    let mut near = [IVec3::ZERO; 27];
    let mut i = 0;
    while i < 27 {
        let n = i as i32;
        near[i] = IVec3::new(n / 9 - 1, n / 3 % 3 - 1, n % 3 - 1);
        i += 1;
    }
    near
};

impl Separation {
    fn new(nodes: usize, stride: usize, gap: f32) -> Self {
        Separation {
            stride,
            gap,
            head: vec![NONE; (2 * nodes).next_power_of_two()],
            next: vec![NONE; nodes],
            cell: vec![IVec3::ZERO; nodes],
            pairs: Vec::new(),
        }
    }

    fn bucket(&self, c: IVec3) -> usize {
        let h = c.x.wrapping_mul(73_856_093)
            ^ c.y.wrapping_mul(19_349_663)
            ^ c.z.wrapping_mul(83_492_791);
        let h = h as u32;
        (h ^ (h >> 15)) as usize & (self.head.len() - 1)
    }

    fn gather(&mut self, p: &[Vec3]) {
        let reach = 2.0 * self.gap;
        self.head.fill(NONE);
        // From the last, so a cell lists its first guides first. (Roots are pinned.)
        for i in (0..p.len()).rev().filter(|i| i % self.stride != 0) {
            self.cell[i] = (p[i] / reach).floor().as_ivec3();
            let bucket = self.bucket(self.cell[i]);
            self.next[i] = std::mem::replace(&mut self.head[bucket], i as u32);
        }
        // Each guide looks for those before it.
        let nodes = LANE * self.stride;
        let lanes: Vec<_> = (0..p.len()).step_by(nodes).collect();
        let pairs = og_lanes::map(og_lanes::Site::Groom, &lanes, 1, |&first| {
            let mut pairs = Vec::new();
            for i in first..(first + nodes).min(p.len()) {
                let base = i - i % self.stride;
                if i == base {
                    continue;
                }
                for near in NEAR {
                    let near = self.cell[i].wrapping_add(near);
                    let found = pairs.len();
                    let mut k = self.head[self.bucket(near)] as usize;
                    while k < base {
                        if self.cell[k] == near && p[i].distance_squared(p[k]) < reach * reach {
                            pairs.push([i as u32, k as u32]);
                        }
                        k = self.next[k] as usize;
                    }
                    // The guide next before it goes first.
                    pairs[found..].reverse();
                }
            }
            pairs
        });
        self.pairs.clear();
        self.pairs.extend(pairs.iter().flatten());
    }

    fn apply(&self, p: &mut [Vec3]) {
        for &[i, j] in &self.pairs {
            let delta = p[i as usize] - p[j as usize];
            let square = delta.length_squared();
            if square >= self.gap * self.gap {
                continue;
            }
            let d = square.sqrt();
            let away = if d > 0.0 { delta / d } else { Vec3::Y };
            let push = away * (0.5 * (self.gap - d));
            p[i as usize] += push;
            p[j as usize] -= push;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scalp;
    use glam::DQuat;

    /// One guide hanging 0.4 m down from the origin in `segments` edges.
    fn lock(segments: u32, drag: f32) -> Groom {
        hair(0.4, segments, 0.0, drag)
    }

    /// One guide of `length` standing down from the origin.
    fn hair(length: f32, segments: u32, stiffness: f32, drag: f32) -> Groom {
        let scalp = Scalp {
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Z],
            indices: vec![0, 1, 2],
            colors: vec![],
        };
        Groom::new(&scalp, &style(length, segments, stiffness, drag)).unwrap()
    }

    fn style(length: f32, segments: u32, stiffness: f32, drag: f32) -> GroomStyle {
        GroomStyle {
            seed: 1,
            guides: 1,
            strands: 1,
            segments,
            length,
            width: 0.001,
            clump: 0.0,
            curl: 0.0,
            turns: 0.0,
            comb: Vec3::ZERO,
            flow: vec![],
            lengths: vec![],
            tip_colors: vec![],
            tip_start: 0.0,
            density: vec![],
            roots: vec![Vec3::new(0.0, 0.0, 0.0)],
            edges: vec![Vec3::new(0.0, 0.0, length / segments as f32); segments as usize],
            stiffness,
            drag,
            separation: 0.0,
            hang: None,
            tied: false,
        }
    }

    fn forces(frame: Option<DMat4>, capsules: Vec<Capsule>) -> GroomForces {
        GroomForces {
            frame,
            gravity: Vec3::new(0.0, -9.81, 0.0),
            air: Air::default(),
            capsules,
        }
    }

    /// A head of 220 guides that turns for `ticks`, its hair kept apart.
    fn turned(ticks: u32) -> Groom {
        let scalp = crate::systems::groom::skin::tests::dome(0.095, 40, 14);
        let head = GroomStyle {
            guides: 220,
            separation: 0.003,
            edges: vec![],
            roots: vec![],
            ..style(0.27, 16, 0.25, 4.0)
        };
        let mut groom = Groom::new(&scalp, &head).unwrap();
        for tick in 0..ticks {
            let yaw = (f64::from(tick) * 0.05).sin() * 0.7;
            let shoulders = Capsule {
                a: Vec3::new(-0.15, -0.2, -0.015),
                b: Vec3::new(0.15, -0.2, -0.015),
                radius_a: 0.05,
                radius_b: 0.05,
            };
            let turn = DMat4::from_quat(DQuat::from_rotation_y(yaw));
            let f = forces(Some(turn), vec![shoulders, finger(0.05, -0.13)]);
            groom.step(1.0 / 60.0, None, f).unwrap();
        }
        groom
    }

    /// Its lanes never show: a coat ends exactly where it does on one thread.
    #[test]
    fn a_coat_moves_the_same_on_one_thread() {
        let calls = og_lanes::calls_here();
        let lanes = turned(60);
        assert!(og_lanes::threads() < 2 || og_lanes::calls_here() > calls);
        let alone = og_lanes::with_enabled(false, || turned(60));
        // Everything the renderer draws it from.
        let [lanes, alone] = [lanes, alone].map(|g| crate::strands::points(&g).vertices);
        assert!(lanes == alone);
    }

    /// A finger along z, across the lock at height `y`.
    fn finger(x: f32, y: f32) -> Capsule {
        Capsule {
            a: Vec3::new(x, y, -0.2),
            b: Vec3::new(x, y, 0.2),
            radius_a: 0.005,
            radius_b: 0.005,
        }
    }

    /// The finger starts clear of the hair and is 12 times its own radius
    /// further a substep later, so it is never inside the hair at rest.
    #[test]
    fn a_finger_sweeping_through_a_lock_carries_it_along() {
        // Level with a node, and halfway between two.
        for y in [-0.3, -0.25] {
            let mut groom = lock(4, 5.0);
            let mut x = -0.09;
            groom
                .step(1.0 / 60.0, None, forces(None, vec![finger(x, y)]))
                .unwrap();
            for _ in 0..2 {
                x += 0.12;
                groom
                    .step(1.0 / 60.0, None, forces(None, vec![finger(x, y)]))
                    .unwrap();
            }
            let guide = groom.guides();
            let axis = Vec3::new(x, y, 0.0);
            for e in guide.windows(2) {
                let near = og_core::math::closest_on_segment(axis, e[0], e[1]);
                assert!(near.distance(axis) > 0.005, "y {y}: {guide:?}");
                // Where the lock is level with the finger, it is ahead of it.
                if (e[1].y..e[0].y).contains(&y) {
                    assert!(near.x > x, "y {y}: {guide:?}");
                }
            }
            assert!(guide[4].x > 0.02, "y {y}: {guide:?}");
        }
    }

    /// A root lies on the head it grows from: its hair hangs over the head,
    /// it does not stand on it.
    #[test]
    fn hair_lies_on_the_head_it_grows_from() {
        let mut groom = lock(8, 5.0);
        let head = Capsule {
            a: Vec3::new(-0.1, 0.0, 0.0),
            b: Vec3::new(-0.1, 0.0, 0.0),
            radius_a: 0.1,
            radius_b: 0.1,
        };
        for _ in 0..240 {
            let mut f = forces(None, vec![head]);
            f.gravity = Vec3::new(-9.81, -0.5, 0.0);
            groom.step(1.0 / 60.0, None, f).unwrap();
        }
        let off = groom.guides()[1].distance(head.a) - head.radius_a;
        // An edge of 5 cm that leaves the head along it ends 1.2 cm off it.
        assert!((0.0..0.014).contains(&off), "{off}");
    }

    /// A coat lies on its own scalp with no contact given for the body: long
    /// hair falls over the crown however the head shakes and the skin swells,
    /// and hangs free past the scalp's edge.
    #[test]
    fn long_hair_lies_on_its_own_scalp() {
        const RADIUS: f32 = 0.1;
        let around = 48;
        let scalp = crate::systems::groom::skin::tests::dome(RADIUS, around, 12);
        let segments = 14;
        // About the crown, as triangles and the weights of two corners.
        let roots: Vec<_> = (0..8)
            .map(|k| Vec3::new((2 * (2 * around + k * 6)) as f32, 0.3, 0.3))
            .collect();
        let mut groom = Groom::new(
            &scalp,
            &GroomStyle {
                guides: roots.len() as u32,
                strands: roots.len() as u32,
                edges: vec![Vec3::Z * 0.03; segments as usize * roots.len()],
                roots,
                ..style(0.42, segments, 0.1, 5.0)
            },
        )
        .unwrap();
        let mut hung = 0;
        for tick in 0..480 {
            let time = f64::from(tick) / 60.0;
            let shake = DQuat::from_rotation_z((time * 9.0).sin() * 0.5);
            let swell = 1.0 + 0.05 * (time * 5.0).sin() as f32;
            let surface: Vec<_> = scalp.positions.iter().map(|p| *p * swell).collect();
            let mut f = forces(Some(DMat4::from_quat(shake)), vec![]);
            f.air.wind = Vec3::new(3.0, 0.0, 0.0);
            groom.step(1.0 / 60.0, Some(&surface), f).unwrap();
            if tick < 60 {
                continue;
            }
            for guide in groom.guides().chunks_exact(segments as usize + 1) {
                for e in guide.windows(2).filter(|e| e[0].y.min(e[1].y) > 0.01) {
                    let near = og_core::math::closest_on_segment(Vec3::ZERO, e[0], e[1]);
                    let off = near.length() - RADIUS * swell;
                    assert!(off > -0.001, "tick {tick}: {off} under the scalp: {e:?}");
                }
                hung += u32::from(guide[segments as usize].y < -0.1);
            }
        }
        assert!(hung > 420 * 4, "{hung} hang past the scalp's edge");
        // On a head that leans, what falls over the crown, where many
        // triangles meet, lies on it until it hangs straight down.
        for _ in 0..300 {
            let lean = DMat4::from_rotation_z(-1.0);
            let f = forces(Some(lean), vec![]);
            groom.step(1.0 / 60.0, Some(&scalp.positions), f).unwrap();
        }
        let guide = &groom.guides()[4 * (segments as usize + 1)..][..segments as usize + 1];
        assert!(guide[0].x < 0.0 && guide[segments as usize].x > 0.0);
        for p in guide.iter().filter(|p| p.x < 0.04) {
            let off = p.length() - RADIUS;
            assert!((-0.001..0.004).contains(&off), "{off} off: {guide:?}");
        }
    }

    /// A hair held level sags as the elastic rod it is: how far its tip falls,
    /// as a share of its length, is the elastica's for a human hair. It is the
    /// same in few edges as in many, at any tick and on a scaled entity.
    #[test]
    fn a_hair_sags_as_far_as_a_rod_of_its_length() {
        let sag = |length: f32, stiffness: f32, segments: u32, rate: f32, scale: f64| {
            let mut groom = hair(length / scale as f32, segments, stiffness, 5.0);
            let frame = Some(DMat4::from_scale(DVec3::splat(scale)));
            for _ in 0..(4.0 * rate) as u32 {
                let mut f = forces(frame, vec![]);
                f.gravity = Vec3::X * 9.81;
                groom.step(1.0 / rate, None, f).unwrap();
            }
            groom.guides()[segments as usize].x * scale as f32 / length
        };
        for (length, rod) in [
            (0.006, 0.0),
            (0.05, 0.12),
            (0.065, 0.26),
            (0.1, 0.64),
            (0.3, 0.96),
        ] {
            for (segments, rate, scale) in [
                (8, 60.0, 1.0),
                (4, 60.0, 1.0),
                (24, 200.0, 1.0),
                (8, 60.0, 0.01),
            ] {
                let fell = sag(length, 0.25, segments, rate, scale);
                assert!((fell - rod).abs() < 0.05, "{length} in {segments}: {fell}");
            }
        }
        assert!(sag(0.3, 1.0, 8, 60.0, 1.0) < 1e-3);
        assert!(sag(0.006, 0.0, 8, 60.0, 1.0) > 0.99);
    }

    /// Soaked, a hair is twice as heavy and less than half as stiff: it sags
    /// as a dry one 1.64 times as long, the cube root of the two together. The
    /// same wind moves it half as far, and dry again it hangs as before.
    #[test]
    fn soaked_hair_hangs_heavier_and_blows_less() {
        let fallen = |groom: &mut Groom| {
            for _ in 0..240 {
                let mut f = forces(None, vec![]);
                f.gravity = Vec3::X * 9.81;
                groom.step(1.0 / 60.0, None, f).unwrap();
            }
            groom.guides()[8].x
        };
        for (length, rod) in [(0.0395, 0.26), (0.0608, 0.64)] {
            let mut groom = hair(length, 8, 0.25, 5.0);
            let dry = fallen(&mut groom);
            assert!(groom.soak(|_| 1.0) && !groom.soak(|_| 1.0));
            let soaked = fallen(&mut groom) / length;
            assert!((soaked - rod).abs() < 0.05, "{length}: {soaked}");
            assert!(groom.soak(|_| 0.0));
            assert!((fallen(&mut groom) - dry).abs() < 0.01 * length);
        }
        // Held up as it was groomed while dry, it sags by what the water adds.
        let mut held = hair(0.0395, 8, 0.25, 5.0);
        held.hang = Vec3::X * 9.81;
        held.hold();
        assert!(fallen(&mut held).abs() < 0.01 * 0.0395);
        held.soak(|_| 1.0);
        let sag = fallen(&mut held) / 0.0395;
        assert!((0.15..0.24).contains(&sag), "{sag}");
        let blown = |water: f32| {
            let mut groom = hair(0.3, 8, 0.0, 5.0);
            groom.soak(|_| water);
            let mut f = forces(None, vec![]);
            (f.gravity, f.air.wind) = (Vec3::ZERO, Vec3::X);
            groom.step(1.0 / 60.0, None, f).unwrap();
            groom.guides()[4].x
        };
        let share = blown(1.0) / blown(0.0);
        assert!((share - 0.5).abs() < 0.03, "{share}");
    }

    /// Hair pressed on a contact stays where it lies until something pulls
    /// along the contact harder than friction holds, then slides.
    #[test]
    fn a_hair_slides_off_a_contact_only_past_its_friction() {
        // A broad drum along x under a hair that lies along it.
        let drum = Capsule {
            a: Vec3::new(-1.0, 0.0, -2.0),
            b: Vec3::new(1.0, 0.0, -2.0),
            radius_a: 1.9999,
            radius_b: 1.9999,
        };
        let slid = |pull: f32| {
            let scalp = Scalp {
                positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
                indices: vec![0, 1, 2],
                colors: vec![],
            };
            let mut groom = Groom::new(
                &scalp,
                &GroomStyle {
                    edges: vec![Vec3::X * 0.02; 8],
                    ..style(0.16, 8, 0.0, 5.0)
                },
            )
            .unwrap();
            for _ in 0..240 {
                let mut f = forces(None, vec![drum]);
                f.gravity = Vec3::new(0.0, -pull, -1.0) * 9.81;
                groom.step(1.0 / 60.0, None, f).unwrap();
            }
            -groom.guides()[8].y
        };
        assert!(slid(0.2) < 0.01, "{}", slid(0.2));
        assert!(slid(0.6) > 0.08, "{}", slid(0.6));
    }

    /// Hair drawn over a head into a tie stays in it, however limp, blown and
    /// shaken, keeps its length to a tenth and follows the scalp there.
    #[test]
    fn tied_hair_ends_where_it_is_tied() {
        // Its root and its tie lie over triangles of their own.
        let scalp = Scalp {
            positions: [0.0, 0.2]
                .iter()
                .flat_map(|x| {
                    [Vec3::ZERO, Vec3::X * 0.02, Vec3::Z * 0.02].map(|p| p + Vec3::X * *x)
                })
                .collect(),
            indices: vec![0, 1, 2, 3, 4, 5],
            colors: vec![],
        };
        // An arc of 0.2 m between them, in the first triangle's frame.
        let segments = 12;
        let edges: Vec<_> = (0..segments)
            .map(|j| {
                let turn = 1.0 - 2.0 * (j as f32 + 0.5) / segments as f32;
                Vec3::new(turn.cos(), 0.0, -turn.sin()) * (0.24 / segments as f32)
            })
            .collect();
        let tied = |tied: bool| {
            let mut groom = Groom::new(
                &scalp,
                &GroomStyle {
                    edges: edges.clone(),
                    tied,
                    ..style(0.24, segments, 0.25, 5.0)
                },
            )
            .unwrap();
            let groomed = groom.guides().to_vec();
            let tip = *groomed.last().unwrap();
            let lift = Vec3::new(0.0, 0.01, 0.005);
            let mut moved = scalp.positions.clone();
            moved[3..].iter_mut().for_each(|p| *p += lift);
            for i in 0..240 {
                let turn = (f64::from(i) * 0.3).sin() * 0.4;
                let mut f = forces(Some(DMat4::from_quat(DQuat::from_rotation_y(turn))), vec![]);
                f.air.wind = Vec3::new(0.0, 0.0, 4.0);
                groom.step(1.0 / 60.0, Some(&moved), f).unwrap();
            }
            let end = *groom.guides().last().unwrap();
            (groom, groomed, end.distance(tip + lift))
        };
        let (groom, groomed, off) = tied(true);
        assert!(off < 1e-5, "{off}");
        for e in groom.guides().windows(2) {
            assert!((e[0].distance(e[1]) - 0.02).abs() < 0.002, "{e:?}");
        }
        // It is solved between them.
        assert!(groom.guides()[6].distance(groomed[6]) > 0.01);
        assert!(tied(false).2 > 0.05);
    }

    /// A lock on a head that starts to move stays behind, and one on a head
    /// that keeps still or whose world's zero moves does not.
    #[test]
    fn a_lock_swings_with_the_head_it_hangs_from() {
        let tip = |path: &dyn Fn(u32) -> DMat4, shift: DVec3| {
            let mut groom = lock(8, 2.0);
            let far = DVec3::new(4096.0, 0.0, 0.0);
            for i in 0..12 {
                let zero = if i >= 6 { shift } else { DVec3::ZERO };
                if i == 6 {
                    groom.shift(shift);
                }
                let frame = DMat4::from_translation(far + zero) * path(i);
                groom
                    .step(1.0 / 60.0, None, forces(Some(frame), vec![]))
                    .unwrap();
            }
            groom.guides()[8]
        };
        let still = tip(&|_| DMat4::IDENTITY, DVec3::ZERO);
        assert!(still.x.abs() < 1e-5);
        let walk = |i: u32| DMat4::from_translation(DVec3::X * 0.02 * i as f64);
        let walking = tip(&walk, DVec3::ZERO);
        assert!(walking.x < -0.05, "{walking}");
        let shifted = tip(&walk, DVec3::new(-4096.0, 0.0, 2048.0));
        assert!(walking.distance(shifted) < 1e-4, "{walking} {shifted}");
        // The scalp looks along the hair: a turn about it moves nothing, a
        // nod leaves the tip where it was in the world.
        let nod = |i: u32| DMat4::from_quat(DQuat::from_rotation_z(0.05 * i as f64));
        let nodding = tip(&nod, DVec3::ZERO);
        assert!(nodding.x < -0.05, "{nodding}");
    }

    /// A tail on a patch of its own, a centimetre over a head, is told to pass
    /// through the head, unless it is too short to or a triangle joins the two.
    #[test]
    fn a_patch_apart_from_the_head_is_told() {
        let mut scalp = crate::systems::groom::skin::tests::dome(0.1, 24, 8);
        let mut density = vec![0.0; scalp.positions.len()];
        let edge = scalp.positions[24 + 1];
        let first = density.len() as u32;
        let patch = [(0.0, 0.0), (0.02, 0.0), (0.0, 0.02)].map(|(x, z)| Vec3::new(x, 0.11, z));
        scalp.positions.extend(patch);
        density.extend([1.0; 3]);
        scalp.indices.extend([first, first + 2, first + 1]);
        let apart = |scalp: &Scalp, density: &[f32], length: f32| {
            let style = GroomStyle {
                guides: 5,
                strands: 5,
                edges: vec![],
                roots: vec![],
                density: density.to_vec(),
                ..style(length, 4, 0.25, 4.0)
            };
            Groom::new(scalp, &style).unwrap().apart()
        };
        let told = apart(&scalp, &density, 0.2).unwrap();
        assert_eq!((told.guides, told.guide), (5, 0));
        assert_eq!(told.triangle as usize, scalp.indices.len() / 3 - 1);
        assert!((0.01..0.02).contains(&told.gap), "{}", told.gap);
        assert_eq!(apart(&scalp, &density, 0.005), None);
        // On copies of the edges' vertices.
        scalp.positions.extend([patch[0], patch[1], edge]);
        density.extend([0.0; 3]);
        scalp.indices.extend([first + 3, first + 4, first + 5]);
        assert_eq!(apart(&scalp, &density, 0.2), None);
    }

    /// A head that jumps by a cut takes its swinging hair along, which swings on
    /// as if the head had gone on where it was; without one it is left behind.
    #[test]
    fn hair_goes_with_a_head_that_is_cut() {
        let turn = DQuat::from_rotation_y(0.6);
        let jump = DMat4::from_rotation_translation(turn, DVec3::new(0.05, 0.03, 0.02));
        // Seen from the head, at each tick from the jump on.
        let swing = |jump: DMat4, cut: bool| -> Vec<Vec3> {
            let mut groom = lock(8, 2.0);
            let mut seen = vec![];
            for i in 0..40 {
                let run = 0.4 * (f64::from(i) * 0.15).sin();
                let mut frame = DMat4::from_translation(DVec3::Z * run);
                if i >= 20 {
                    frame = jump * frame;
                }
                if i == 20 && cut {
                    groom.cut();
                }
                let f = forces(Some(frame), vec![]);
                groom.step(1.0 / 60.0, None, f).unwrap();
                if i >= 20 {
                    seen.push(groom.guides()[8]);
                }
            }
            seen
        };
        let apart = |a: &[Vec3], b: &[Vec3]| {
            (a.iter().zip(b)).fold(0f32, |most, (a, b)| most.max(a.distance(*b)))
        };
        let (on, cut) = (swing(DMat4::IDENTITY, true), swing(jump, true));
        assert!(apart(&on, &cut) < 1e-4, "{}", apart(&on, &cut));
        assert!(apart(&on, &swing(jump, false)) > 0.03);
        // It still swings: the head runs on under it.
        assert!(cut.iter().any(|p| p.z.abs() > 0.05));
    }

    /// A lock that hangs still stops being solved; a breath of wind, a contact
    /// or a turn of the head moves it again at once.
    #[test]
    fn a_lock_at_rest_stays_until_something_changes() {
        let rested = || {
            let mut groom = lock(8, 5.0);
            let mut last = Vec::new();
            for _ in 0..1200 {
                last = groom.guides().to_vec();
                let ball = finger(0.3, -0.3);
                let frame = Some(DMat4::IDENTITY);
                groom
                    .step(1.0 / 60.0, None, forces(frame, vec![ball]))
                    .unwrap();
            }
            assert_eq!(groom.guides(), last, "still moving");
            groom
        };
        let changes: [&dyn Fn(&mut GroomForces); 3] = [
            &|f| f.air.wind = Vec3::X * 0.5,
            &|f| f.capsules = vec![finger(0.0, -0.3)],
            &|f| f.frame = Some(DMat4::from_rotation_z(0.1)),
        ];
        for change in changes {
            let mut groom = rested();
            let before = groom.guides().to_vec();
            let mut f = forces(Some(DMat4::IDENTITY), vec![finger(0.3, -0.3)]);
            change(&mut f);
            groom.step(1.0 / 60.0, None, f).unwrap();
            assert_ne!(groom.guides(), before);
        }
    }

    /// The hairs beside a lock lie in it while the air is still, blow
    /// further than it in a gust and come back, never longer than they are.
    #[test]
    fn single_hairs_blow_out_of_their_lock_and_fall_back_into_it() {
        let mut groom = hair(0.4, 8, 0.3, 5.0);
        let mut run = |seconds: f32, wind: f32| {
            for _ in 0..(seconds * 60.0) as u32 {
                let mut f = forces(None, vec![]);
                f.air.wind = Vec3::X * wind;
                groom.step(1.0 / 60.0, None, f).unwrap();
            }
            for e in groom.loose().windows(2) {
                assert!((e[0].distance(e[1]) - 0.05).abs() < 1e-5);
            }
            (groom.guides()[8], groom.loose()[8])
        };
        let (lock, hair) = run(2.0, 0.0);
        assert!(lock.distance(hair) < 1e-3, "{lock} {hair}");
        let (lock, hair) = run(1.0, 1.5);
        assert!(hair.x > lock.x + 0.03, "{lock} {hair}");
        let (lock, hair) = run(4.0, 0.0);
        assert!(lock.distance(hair) < 2e-3, "{lock} {hair}");
    }

    /// Gravity, wind and contacts given in the world pull a coat on a turned
    /// and scaled entity as they pull one on an entity that is not.
    #[test]
    fn forces_with_an_entity_are_in_the_world() {
        let run = |frame: DMat4, scale: f32| {
            let mut groom = lock(8, 5.0);
            let ball = Capsule {
                a: Vec3::new(0.06, -0.3, 0.0) * scale,
                b: Vec3::new(0.06, -0.3, 0.0) * scale,
                radius_a: 0.04 * scale,
                radius_b: 0.04 * scale,
            };
            for _ in 0..240 {
                let mut f = forces(Some(frame), vec![ball]);
                f.gravity *= scale;
                f.air.wind = Vec3::X * 0.5 * scale;
                groom.step(1.0 / 60.0, None, f).unwrap();
            }
            frame
                .transform_point3(groom.guides()[8].as_dvec3())
                .as_vec3()
                / scale
        };
        let plain = run(DMat4::IDENTITY, 1.0);
        let turned = run(
            DMat4::from_scale(DVec3::splat(2.0)) * DMat4::from_rotation_y(0.7),
            2.0,
        );
        assert!(plain.x.abs() > 1e-3, "{plain}");
        assert!(plain.distance(turned) < 2e-3, "{plain} {turned}");
    }
}
