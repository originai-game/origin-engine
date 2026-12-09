//! The generated skeleton for og-anim: SOMA's 30 model joints as a
//! [`SkeletonAsset`] (`soma` names, which [`crate::HumanoidMap`] reads),
//! generated poses as its local transforms, feet planted by contacts (and,
//! given the ground, put down on it and stepped), and a run of frames as a
//! [`ClipAsset`] that
//! [`crate::retarget`] puts on a game's rig.
//!
//! The rest pose is the bundle's `skeleton.*` tensors (og-motion-train's
//! `scripts/export.py`): each joint's parent among the 30 and its local rest
//! translation and rotation, the frames the model's rotations are in. A
//! generated pose is shown by its hips' position and every joint's rotation
//! on the rest bone lengths (the model's own joint positions agree with them
//! within its error, and a skeleton cannot stretch).

use crate::{
    Channel, ChannelPath, ClipAsset, NONE, Samples, SkeletonAsset, SkeletonNode, Trs, two_bone,
};
use og_core::glam::{Mat3 as GMat3, Quat, Vec3 as GVec3};

use crate::motion::bundle::{Bundle, BundleError};
use crate::motion::contract::{JOINT_NAMES, JOINTS, Mat3, Pose, SAMPLE_RATE};

/// A contact above this is the foot on the ground.
pub const CONTACT: f32 = 0.5;
/// Frames over which a planted foot rejoins its generated path when it lifts.
pub const RELEASE_FRAMES: usize = 4;
/// A released foot on the ground ([`Planter::step`] given the ground)
/// steps to where the pose has it at this speed, m/s (at least over
/// [`RELEASE_FRAMES`]), lifted up to [`STEP_LIFT`] at the middle of the
/// step: a foot that has to move along the ground is picked up.
pub const STEP_SPEED: f32 = 1.4;
pub const STEP_LIFT: f32 = 0.07;
/// The share of a step at either end spent lifting and setting the foot
/// down, without moving it across.
const STEP_RISE: f32 = 0.15;
/// The share of a step after which where it lands is fixed.
const STEP_AIM: f32 = 0.6;
/// The most the hips are lowered for the planted feet, a share of the
/// leg's length, and how fast, leg lengths per second.
const MAX_DROP: f32 = 0.15;
const DROP_SPEED: f32 = 0.6;
/// The longest step, s.
const MAX_STEP: f32 = 0.35;
/// A planted foot this far (a share of its leg's length) across the
/// ground from where the pose has it steps there, one foot at a time: a
/// turn in place, or a body carried on faster than its feet.
pub const STRETCH: f32 = 0.22;
/// A free foot swinging over the ground faster than [`SWING_SPEED`] m/s
/// is held up to [`SWING_LIFT`] m over its rest height (full at twice that
/// speed): a swing clears the ground instead of skimming it, and comes down
/// as it slows to land.
pub const SWING_SPEED: f32 = 0.15;
pub const SWING_LIFT: f32 = 0.04;
/// The share of a leg's length over which its reach softens before full
/// extension (soft IK): a planted ankle moving that close to straight-leg
/// reach is followed more and more slowly, so the knee straightens
/// smoothly instead of snapping straight in the last millimetres.
pub const SOFT_REACH: f32 = 0.02;
/// A generated knee this far (a share of the thigh) off the hip-to-ankle
/// line names the leg's bend plane; a straighter leg keeps the last one.
const BEND_PLANE: f32 = 0.02;

/// The legs: (thigh, shin, ankle) joints and the ankle's contact index.
const LEGS: [([usize; 3], usize); 2] = [([22, 23, 24], 0), ([26, 27, 28], 2)];

fn quat(m: &Mat3) -> Quat {
    let col = |c: usize| GVec3::new(m[0][c], m[1][c], m[2][c]);
    Quat::from_mat3(&GMat3::from_cols(col(0), col(1), col(2))).normalize()
}

/// Deterministic shortest-arc rotation taking unit vector `from` to unit vector
/// `to` using square roots only (no libm `sin_cos` on antiparallel vectors).
fn rotation_arc(from: GVec3, to: GVec3) -> Quat {
    let d = from.dot(to);
    if d < -0.999_999 {
        let o = from.any_orthonormal_vector();
        return Quat::from_xyzw(o.x, o.y, o.z, 0.0);
    }
    let c = from.cross(to);
    Quat::from_xyzw(c.x, c.y, c.z, 1.0 + d).normalize()
}

/// SOMA's rest pose.
#[derive(Clone, Debug, PartialEq)]
pub struct Skeleton {
    /// Each joint's parent ([`NONE`] for the hips), parents first.
    pub parents: [u32; JOINTS],
    /// Local rest transforms, metres.
    pub rest: [Trs; JOINTS],
}

impl Skeleton {
    /// The rest pose a bundle carries.
    pub fn from_bundle(bundle: &Bundle) -> Result<Skeleton, BundleError> {
        let parents = bundle.get("skeleton.parents", &[JOINTS])?;
        let offsets = bundle.get("skeleton.offsets", &[JOINTS, 3])?;
        let rotations = bundle.get("skeleton.rotations", &[JOINTS, 3, 3])?;
        Ok(Skeleton {
            parents: std::array::from_fn(|j| {
                if parents[j] < 0.0 {
                    NONE
                } else {
                    parents[j] as u32
                }
            }),
            rest: std::array::from_fn(|j| {
                let m: Mat3 =
                    std::array::from_fn(|r| std::array::from_fn(|c| rotations[j * 9 + r * 3 + c]));
                Trs::new(
                    GVec3::from_slice(&offsets[j * 3..j * 3 + 3]),
                    quat(&m),
                    GVec3::ONE,
                )
            }),
        })
    }

    /// The skeleton as og-anim's asset: one node per joint, named as
    /// [`JOINT_NAMES`], no mesh.
    pub fn asset(&self) -> SkeletonAsset {
        SkeletonAsset {
            nodes: (0..JOINTS)
                .map(|j| SkeletonNode {
                    name: JOINT_NAMES[j].into(),
                    parent: self.parents[j],
                    rest: self.rest[j],
                    mesh: NONE,
                })
                .collect(),
            ..Default::default()
        }
    }

    /// A generated world pose as local transforms: the hips where the pose
    /// has them, every joint turned as the pose turns it, on the rest
    /// bone lengths.
    pub fn local(&self, pose: &Pose) -> Vec<Trs> {
        let world: Vec<Quat> = pose.rotations.iter().map(quat).collect();
        (0..JOINTS)
            .map(|j| match self.parents[j] {
                NONE => Trs::new(GVec3::from_array(pose.positions[j]), world[j], GVec3::ONE),
                p => Trs::new(
                    self.rest[j].translation,
                    (world[p as usize].conjugate() * world[j]).normalize(),
                    GVec3::ONE,
                ),
            })
            .collect()
    }
}

/// Plants the feet of a run of local poses (consecutive frames at 30 Hz of
/// one character): while the model reports a heel on the ground its ankle
/// stays where it touched down, the leg solved by two-bone IK and the
/// foot keeping its generated orientation; when the heel lifts, the ankle
/// rejoins its generated path over [`RELEASE_FRAMES`]. `contacts` holds the
/// model's four per frame (left heel, left toe, right heel, right toe).
pub fn plant_feet(skeleton: &SkeletonAsset, poses: &mut [Vec<Trs>], contacts: &[[f32; 4]]) {
    debug_assert_eq!(poses.len(), contacts.len());
    let mut planter = Planter::new(
        LEGS.iter()
            .map(|&(chain, contact)| Leg {
                chain: chain.map(|j| j as u32),
                contact,
                rest: 0.0,
            })
            .collect(),
    );
    for (pose, contact) in poses.iter_mut().zip(contacts) {
        planter.step(
            skeleton,
            pose,
            &Trs::IDENTITY,
            contact,
            None,
            1.0 / SAMPLE_RATE,
        );
    }
}

/// A leg [`Planter`] plants: its thigh, shin and ankle nodes, which of
/// the contacts is its heel (0 left, 2 right), and its ankle's height over
/// the ground at rest in model space (what a planted foot is put down to).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub chain: [u32; 3],
    pub contact: usize,
    pub rest: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Plant {
    /// Where the ankle touched down, in the world.
    anchor: Option<GVec3>,
    /// Seconds since the foot was let go, and how long its step to the
    /// generated path takes.
    released: f32,
    step: f32,
    /// Where the ankle was last held, in the world.
    last: GVec3,
    /// Where the generated ankle was the frame before, in the world.
    was: Option<GVec3>,
    /// Where the ankle was drawn the frame before, in the world.
    drawn: Option<GVec3>,
    /// The way the knee bends off the hip-to-ankle line, in the world: the
    /// generated knee's, held while the generated leg is straight.
    bend: Option<GVec3>,
    /// The ankle's rest height in the world over the ground sampled under
    /// it the last frame; none while no ground is given (in the air).
    floor: Option<f32>,
}

impl Plant {
    /// Whether the foot is partway through a step.
    fn stepping(&self) -> bool {
        self.released < self.step
    }

    /// Not planted, and long released: the ankle follows its generated path.
    const FREE: Plant = Plant {
        anchor: None,
        released: f32::INFINITY,
        step: 0.0,
        last: GVec3::ZERO,
        was: None,
        drawn: None,
        bend: None,
        floor: None,
    };
}

/// Plants the feet of a character's frames one at a time, as
/// [`plant_feet`] does a run of them, on any skeleton whose legs it is
/// given, with the anchors held in the world: a character whose model
/// space moves under it (re-rooted onto a moving entity) keeps a planted
/// foot where it touched the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Planter {
    legs: Vec<(Leg, Plant)>,
    /// How far the hips are lowered so the planted feet can reach where
    /// they stand, in model space.
    drop: f32,
}

impl Planter {
    pub fn new(legs: Vec<Leg>) -> Planter {
        Planter {
            legs: legs.into_iter().map(|l| (l, Plant::FREE)).collect(),
            drop: 0.0,
        }
    }

    /// Each leg's ankle height over the ground at rest (model space).
    pub fn rest(&self) -> [f32; 2] {
        let mut r = [0.0; 2];
        for ((leg, _), r) in self.legs.iter().zip(&mut r) {
            *r = leg.rest;
        }
        r
    }

    /// Each leg's ankle rest height in the world over the ground the last
    /// step sampled under it: where the foot stands when it is down. None
    /// for a leg stepped without a ground.
    pub fn floor(&self) -> [Option<f32>; 2] {
        let mut f = [None; 2];
        for ((_, plant), f) in self.legs.iter().zip(&mut f) {
            *f = plant.floor;
        }
        f
    }

    /// Each leg's ankle anchor while it is planted (not stepping), in the
    /// world: where a planted foot stands.
    pub fn planted(&self) -> impl Iterator<Item = (&Leg, GVec3)> {
        self.legs
            .iter()
            .filter(|(_, p)| !p.stepping())
            .filter_map(|(l, p)| p.anchor.map(|a| (l, a)))
    }

    /// Lowers the hips (the thighs' parent) as far as a planted or stepping
    /// foot needs to reach its place (where it stands, comes down or left)
    /// within soft IK's easy reach, at most
    /// [`MAX_DROP`] of the leg's length, easing there and back at
    /// [`DROP_SPEED`] leg lengths a second: a wide or turned stance bends
    /// the knees instead of leaving a foot hanging over the ground.
    fn lower_hips(
        &mut self,
        skeleton: &SkeletonAsset,
        pose: &mut [Trs],
        to_model: &og_core::glam::Mat4,
        dt: f32,
    ) {
        let Some(&(first, _)) = self.legs.first() else {
            return;
        };
        let pelvis = skeleton.nodes[first.chain[0] as usize].parent;
        if pelvis == NONE {
            return;
        }
        let model = skeleton.model_space(pose);
        let mut need = 0.0f32;
        let mut length = 0.0f32;
        for (leg, plant) in &self.legs {
            let [hip, knee, ankle] = leg.chain.map(|j| j as usize);
            let l = (model[knee].translation - model[hip].translation).length()
                + (model[ankle].translation - model[knee].translation).length();
            length = length.max(l);
            // A step that has not yet aimed keeps the hips down for the
            // place it left: easing up and down again each step, they never
            // reach a foot the pose holds up, which then steps again and again.
            let Some(at) = plant.anchor.or(plant.stepping().then_some(plant.last)) else {
                continue;
            };
            let reach = l * (1.0 - SOFT_REACH);
            let to = to_model.transform_point3(at) - model[hip].translation;
            let across = GVec3::new(to.x, 0.0, to.z).length_squared();
            // The drop d with |to + d·up| = reach.
            if to.length() > reach && across < reach * reach {
                need = need.max(-to.y - (reach * reach - across).sqrt());
            }
        }
        let goal = need.clamp(0.0, MAX_DROP * length);
        let rate = DROP_SPEED * length * dt;
        self.drop += (goal - self.drop).clamp(-rate, rate);
        if self.drop > 0.0 {
            let parent = skeleton.nodes[pelvis as usize].parent;
            let down = GVec3::new(0.0, -self.drop, 0.0);
            let local = if parent == NONE {
                down
            } else {
                let p = model[parent as usize];
                p.rotation.inverse() * down / p.scale
            };
            pose[pelvis as usize].translation += local;
        }
    }

    /// Lets go of every planted foot at once (a cut: the character was moved).
    /// The knees' bend planes are kept: a cut does not turn a knee.
    pub fn release(&mut self) {
        for (_, plant) in &mut self.legs {
            *plant = Plant {
                bend: plant.bend,
                ..Plant::FREE
            };
        }
    }

    /// Plants one frame, `dt` s after the last: `pose` (local transforms of
    /// `skeleton`), placed in the world by `root` (model space to world,
    /// uniform scale), with the frame's four `contacts`. A foot touching
    /// down is planted under where it was drawn the frame before. Given the
    /// height of the `ground` under the character, a foot is put down onto it (its
    /// ankle no higher than its leg's rest height over it), a foot let go
    /// on the ground steps to its generated path, lifted, and a planted
    /// foot left [`STRETCH`] behind its generated path steps there.
    pub fn step(
        &mut self,
        skeleton: &SkeletonAsset,
        pose: &mut [Trs],
        root: &Trs,
        contacts: &[f32; 4],
        ground: Option<f32>,
        dt: f32,
    ) {
        let flat = ground.map(|g| move |_at: GVec3| Some((g, GVec3::Y)));
        self.step_with_ground(
            skeleton,
            pose,
            root,
            contacts,
            flat.as_ref()
                .map(|f| f as &dyn Fn(GVec3) -> Option<(f32, GVec3)>),
            dt,
        );
    }

    /// Like [`Planter::step`], sampling per-foot world `(ground_y, surface_normal)`
    /// at each foot's world position so slopes and stairs plant each foot at its
    /// own height and align the ankle to the surface normal.
    pub fn step_with_ground(
        &mut self,
        skeleton: &SkeletonAsset,
        pose: &mut [Trs],
        root: &Trs,
        contacts: &[f32; 4],
        ground: Option<&dyn Fn(GVec3) -> Option<(f32, GVec3)>>,
        dt: f32,
    ) {
        let to_model = root.inverse();
        if ground.is_some() {
            self.lower_hips(skeleton, pose, &to_model, dt);
        }
        let blend = (RELEASE_FRAMES + 1) as f32 / SAMPLE_RATE;
        let mut stepping = self.legs.iter().any(|(_, p)| p.stepping());
        for (leg, plant) in &mut self.legs {
            let [hip, knee, ankle] = leg.chain.map(|j| j as usize);
            let model = skeleton.model_space(pose);
            let generated = root.transform_point(model[ankle].translation);
            // The knee is a hinge: it bends in the generated knee's plane,
            // and a straight generated leg keeps the plane it last bent in
            // (never an arbitrary one, which bends the knee sideways or
            // backwards).
            let (a, b, c) = (
                model[hip].translation,
                model[knee].translation,
                model[ankle].translation,
            );
            let thigh = (b - a).length();
            let along = (c - a).normalize_or_zero();
            let off = (b - a) - along * (b - a).dot(along);
            if off.length() > BEND_PLANE * thigh {
                plant.bend = Some(root.rotation * off.normalize());
            }
            let length = thigh + (c - b).length();
            let scale = root.scale.x;
            let sample = ground.and_then(|g| g(generated));
            let floor = sample.map(|(y, _)| y + leg.rest * scale);
            plant.floor = floor;
            let surface_normal = sample.map(|(_, n)| n);
            let down = contacts[leg.contact] > CONTACT;
            let put_down = |at: GVec3| match floor {
                Some(f) => GVec3::new(at.x, f, at.z),
                None => at,
            };
            let mut in_step = plant.stepping();
            // A planted foot lifts (its contact ends), or is left behind
            // its generated path and steps there unless the other foot is
            // stepping: either way it steps from where it stood.
            if let Some(at) = plant.anchor
                && !in_step
            {
                let behind = floor.is_some()
                    && !stepping
                    && GVec3::new(at.x - generated.x, 0.0, at.z - generated.z).length()
                        > STRETCH * length * scale;
                // Out of reach even with the hips lowered: soft IK would
                // drag the ankle off where it stands, so it steps instead
                // (one foot at a time, as a stretch step).
                let out = floor.is_some()
                    && !stepping
                    && (to_model.transform_point3(at) - a).length() > length;
                let behind = behind || out;
                if !down || behind {
                    plant.anchor = None;
                    plant.last = at;
                    plant.released = 0.0;
                    plant.step = match floor {
                        Some(_) => (at - generated).length() / (STEP_SPEED * scale),
                        None => 0.0,
                    }
                    .clamp(blend, MAX_STEP);
                    in_step = true;
                    stepping = true;
                }
            }
            let was = plant.was.replace(generated);
            let drawn = plant.drawn.replace(generated);
            let target = if !in_step {
                if !down {
                    // A swing skimming the ground is lifted clear of it.
                    let (Some(f), Some(was)) = (floor, was) else {
                        continue;
                    };
                    let lifted = swing_clear(generated, was, f, dt, scale);
                    if lifted == generated {
                        continue;
                    }
                    lifted
                } else {
                    // A foot touching down is planted under where it was
                    // drawn the frame before: one the pose still carries
                    // on as it lands never moves across the ground.
                    let at = *plant.anchor.get_or_insert_with(|| {
                        put_down(drawn.map_or(generated, |d| GVec3::new(d.x, generated.y, d.z)))
                    });
                    plant.last = at;
                    at
                }
            } else {
                // A stepping foot heads for where the pose has it and,
                // from [`STEP_AIM`] of the way through, comes down where
                // the pose has it then: it is planted there once the step
                // is over.
                let to = if down {
                    if plant.released < STEP_AIM * plant.step {
                        plant.anchor = None;
                        put_down(generated)
                    } else {
                        *plant.anchor.get_or_insert_with(|| put_down(generated))
                    }
                } else {
                    plant.anchor = None;
                    match (floor, was) {
                        (Some(f), Some(was)) => swing_clear(generated, was, f, dt, scale),
                        _ => generated,
                    }
                };
                plant.released += dt;
                if plant.released >= plant.step - 1e-6 {
                    plant.released = f32::INFINITY;
                    // A step ending in a swing hands the foot to it, still
                    // lifted clear of the ground if the swing skims it.
                    if !down && to == generated {
                        continue;
                    }
                    if down {
                        plant.last = to;
                    }
                    to
                } else {
                    // Its arc is drawn toward a target that may itself be
                    // moving (the generated ankle, until the step aims):
                    // however it comes to move across as fast as a swing,
                    // it is held as clear of the ground as a swing.
                    let mut at = stepped(plant.last, to, plant.released / plant.step, floor, scale);
                    if let (Some(f), Some(drawn)) = (floor, drawn) {
                        let speed =
                            GVec3::new(at.x - drawn.x, 0.0, at.z - drawn.z).length() / (dt * scale);
                        at.y = at.y.max(f + clearance(speed, scale));
                    }
                    at
                }
            };
            plant.drawn = Some(target);
            let mut foot = model[ankle].rotation;
            if down
                && plant.anchor.is_some()
                && !plant.stepping()
                && let Some(n) = surface_normal
                && n.length_squared() > 1e-6
            {
                let n_model = (root.rotation.conjugate() * n.normalize()).normalize_or_zero();
                if n_model.length_squared() > 1e-6 {
                    foot = (rotation_arc(GVec3::Y, n_model) * foot).normalize();
                }
            }
            // A foot standing where it touched down, or stepping from or to
            // a place, peels past its reach: its heel lifts over that place,
            // so a step sets off from where the peeled foot was drawn. A
            // swinging foot eases towards the hip.
            let reach = if in_step || (down && plant.anchor.is_some()) {
                peel
            } else {
                soft_reach
            };
            let target = reach(a, to_model.transform_point3(target), length);
            let pole = plant.bend.map(|d| a + root.rotation.conjugate() * d);
            two_bone(skeleton, pose, &leg.chain, target, pole, 1.0, &[]);
            let shin = skeleton.model_space(pose)[leg.chain[1] as usize].rotation;
            pose[ankle].rotation = (shin.conjugate() * foot).normalize();
        }
    }
}

/// Where a foot stepping from `from` to `to` is `k` (0 to 1) of the way
/// through the step: on the `ground` (its rest height there) the foot
/// lifts, moves across while up and comes straight down; elsewhere it
/// blends across.
fn stepped(from: GVec3, to: GVec3, k: f32, ground: Option<f32>, scale: f32) -> GVec3 {
    let Some(f) = ground else {
        return from + (to - from) * k;
    };
    let across = ((k - STEP_RISE) / (1.0 - 2.0 * STEP_RISE)).clamp(0.0, 1.0);
    let mut at = from + (to - from) * (across * across * (3.0 - 2.0 * across));
    // The arc lifts the foot off the ground whether it comes down there or
    // into a swing above it: a foot moving across is never dragged along
    // the ground on its way up to a swing.
    let far = ((from - to).length() / (0.04 * scale)).min(1.0);
    let up = og_core::math::sin(std::f32::consts::PI * k);
    let arc = STEP_LIFT * scale * far * up;
    at.y = if to.y < f + STEP_LIFT * scale {
        at.y.max(f) + arc
    } else {
        at.y.max(f + arc)
    };
    at
}

/// How far over the ground a foot moving across at `speed` (m/s, over the
/// character's scale) is held: none up to [`SWING_SPEED`], [`SWING_LIFT`]
/// from twice it, eased between.
fn clearance(speed: f32, scale: f32) -> f32 {
    SWING_LIFT * scale * ((speed - SWING_SPEED) / SWING_SPEED).clamp(0.0, 1.0)
}

/// A swinging ankle at `generated` (at `was` `dt` s before) over the
/// ground at `floor`: moving across faster than [`SWING_SPEED`] it is
/// lifted to at least [`SWING_LIFT`] over it, eased in up to twice that
/// speed, so a fast swing never skims the ground.
fn swing_clear(generated: GVec3, was: GVec3, floor: f32, dt: f32, scale: f32) -> GVec3 {
    let speed = GVec3::new(generated.x - was.x, 0.0, generated.z - was.z).length() / (dt * scale);
    let clear = floor + clearance(speed, scale);
    if clear <= floor || generated.y >= clear {
        return generated;
    }
    GVec3::new(generated.x, clear, generated.z)
}

/// `target` drawn toward `hip` so a leg of `length` reaches it with soft IK
/// (Andy Nicholas, "Soft IK", 2009): within dₛ = `length` × (1 −
/// [`SOFT_REACH`]) it is unchanged; beyond, its distance d is eased to
/// dₛ + r·(1 − e^(−(d − dₛ)/r)), r = `length` − dₛ, which reaches `length`
/// only at infinity. The knee straightens smoothly as a planted ankle moves
/// out of reach, the ankle then short of it by at most r/e at full extension.
fn soft_reach(hip: GVec3, target: GVec3, length: f32) -> GVec3 {
    let room = SOFT_REACH * length;
    let start = length - room;
    let d = (target - hip).length();
    if d <= start || room <= 0.0 {
        return target;
    }
    let eased = start + room * (1.0 - og_core::math::exp(-(d - start) / room));
    hip + (target - hip) * (eased / d)
}

/// `target`, an ankle bound to a place on the ground (planted, or a step
/// coming down there), in model space (y up): held over that place and
/// raised until a leg of `length` from `hip` reaches it with soft IK
/// ([`soft_reach`]'s eased distance). A trailing foot the body has carried
/// past its reach peels off the ground heel first, as a foot does before it
/// steps, and a step lands heel up, instead of either being dragged towards
/// the hip across the ground (a planted foot cannot step while the other
/// foot is stepping). A target whose distance across alone is past that
/// reach eases towards the hip as [`soft_reach`] does.
fn peel(hip: GVec3, target: GVec3, length: f32) -> GVec3 {
    let eased = soft_reach(hip, target, length);
    let reach = (eased - hip).length();
    let across = GVec3::new(target.x - hip.x, 0.0, target.z - hip.z).length_squared();
    if eased == target || across >= reach * reach {
        return eased;
    }
    let below = (reach * reach - across).sqrt();
    GVec3::new(target.x, (hip.y - below).max(target.y), target.z)
}

/// A run of local poses (consecutive frames at 30 Hz) as a clip of the
/// skeleton: the hips' translation and every joint's rotation.
pub fn clip(name: &str, skeleton: &SkeletonAsset, poses: &[Vec<Trs>]) -> ClipAsset {
    let channel = |node: usize, path: ChannelPath| Channel {
        node: node as u32,
        node_name: skeleton.nodes[node].name.clone(),
        path,
        step: false,
        lanes: if path == ChannelPath::Rotation { 4 } else { 3 },
        samples: Samples::F32(Vec::new()),
    };
    let mut channels = vec![channel(0, ChannelPath::Translation)];
    channels.extend((0..JOINTS).map(|j| channel(j, ChannelPath::Rotation)));
    let mut out = ClipAsset {
        name: name.into(),
        duration: 0.0,
        rate: SAMPLE_RATE,
        source_rate: SAMPLE_RATE,
        frames: 0,
        channels,
        events: Vec::new(),
    };
    refill(&mut out, poses);
    out
}

/// Rewrites a [`clip`] for another run of poses, keeping its channels.
pub fn refill(clip: &mut ClipAsset, poses: &[Vec<Trs>]) {
    assert!(!poses.is_empty(), "a clip needs a frame");
    clip.duration = (poses.len() - 1) as f32 / SAMPLE_RATE;
    clip.frames = ClipAsset::frames_for(clip.duration, SAMPLE_RATE);
    let at = |i: u32| &poses[(i as usize).min(poses.len() - 1)];
    for c in &mut clip.channels {
        if !matches!(c.samples, Samples::F32(_)) {
            c.samples = Samples::F32(Vec::new());
        }
        let Samples::F32(samples) = &mut c.samples else {
            unreachable!()
        };
        samples.clear();
        let node = c.node as usize;
        for i in 0..clip.frames {
            match c.path {
                ChannelPath::Rotation => {
                    samples.extend_from_slice(&at(i)[node].rotation.to_array())
                }
                _ => samples.extend_from_slice(&at(i)[node].translation.to_array()),
            }
        }
    }
}
