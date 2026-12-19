use super::*;

/// A rig as the engine keeps it: what physics simulates, and the skeleton
/// joints its bones stand for (drawing).
#[derive(Clone, Debug)]
pub(crate) struct KeptRig {
    pub rig: RagdollRig,
    pub skeleton: u64,
    skin: u32,
    pub joints: Vec<i32>,
    stretch: Option<Mat4>,
}

impl KeptRig {
    pub(crate) fn physics_rig(&self) -> RagdollRig {
        let mut rig = self.rig.clone();
        rig.joints = self.joints.clone();
        if let Some(stretch) = self.stretch {
            for b in &mut rig.bones {
                let direction = stretch.transform_vector3(b.rest.1 * b.axis * b.length);
                let hinge = stretch.transform_vector3(b.rest.1 * b.hinge_axis);
                let (_, rotation, position) = (stretch
                    * Mat4::from_rotation_translation(b.rest.1, b.rest.0))
                .to_scale_rotation_translation();
                b.rest = (position, unit(rotation));
                b.length = direction.length();
                b.axis = b.rest.1.conjugate() * direction.normalize_or(Vec3::Y);
                if b.joint_kind == 1 {
                    b.hinge_axis = b.rest.1.conjugate() * hinge.normalize();
                }
            }
        }
        rig
    }
}

/// A rotation as a rig keeps it: a zero quaternion is the identity.
fn unit(q: Quat) -> Quat {
    if q.length_squared() < 1e-12 {
        Quat::IDENTITY
    } else {
        q.normalize()
    }
}

/// A RagdollRigDesc into a kept rig.
fn rig_of(d: RagdollRigDesc) -> Result<KeptRig, String> {
    let bones = d.bones;
    if bones.is_empty() {
        return Err("a ragdoll rig needs at least one bone".into());
    }
    let mut rig = RagdollRig::default();
    let mut joints = Vec::with_capacity(bones.len());
    for (i, b) in bones.iter().enumerate() {
        let parent = b.parent;
        if i64::from(parent) >= i as i64 {
            return Err(format!(
                "bone {i}: its parent ({parent}) must come before it"
            ));
        }
        rig.bones.push(RagdollBone {
            parent: (parent >= 0).then_some(parent as u32),
            rest: (b.position, unit(b.quaternion)),
            length: b.length,
            axis: b.axis,
            mass: b.mass,
            shape: b.shape as u32,
            joint_kind: b.joint_kind as u32,
            hinge_axis: b.hinge_axis,
            swing: b.swing,
            twist_min: b.twist_min,
            twist_max: b.twist_max,
        });
        joints.push(b.joint);
    }
    Ok(KeptRig {
        rig,
        skeleton: d.skeleton,
        skin: d.skin,
        joints,
        stretch: None,
    })
}

pub fn og_physics_set_ragdoll_rig(world: u32, e: f64, desc: Option<&[u8]>) -> Result<(), String> {
    let r = (|| -> Result<(), String> {
        let eng = engine(world)?;
        let p = physics(&eng)?;
        let e = entity(e)?;
        let kept = rig_of(wire::decode(desc, "desc")?)?;
        p.set_ragdoll_rig(e, kept.physics_rig())
            .map_err(|err| err.reason().to_string())?;
        eng.render.borrow_mut().atmo.rigs.insert(e.to_bits(), kept);
        Ok(())
    })();
    match r {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

/// A rig from a skeleton's selected skin: a bone per joint, parents first,
/// each from its joint's rest pose in model space to its first child joint
/// (a leaf gets 60% of its parent's length, pointing on).
pub(crate) fn rig_from_skeleton(
    s: &og_anim::SkeletonAsset,
    selected: &[u32],
    index: u32,
) -> Result<RagdollRigDesc, String> {
    let skin = s
        .skins
        .get(index as usize)
        .ok_or_else(|| format!("the skeleton has no skin {index}"))?;
    if selected.is_empty() || selected.iter().any(|&j| j as usize >= skin.joints.len()) {
        return Err("bones must explicitly select valid skin joints".into());
    }
    let model = s.model_matrices(&s.rest_pose());
    let joint_of = |node: u32| skin.joints.iter().position(|&n| n == node);
    // The nearest ancestor that is a joint.
    let parent_joint = |node: u32| {
        let mut n = s.nodes[node as usize].parent;
        while n != og_anim::NONE {
            if let Some(j) = joint_of(n).filter(|j| selected.contains(&(*j as u32))) {
                return Some(j);
            }
            n = s.nodes[n as usize].parent;
        }
        None
    };
    // Parents first: by depth, then joint order.
    let depth = |mut j: usize| {
        let mut d = 0;
        while let Some(p) = parent_joint(skin.joints[j]) {
            j = p;
            d += 1;
            if d > 512 {
                break;
            }
        }
        d
    };
    let mut order: Vec<usize> = selected.iter().map(|&j| j as usize).collect();
    og_core::sort::sort_by_key(&mut order, |&j| (depth(j), j));
    order.dedup();
    let bone_of = |j: usize| order.iter().position(|&o| o == j);
    let mut bones: Vec<RagdollBoneDesc> = Vec::with_capacity(order.len());
    let mut lengths: Vec<f32> = Vec::with_capacity(order.len());
    for &j in &order {
        let node = skin.joints[j];
        let (_, rotation, position) = model[node as usize].to_scale_rotation_translation();
        let rotation = unit(rotation);
        let child = order
            .iter()
            .copied()
            .find(|&c| parent_joint(skin.joints[c]) == Some(j));
        let parent = parent_joint(node).and_then(bone_of);
        let (length, axis) = match child {
            Some(c) => {
                let d = model[skin.joints[c] as usize].w_axis.truncate() - position;
                (d.length(), rotation.conjugate() * d)
            }
            None => {
                let pl = parent.map_or(0.2, |p| lengths[p] * 0.6);
                let dir = parent_joint(node)
                    .map(|p| position - model[skin.joints[p] as usize].w_axis.truncate())
                    .unwrap_or(Vec3::Y);
                (pl, rotation.conjugate() * dir)
            }
        };
        let length = length.max(0.02);
        lengths.push(length);
        let axis = axis.normalize_or(Vec3::Y);
        bones.push(RagdollBoneDesc {
            parent: parent.map_or(-1, |p| p as i32),
            position,
            quaternion: rotation,
            length,
            axis,
            joint: j as i32,
            mass: 0.0,
            shape: Default::default(),
            joint_kind: Default::default(),
            hinge_axis: Vec3::ZERO,
            swing: 0.0,
            twist_min: 0.0,
            twist_max: 0.0,
        });
    }
    Ok(RagdollRigDesc {
        bones,
        skeleton: 0,
        skin: index,
    })
}

/// A part of the standard humanoid ragdoll: the humanoid bones it may
/// stand for (the first mapped), its share of the body's mass (Dempster's
/// segments as Winter tabulates them, the trunk in three), its collider and
/// its joint's limits in radians: a hinge's bend range, or a cone's swing
/// and twist range.
struct Part {
    roles: &'static [&'static str],
    share: f32,
    shape: wire::RagdollBoneShape,
    hinge: bool,
    swing: f32,
    twist: (f32, f32),
}

const fn part(
    roles: &'static [&'static str],
    share: f32,
    shape: wire::RagdollBoneShape,
    hinge: bool,
    swing: f32,
    twist: (f32, f32),
) -> Part {
    Part {
        roles,
        share,
        shape,
        hinge,
        swing,
        twist,
    }
}

/// The parts, parents before children; an arm's and a leg's for each side.
fn humanoid_parts() -> Vec<Part> {
    use wire::RagdollBoneShape::{Box, Capsule, Sphere};
    let mut parts = vec![
        part(&["hips"], 0.142, Capsule, false, 0.0, (0.0, 0.0)),
        part(
            &["spine", "chest"],
            0.139,
            Capsule,
            false,
            0.35,
            (-0.3, 0.3),
        ),
        part(
            &["upperChest", "chest"],
            0.216,
            Capsule,
            false,
            0.35,
            (-0.3, 0.3),
        ),
        part(&["neck", "head"], 0.081, Sphere, false, 0.7, (-1.0, 1.0)),
    ];
    for side in [0, 1] {
        let pick =
            |l: &'static [&'static str], r: &'static [&'static str]| if side == 0 { l } else { r };
        parts.extend([
            part(
                pick(&["leftUpperArm"], &["rightUpperArm"]),
                0.028,
                Capsule,
                false,
                1.4,
                (-1.0, 1.0),
            ),
            part(
                pick(&["leftLowerArm"], &["rightLowerArm"]),
                0.016,
                Capsule,
                true,
                0.0,
                (-0.05, 2.5),
            ),
            part(
                pick(&["leftHand"], &["rightHand"]),
                0.006,
                Capsule,
                false,
                1.1,
                (-0.3, 0.3),
            ),
            part(
                pick(&["leftUpperLeg"], &["rightUpperLeg"]),
                0.1,
                Capsule,
                false,
                1.3,
                (-0.5, 0.5),
            ),
            part(
                pick(&["leftLowerLeg"], &["rightLowerLeg"]),
                0.0465,
                Capsule,
                true,
                0.0,
                (-0.05, 2.5),
            ),
            part(
                pick(&["leftFoot"], &["rightFoot"]),
                0.0145,
                Box,
                false,
                0.6,
                (-0.3, 0.3),
            ),
        ]);
    }
    parts
}

/// The standard humanoid ragdoll of `s`'s skin `index`, from its humanoid
/// `map`, weighing `mass` kg: [`rig_from_skeleton`]'s bones over the parts'
/// joints, then each part's mass, collider and limits. The head pivots at
/// the neck and reaches past the head joint; a hand reaches past its middle
/// finger and a foot to past its toes. Knees bend the shin backwards and
/// elbows the forearm forwards, about the axis across the body. A missing
/// hand, foot or chest gives its mass to the part it hangs from.
pub(crate) fn rig_from_humanoid(
    s: &og_anim::SkeletonAsset,
    map: &og_anim::HumanoidMap,
    index: u32,
    mass: f32,
) -> Result<RagdollRigDesc, String> {
    let skin = s
        .skins
        .get(index as usize)
        .ok_or_else(|| format!("the skeleton has no skin {index}"))?;
    let parts = humanoid_parts();
    let mut chosen: Vec<Option<u32>> = Vec::with_capacity(parts.len());
    for p in &parts {
        let node = p
            .roles
            .iter()
            .find_map(|r| map.node(r))
            .filter(|n| !chosen.contains(&Some(*n)));
        chosen.push(node);
    }
    let missing: Vec<String> = parts
        .iter()
        .zip(&chosen)
        .enumerate()
        // Optional: the chest (index 2), hands and feet.
        .filter(|(i, (_, n))| n.is_none() && *i != 2 && (*i < 4 || !matches!((i - 4) % 6, 2 | 5)))
        .map(|(_, (p, _))| p.roles.join(" or "))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "the humanoid has no {} (og.anim.humanoid lists what it found)",
            missing.join(", ")
        ));
    }
    // A missing part's mass goes to the part it hangs from.
    let mut shares: Vec<f32> = parts.iter().map(|p| p.share).collect();
    for i in (0..parts.len()).rev() {
        if chosen[i].is_none() {
            let to = if i == 2 { 1 } else { i - 1 };
            shares[to] += shares[i];
        }
    }
    let mut joints = Vec::new();
    for (p, n) in parts.iter().zip(&chosen) {
        let Some(n) = *n else { continue };
        let j = skin.joints.iter().position(|&k| k == n).ok_or_else(|| {
            format!(
                "{} '{}' is not a joint of skin {index}",
                p.roles[0], s.nodes[n as usize].name
            )
        })?;
        joints.push(j as u32);
    }
    let mut rig = rig_from_skeleton(s, &joints, index)?;
    let model = s.model_matrices(&s.rest_pose());
    let at = |role: &str| map.node(role).map(|n| model[n as usize].w_axis.truncate());
    let (Some(hips), Some(left), Some(right)) =
        (at("hips"), at("leftUpperLeg"), at("rightUpperLeg"))
    else {
        unreachable!("checked parts");
    };
    let top = at("head").or(at("neck")).unwrap_or(hips + Vec3::Y);
    let forward = (left - right).cross(top - hips).normalize_or(Vec3::Z);
    for b in &mut rig.bones {
        let node = skin.joints[b.joint as usize];
        let i = chosen
            .iter()
            .position(|&n| n == Some(node))
            .expect("a part's bone");
        let p = &parts[i];
        b.mass = shares[i] * mass;
        b.shape = p.shape;
        b.swing = p.swing;
        (b.twist_min, b.twist_max) = p.twist;
        let reach = |to: Option<Vec3>, scale: f32, b: &mut RagdollBoneDesc| {
            if let Some(to) = to
                && to.distance(b.position) > 1e-4
            {
                let d = to - b.position;
                b.length = d.length() * scale;
                b.axis = (b.quaternion.conjugate() * d).normalize();
            }
        };
        let side = if i >= 10 { "right" } else { "left" };
        match (i, (i.max(4) - 4) % 6) {
            (3, _) if Some(node) != map.node("head") => reach(at("head"), 3.0, b),
            (4.., 2) => reach(at(&format!("{side}MiddleProximal")), 2.0, b),
            (4.., 5) => reach(at(&format!("{side}Toes")), 1.25, b),
            _ => {}
        }
        if p.hinge {
            let along = b.quaternion * b.axis;
            // Elbows fold the forearm forwards, knees the shin backwards.
            let across = if (i - 4) % 6 == 1 {
                along.cross(forward)
            } else {
                forward.cross(along)
            };
            b.joint_kind = wire::RagdollJointKind::Hinge;
            b.hinge_axis = (b.quaternion.conjugate() * across).normalize_or(Vec3::X);
        }
    }
    Ok(rig)
}

/// The system that hands each og.Ragdoll the animation's pose of this
/// tick (after og.anim, before og.physics): every bone of a rig made from a
/// skeleton (`ragdollRigFromSkeleton`) follows its joint, in world space, so
/// a ragdoll at weight 0 tracks the animation and goes limp from it. A bone
/// with no joint, or an entity with no pose yet, keeps the rig's rest pose.
pub(crate) fn schedule_ragdoll_targets(
    world: &mut og_ecs::World,
    engine_id: u32,
    physics: &og_physics::PhysicsSystem,
) -> Result<(), String> {
    use og_physics::{Parent, Ragdoll, Transform};
    let physics = physics.clone();
    world
        .register::<Transform>()
        .and_then(|_| world.register::<Ragdoll>())
        .and_then(|_| world.register::<Parent>())
        .map_err(|e| e.reason().to_string())?;
    world
        .add_system(
            og_ecs::SystemDesc::new(RAGDOLL_TARGETS)
                .read::<Ragdoll>()
                .read::<Transform>()
                .read::<Parent>()
                .query(
                    og_ecs::QueryDesc::new()
                        .read::<Ragdoll>()
                        .read::<Transform>(),
                ),
            move |ctx| {
                let Ok(eng) = engine(engine_id) else {
                    return Ok(());
                };
                let anim = eng.state.try_borrow().ok().and_then(|s| s.anim.clone());
                let Ok(mut render) = eng.render.try_borrow_mut() else {
                    return Ok(());
                };
                let rigs = &mut render.atmo.rigs;
                rigs.retain(|&e, _| ctx.is_alive(Entity::from_bits(e)));
                if rigs.is_empty() {
                    return Ok(());
                }
                let frames = ctx.parent_frames()?;
                for a in ctx.query(0)? {
                    for &e in a.entities() {
                        let Some(kept) = rigs.get_mut(&e.to_bits()) else {
                            continue;
                        };
                        let skeleton = anim.as_ref().and_then(|a| a.skeleton(kept.skeleton));
                        let model = skeleton.as_ref().and_then(|s| {
                            anim.as_ref()?.pose(e).map(|pose| s.model_matrices(&pose))
                        });
                        let skin = skeleton
                            .as_ref()
                            .and_then(|s| s.skins.get(kept.skin as usize));
                        let matrix = og_ecs::transform::world_matrix(
                            e,
                            &frames,
                            |p| {
                                ctx.get::<Parent>(p)
                                    .ok()
                                    .filter(|p| p.entity != 0)
                                    .map(|p| Entity::from_bits(p.entity))
                            },
                            |p| ctx.get::<Transform>(p).ok(),
                        );
                        // Scale the rest geometry exactly once. Targets use the same
                        // complete world matrix, including all entity ancestors.
                        let (_, local_rotation, _) = matrix.to_scale_rotation_translation();
                        let stretch = Mat4::from_quat(local_rotation.conjugate())
                            * Mat4::from_cols(
                                matrix.x_axis,
                                matrix.y_axis,
                                matrix.z_axis,
                                glam::Vec4::W,
                            );
                        if kept.stretch.is_none_or(|s| !s.abs_diff_eq(stretch, 1e-5)) {
                            kept.stretch = Some(stretch);
                            physics.set_ragdoll_rig(e, kept.physics_rig())?;
                        }
                        let targets = kept
                            .rig
                            .bones
                            .iter()
                            .zip(&kept.joints)
                            .map(|(b, &j)| {
                                let local = usize::try_from(j)
                                    .ok()
                                    .and_then(|j| skin?.joints.get(j))
                                    .and_then(|&n| model.as_ref()?.get(n as usize))
                                    .copied()
                                    .unwrap_or_else(|| {
                                        Mat4::from_rotation_translation(b.rest.1, b.rest.0)
                                    });
                                let (_, q, p) = (matrix * local).to_scale_rotation_translation();
                                (p, unit(q))
                            })
                            .collect();
                        physics.set_ragdoll_targets(e, targets);
                    }
                }
                Ok(())
            },
        )
        .map(|_| ())
        .map_err(|e| e.reason().to_string())
}

/// The name of the ragdoll target system.
pub(crate) const RAGDOLL_TARGETS: &str = "og.ragdollTargets";

pub fn og_physics_ragdoll_rig_from_skeleton(
    world: u32,
    skeleton: f64,
    bones: &[u8],
    desc: Option<&[u8]>,
) -> Result<RagdollRigDesc, String> {
    (|| {
        let eng = engine(world)?;
        let anim = eng
            .state
            .borrow()
            .anim
            .clone()
            .ok_or("this engine has no animation")?;
        if skeleton.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&skeleton) {
            return Err(format!("{skeleton} is not a skeleton handle"));
        }
        let s = anim
            .skeleton(skeleton as u64)
            .ok_or_else(|| format!("{skeleton} is not a loaded skeleton (og.load.animation)"))?;
        let selected: Vec<u32> = wire::decode(Some(bones), "bones")?;
        let selection: wire::RagdollSkinDesc = wire::decode(desc, "desc")?;
        let mut rig = rig_from_skeleton(&s, &selected, selection.skin)?;
        rig.skeleton = skeleton as u64;
        Ok(rig)
    })()
}

pub fn og_physics_ragdoll_rig_from_humanoid(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<RagdollRigDesc, String> {
    let eng = engine(world)?;
    let d: wire::HumanoidRagdollDesc = wire::decode(desc, "desc")?;
    let sys = eng
        .state
        .borrow()
        .anim
        .clone()
        .ok_or("this engine has no animation")?;
    let (s, map) = crate::bind::anim::humanoid_of(&eng, &sys, d.skeleton, d.rig, "skeleton")?;
    let mut rig = rig_from_humanoid(&s, &map, d.skin, d.mass)?;
    rig.skeleton = d.skeleton;
    Ok(rig)
}

pub fn og_physics_apply_ragdoll_impulse(
    world: u32,
    e: f64,
    bone_index: u32,
    impulse: &[u8],
    point: &[u8],
) -> Result<(), String> {
    let eng = engine(world)?;
    physics(&eng)?
        .apply_ragdoll_impulse(
            entity(e)?,
            bone_index,
            wire::decode(Some(impulse), "impulse")?,
            wire::decode(Some(point), "point")?,
        )
        .map_err(|e| e.reason().to_string())
}

/// The ragdolls' drawing: each posed model (palette `palettes[e]`) whose
/// entity has a rig from its skeleton gets its joints blended towards the
/// bones' bodies by og.Ragdoll.blend, interpolated between the previous
/// tick's bone poses and the current tick's during display frames.
// Rendering only: the drawn ragdoll's skin palette.
#[allow(clippy::disallowed_methods)]
pub(crate) fn draw_ragdolls(
    world: &World,
    rs: &mut RenderState,
    world_and_alpha: &mut dyn FnMut(u64) -> (Mat4, Option<f32>),
) {
    let RenderState {
        scene,
        fx,
        draw,
        atmo,
        interp,
        ..
    } = rs;
    let (Some(physics), Some(anim)) = (draw.atmo.physics.as_ref(), fx.anim.as_ref()) else {
        return;
    };
    let snap_sq = interp.snap_sq();
    let layout = draw.atmo.ragdoll.as_ref();
    for (e, v) in Reader::World(world)
        .typed_rows::<record::Ragdoll>(layout)
        .unwrap_or_default()
    {
        let blend = v.blend.clamp(0.0, 1.0);
        let (Some(kept), Some(&palette)) = (atmo.rigs.get(&e), atmo.palettes.get(&e)) else {
            continue;
        };
        if blend <= 0.0 {
            continue;
        }
        let (Some(skeleton), Some(bodies)) = (
            anim.skeleton(kept.skeleton),
            physics.ragdoll_pose(Entity::from_bits(e)),
        ) else {
            continue;
        };
        let Some(skin) = skeleton.skins.get(kept.skin as usize) else {
            continue;
        };
        if !world
            .get::<og_anim::Skeleton>(Entity::from_bits(e))
            .is_ok_and(|s| s.asset == kept.skeleton && s.skin == kept.skin)
        {
            continue;
        }
        let Some(matrices) = scene
            .objects
            .joint_palettes
            .get_mut(palette as usize)
            .map(|p| &mut p.matrices)
        else {
            continue;
        };
        let (world_mat, alpha) = world_and_alpha(e);
        let prev = alpha
            .and_then(|_| interp.ragdoll_prev(e))
            .filter(|prev| prev.len() == bodies.len());
        let to_model = world_mat.inverse();
        let Some(animated_pose) = anim.pose(Entity::from_bits(e)) else {
            continue;
        };
        let mut animated = skeleton.model_matrices(&animated_pose);
        // Use the renderer's interpolated animation, including non-joint ancestors.
        for (j, &node) in skin.joints.iter().enumerate() {
            if let (Some(m), Some(ib)) = (matrices.get(j), skin.inverse_bind.get(j)) {
                animated[node as usize] = *m * ib.inverse();
            }
        }
        let bodies: Vec<(Vec3, Quat)> = bodies
            .iter()
            .enumerate()
            .map(|(bone, &(p, q))| match (alpha, prev) {
                (Some(a), Some(prev)) if prev[bone].0.distance_squared(p) <= snap_sq => {
                    let (p0, q0) = prev[bone];
                    let q1 = if q0.dot(q) < 0.0 { -q } else { q };
                    (p0.lerp(p, a), q0.slerp(q1, a))
                }
                _ => (p, q),
            })
            .collect();
        let simulated = simulated_nodes(
            skeleton.nodes.len(),
            skin,
            &kept.joints,
            &bodies,
            |bone| v.bone_mask.contains(&bone),
            to_model,
        );
        let blended = blend_ragdoll(
            &skeleton,
            skin,
            &kept.rig.bones,
            &kept.joints,
            &animated,
            &simulated,
            blend,
        );
        for (j, &node) in skin.joints.iter().enumerate() {
            if let (Some(m), Some(ib)) = (matrices.get_mut(j), skin.inverse_bind.get(j)) {
                *m = blended[node as usize] * *ib;
            }
        }
    }
}

/// The model-space matrix of each node a ragdoll's bone moves: the bone's
/// body (`bodies`, world space, rig order) through `to_model`, for the
/// bones `masked` keeps; `None` for the others.
pub(crate) fn simulated_nodes(
    nodes: usize,
    skin: &og_anim::Skin,
    joints: &[i32],
    bodies: &[(Vec3, Quat)],
    masked: impl Fn(u32) -> bool,
    to_model: Mat4,
) -> Vec<Option<Mat4>> {
    let mut simulated = vec![None; nodes];
    for (bone, &(p, q)) in bodies.iter().enumerate() {
        let Some(&node) = joints
            .get(bone)
            .and_then(|&j| usize::try_from(j).ok())
            .and_then(|j| skin.joints.get(j))
        else {
            continue;
        };
        if masked(bone as u32) && (node as usize) < nodes {
            simulated[node as usize] = Some(to_model * Mat4::from_rotation_translation(q, p));
        }
    }
    simulated
}

/// A skeleton's node matrices (model space) with a ragdoll blended in by
/// `blend` (og.Ragdoll.blend): each node turns from `animated` towards
/// `simulated` (its bone's body), or, with none, follows its parent's
/// simulated frame by its animated local transform. The simulation's
/// bone attachments and the drawn skin both pose from this.
pub(crate) fn blend_ragdoll(
    skeleton: &og_anim::SkeletonAsset,
    skin: &og_anim::Skin,
    bones: &[og_physics::RagdollBone],
    joints: &[i32],
    animated: &[Mat4],
    simulated: &[Option<Mat4>],
    blend: f32,
) -> Vec<Mat4> {
    let mut physical = vec![Mat4::IDENTITY; skeleton.nodes.len()];
    let mut blended = physical.clone();
    for (n, node) in skeleton.nodes.iter().enumerate() {
        let (ap, pp, bp) = if node.parent == og_anim::NONE {
            (Mat4::IDENTITY, Mat4::IDENTITY, Mat4::IDENTITY)
        } else {
            let p = node.parent as usize;
            (animated[p], physical[p], blended[p])
        };
        let local = ap.inverse() * animated[n];
        physical[n] = simulated[n].unwrap_or(pp * local);
        let (scale, rotation, translation) = local.to_scale_rotation_translation();
        let (_, target_rotation, target_translation) =
            (pp.inverse() * physical[n]).to_scale_rotation_translation();
        // Local translation stays animated for child bones: blending
        // their world positions shortens limbs. Only rig roots translate.
        let root = joints.iter().enumerate().any(|(b, &j)| {
            bones.get(b).is_some_and(|b| b.parent.is_none())
                && j >= 0
                && skin.joints.get(j as usize) == Some(&(n as u32))
        });
        let position = if root {
            translation.lerp(target_translation, blend)
        } else {
            translation
        };
        blended[n] = bp
            * Mat4::from_scale_rotation_translation(
                scale,
                og_core::math::quat_slerp(rotation, target_rotation, blend),
                position,
            );
    }
    blended
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_anim::{HumanoidMap, NONE, SkeletonAsset, SkeletonNode, Skin, Trs};

    /// The body joints of an MHR skeleton (its names, a T-pose of its own,
    /// facing +Z with `l_` on +X); `drop` leaves joints out.
    fn mhr_body(drop: &[&str]) -> SkeletonAsset {
        let mut joints: Vec<(&str, &str, [f32; 3])> = vec![
            ("body_world", "", [0., 0., 0.]),
            ("root", "body_world", [0., 0.92, 0.]),
            ("c_spine0", "root", [0., 0.95, -0.02]),
            ("c_spine1", "c_spine0", [0., 1.06, -0.02]),
            ("c_spine2", "c_spine1", [0., 1.17, -0.02]),
            ("c_spine3", "c_spine2", [0., 1.35, 0.]),
            ("c_neck", "c_spine3", [0., 1.48, 0.]),
            ("c_head", "c_neck", [0., 1.58, 0.]),
        ];
        let names: Vec<(String, String, [f32; 3])> = [("l", 1.0f32), ("r", -1.0)]
            .into_iter()
            .flat_map(|(s, x)| {
                [
                    ("clavicle", "c_spine3", [0.03, 1.44, 0.03]),
                    ("uparm", "clavicle", [0.18, 1.44, 0.]),
                    ("lowarm", "uparm", [0.45, 1.44, 0.]),
                    ("wrist_twist", "lowarm", [0.71, 1.44, 0.]),
                    ("wrist", "wrist_twist", [0.71, 1.44, 0.]),
                    ("middle1", "wrist", [0.8, 1.44, 0.005]),
                    ("upleg", "root", [0.09, 0.9, 0.]),
                    ("lowleg", "upleg", [0.09, 0.48, 0.]),
                    ("foot", "lowleg", [0.09, 0.07, 0.]),
                    ("talocrural", "foot", [0.09, 0.07, 0.]),
                    ("ball", "talocrural", [0.09, 0.02, 0.12]),
                ]
                .map(|(n, p, [a, b, c])| {
                    let parent = if p == "root" || p.starts_with("c_") {
                        p.to_string()
                    } else {
                        format!("{s}_{p}")
                    };
                    (format!("{s}_{n}"), parent, [a * x, b, c])
                })
            })
            .collect();
        joints.extend(names.iter().map(|(n, p, at)| (n.as_str(), p.as_str(), *at)));
        joints.retain(|j| !drop.contains(&j.0));
        let at = |name: &str| joints.iter().position(|j| j.0 == name);
        let nodes = joints
            .iter()
            .map(|(name, parent, p)| {
                let (parent, origin) =
                    at(parent).map_or((NONE, Vec3::ZERO), |i| (i as u32, Vec3::from(joints[i].2)));
                SkeletonNode {
                    name: name.to_string(),
                    parent,
                    rest: Trs::new(Vec3::from(*p) - origin, Quat::IDENTITY, Vec3::ONE),
                    mesh: NONE,
                }
            })
            .collect();
        let mut s = SkeletonAsset {
            nodes,
            ..Default::default()
        };
        let joints: Vec<u32> = (0..s.nodes.len() as u32).collect();
        let model = s.model_matrices(&s.rest_pose());
        let inverse_bind = joints
            .iter()
            .map(|&j| model[j as usize].inverse())
            .collect();
        s.skins.push(Skin {
            name: "body".into(),
            joints,
            inverse_bind,
        });
        s
    }

    #[test]
    fn a_humanoid_ragdoll_has_the_standard_bodies_hinges_and_shares() {
        let s = mhr_body(&[]);
        let rig = rig_from_humanoid(&s, &HumanoidMap::detect(&s), 0, 70.0).unwrap();
        let name = |b: &RagdollBoneDesc| {
            s.nodes[s.skins[0].joints[b.joint as usize] as usize]
                .name
                .as_str()
        };
        let bone = |n: &str| rig.bones.iter().find(|b| name(b) == n).unwrap();
        let parent = |n: &str| name(&rig.bones[bone(n).parent as usize]);
        let mut names: Vec<&str> = rig.bones.iter().map(name).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "c_neck",
                "c_spine1",
                "c_spine3",
                "l_lowarm",
                "l_lowleg",
                "l_talocrural",
                "l_uparm",
                "l_upleg",
                "l_wrist",
                "r_lowarm",
                "r_lowleg",
                "r_talocrural",
                "r_uparm",
                "r_upleg",
                "r_wrist",
                "root"
            ]
        );
        for (child, of) in [
            ("c_spine1", "root"),
            ("c_spine3", "c_spine1"),
            ("c_neck", "c_spine3"),
            ("l_uparm", "c_spine3"),
            ("r_wrist", "r_lowarm"),
            ("l_upleg", "root"),
            ("l_talocrural", "l_lowleg"),
        ] {
            assert_eq!(parent(child), of, "{child}");
        }
        let total: f32 = rig.bones.iter().map(|b| b.mass).sum();
        assert!((total - 70.0).abs() < 1e-3, "{total}");
        assert!((bone("l_upleg").mass - 7.0).abs() < 1e-4);
        let mut hinged: Vec<&str> = rig
            .bones
            .iter()
            .filter(|b| b.joint_kind == wire::RagdollJointKind::Hinge)
            .map(name)
            .collect();
        hinged.sort();
        assert_eq!(hinged, ["l_lowarm", "l_lowleg", "r_lowarm", "r_lowleg"]);
        // Bending (positive about the hinge axis, as og-physics limits it)
        // folds the shin back and the forearm forwards.
        let bent_tip = |n: &str| {
            let b = bone(n);
            let axis = b.quaternion * b.hinge_axis;
            og_core::math::quat_from_axis_angle(axis, 1.0) * (b.quaternion * b.axis)
        };
        for side in ["l", "r"] {
            assert!(bent_tip(&format!("{side}_lowleg")).z < -0.5);
            assert!(bent_tip(&format!("{side}_lowarm")).z > 0.5);
            let b = bone(&format!("{side}_lowleg"));
            assert_eq!((b.twist_min, b.twist_max), (-0.05, 2.5));
        }
        // The head reaches past its joint; a foot to past its toes.
        let head = bone("c_neck");
        assert!((head.length - 0.3).abs() < 1e-4 && (head.quaternion * head.axis).y > 0.99);
        let foot = bone("l_talocrural");
        assert!((foot.quaternion * foot.axis).z > 0.9 && foot.shape == wire::RagdollBoneShape::Box);
    }

    #[test]
    fn a_humanoid_without_legs_is_refused_and_one_without_hands_keeps_their_mass() {
        let s = mhr_body(&["l_upleg", "l_lowleg", "l_foot", "l_talocrural", "l_ball"]);
        let e = rig_from_humanoid(&s, &HumanoidMap::detect(&s), 0, 70.0).unwrap_err();
        assert!(
            e.contains("leftUpperLeg") && e.contains("leftLowerLeg"),
            "{e}"
        );
        let s = mhr_body(&["l_wrist", "l_middle1"]);
        let rig = rig_from_humanoid(&s, &HumanoidMap::detect(&s), 0, 70.0).unwrap();
        assert_eq!(rig.bones.len(), 15);
        let total: f32 = rig.bones.iter().map(|b| b.mass).sum();
        assert!((total - 70.0).abs() < 1e-3, "{total}");
    }
}
