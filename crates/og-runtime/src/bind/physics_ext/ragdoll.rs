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
            // A hinge is the oriented normal of the bend plane. Its cofactor
            // transform preserves both perpendicularity and the sign of flexion.
            let [x, y, z] = [stretch.x_axis, stretch.y_axis, stretch.z_axis].map(|v| v.truncate());
            let normals = glam::Mat3::from_cols(y.cross(z), z.cross(x), x.cross(y));
            for b in &mut rig.bones {
                let direction = stretch.transform_vector3(b.rest.1 * b.axis * b.length);
                let hinge = normals * (b.rest.1 * b.hinge_axis);
                let twist = stretch.transform_vector3(b.rest.1 * b.twist_axis);
                let (_, rotation, position) = (stretch
                    * Mat4::from_rotation_translation(b.rest.1, b.rest.0))
                .to_scale_rotation_translation();
                b.rest = (position, unit(rotation));
                b.length = direction.length();
                b.axis = b.rest.1.conjugate() * direction.normalize_or(Vec3::Y);
                if b.joint_kind == 1 {
                    b.hinge_axis = b.rest.1.conjugate() * hinge.normalize_or_zero();
                } else {
                    b.twist_axis = b.rest.1.conjugate() * twist.normalize_or_zero();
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
            twist_axis: b.twist_axis,
            hinge_axis: b.hinge_axis,
            swing: b.swing,
            twist_min: b.twist_min,
            radius: b.radius,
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
/// (a leaf gets 60% of its parent's length, pointing on; a person's foot
/// points to its toes or, with none, ahead: pointing on it would stand in
/// the ground).
pub(crate) fn rig_from_skeleton(
    s: &og_anim::SkeletonAsset,
    map: &og_anim::HumanoidMap,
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
    // Measure the full skeleton, not the selected subset. Decompose the
    // same model matrices as the bodies so limit axes are already local.
    let model: Vec<_> = s
        .model_matrices(&s.rest_pose())
        .into_iter()
        .map(|m| {
            let (scale, rotation, position) = m.to_scale_rotation_translation();
            og_anim::Trs::new(position, unit(rotation), scale)
        })
        .collect();
    let limits = map.joint_limits(&model);
    let rest = map.inspect_rest(s, &model);
    // Where a person's foot points from its ankle, and whether that is as far as it goes.
    let foot = |node: u32| {
        let name = ["leftFoot", "rightFoot"]
            .into_iter()
            .find(|name| map.node(name) == Some(node))?;
        let toes = rest.segments[og_anim::human_bone(name)?];
        toes.map(|d| (d, true)).or(rest.forward.map(|d| (d, false)))
    };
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
        let position = model[node as usize].translation;
        let rotation = model[node as usize].rotation;
        let child = order
            .iter()
            .copied()
            .find(|&c| parent_joint(skin.joints[c]) == Some(j));
        let parent = parent_joint(node).and_then(bone_of);
        let (length, axis) = match child {
            Some(c) => {
                let d = model[skin.joints[c] as usize].translation - position;
                (d.length(), rotation.conjugate() * d)
            }
            None => {
                let pl = parent.map_or(0.2, |p| lengths[p] * 0.6);
                let (dir, measured) = foot(node).unwrap_or_else(|| {
                    let on = parent_joint(node)
                        .map(|p| position - model[skin.joints[p] as usize].translation);
                    (on.unwrap_or(Vec3::Y), false)
                });
                let length = if measured { dir.length() } else { pl };
                (length, rotation.conjugate() * dir)
            }
        };
        let length = length.max(0.02);
        lengths.push(length);
        let axis = axis.normalize_or(Vec3::Y);
        let mut bone = RagdollBoneDesc {
            parent: parent.map_or(-1, |p| p as i32),
            position,
            quaternion: rotation,
            length,
            axis,
            joint: j as i32,
            ..Default::default()
        };
        if let Some(limit) = limits.get(&node) {
            if limit.swing == 0.0 {
                bone.joint_kind = wire::RagdollJointKind::Hinge;
                bone.hinge_axis = limit.axis;
            } else {
                bone.twist_axis = limit.axis;
                bone.swing = limit.swing;
            }
            bone.twist_min = limit.twist_min;
            bone.twist_max = limit.twist_max;
        } else if parent.is_some() {
            // Expose the generated range to authors. Explicit zeroes in a
            // hand-written rig must still reach physics as unrestricted.
            bone.swing = 0.9;
            bone.twist_min = -0.9;
            bone.twist_max = 0.9;
        }
        bones.push(bone);
    }
    Ok(RagdollRigDesc {
        bones,
        skeleton: 0,
        skin: index,
    })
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
                let Ok(mut render) = eng.render.try_borrow_mut_detached() else {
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
        let (s, map) = crate::bind::anim::humanoid_of(&anim, skeleton as u64, "skeleton")?;
        let selected: Vec<u32> = wire::decode(Some(bones), "bones")?;
        let selection: wire::RagdollSkinDesc = wire::decode(desc, "desc")?;
        let mut rig = rig_from_skeleton(&s, &map, &selected, selection.skin)?;
        rig.skeleton = skeleton as u64;
        Ok(rig)
    })()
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
    let mut driven = Vec::new();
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
        // The shapes follow the body as it lies, not the animation.
        anim.drive_nodes(Entity::from_bits(e), kept.skeleton, &blended, &mut driven);
        for &(_, at, mesh) in fx.driven_instances.iter().filter(|d| d.0 == e) {
            let weights = &mut scene.objects.skinned_instances[at].morph_weights;
            for d in driven.iter().filter(|d| d.mesh == mesh) {
                weights[d.target as usize] = d.weight;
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
        let (scale, _, translation) = local.to_scale_rotation_translation();
        let target_translation = (pp.inverse() * physical[n])
            .to_scale_rotation_translation()
            .2;
        // Each bone turns as the model sees it, not within its parent: an arm
        // that lies on the ground in both poses stays on it in between.
        let (size, from, _) = animated[n].to_scale_rotation_translation();
        let (_, to, _) = physical[n].to_scale_rotation_translation();
        let turned = og_core::math::quat_slerp(from, to, blend);
        let (_, rotation, _) = (bp.inverse()
            * Mat4::from_scale_rotation_translation(size, turned, Vec3::ZERO))
        .to_scale_rotation_translation();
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
        blended[n] = bp * Mat4::from_scale_rotation_translation(scale, rotation, position);
    }
    blended
}

#[test]
fn generated_limits_follow_nodes_not_skin_order_or_collider_axes() {
    use og_anim::{NONE, SkeletonAsset, SkeletonNode, Skin, Trs};
    let node = |name: &str, parent, t, q| SkeletonNode {
        name: name.into(),
        parent,
        mesh: NONE,
        rest: Trs::new(t, q, Vec3::ONE),
    };
    let id = Quat::IDENTITY;
    let turn = og_core::math::quat_from_axis_angle(Vec3::Z, 0.6);
    let skeleton = SkeletonAsset {
        nodes: vec![
            node("hips", NONE, Vec3::ZERO, id),
            node("thigh.L", 0, Vec3::X, id),
            node("shin.L", 1, -Vec3::Y, turn),
            node("foot.L", 2, turn.conjugate() * Vec3::new(0., -1., -0.2), id),
            node("thigh.R", 0, -Vec3::X, id),
            node("head", 0, Vec3::Y + Vec3::Z, turn),
        ],
        skins: vec![Skin {
            name: String::new(),
            joints: vec![2, 5, 0, 1, 3, 4],
            inverse_bind: vec![Mat4::IDENTITY; 6],
        }],
        ..Default::default()
    };
    // Foot and opposite leg are needed for measurement but not simulated.
    let map = og_anim::HumanoidMap::detect(&skeleton);
    let desc = rig_from_skeleton(&skeleton, &map, &[0, 1, 2, 3], 0).unwrap();
    let rig = rig_of(desc).unwrap().physics_rig();
    let limits = map.joint_limits(&skeleton.model_space(&skeleton.rest_pose()));
    let bone = |joint| &rig.bones[rig.joints.iter().position(|&j| j == joint).unwrap()];
    let knee = bone(0);
    assert_eq!(knee.joint_kind, 1);
    assert!((knee.rest.1 * knee.hinge_axis).abs_diff_eq(Vec3::X, 1e-5));
    assert!(knee.twist_min < 0.0);
    assert!((knee.twist_min - limits[&2].twist_min).abs() < 1e-5);
    assert!((knee.twist_max - limits[&2].twist_max).abs() < 1e-5);
    let head = bone(1);
    assert_eq!(head.joint_kind, 0);
    assert_eq!(head.swing, limits[&5].swing);
    assert!((head.rest.1 * head.twist_axis).abs_diff_eq(Vec3::Y, 1e-5));
    assert!((head.rest.1 * head.axis).abs_diff_eq((Vec3::Y + Vec3::Z).normalize(), 1e-5));

    // A foot points ahead, not on from the shin into the ground; to its toes if it has any.
    let foot = |s: &SkeletonAsset| {
        let desc = rig_from_skeleton(s, &og_anim::HumanoidMap::detect(s), &[0, 2, 3, 4], 0);
        let bones = rig_of(desc.unwrap()).unwrap().physics_rig().bones;
        let b = bones.last().unwrap().clone();
        b.rest.1 * b.axis * b.length
    };
    let ahead = foot(&skeleton);
    assert!(ahead.normalize().abs_diff_eq(Vec3::Z, 1e-5), "{ahead}");
    let mut toed = skeleton.clone();
    let toes = Vec3::new(0., -0.1, 0.3);
    toed.nodes
        .push(node("toes.L", 3, turn.conjugate() * toes, id));
    let to_toes = foot(&toed);
    assert!(to_toes.abs_diff_eq(toes, 1e-5), "{to_toes}");
}

#[test]
fn generated_tail_keeps_authored_limits_and_bend_plane_under_stretch() {
    let mut s = og_anim::SkeletonAsset::default();
    for (name, parent) in [("rump", og_anim::NONE), ("tail", 0)] {
        s.nodes.push(og_anim::SkeletonNode {
            name: name.into(),
            parent,
            mesh: og_anim::NONE,
            rest: og_anim::Trs::new(Vec3::X + Vec3::Y, Quat::IDENTITY, Vec3::ONE),
        });
    }
    s.skins.push(og_anim::Skin {
        name: String::new(),
        joints: vec![0, 1],
        inverse_bind: vec![Mat4::IDENTITY; 2],
    });
    let mut desc = rig_from_skeleton(&s, &og_anim::HumanoidMap::detect(&s), &[0, 1], 0).unwrap();
    let tail = &mut desc.bones[1];
    assert_eq!(
        (tail.swing, tail.twist_min, tail.twist_max),
        (0.9, -0.9, 0.9)
    );
    tail.joint_kind = wire::RagdollJointKind::Hinge;
    tail.hinge_axis = Vec3::X - Vec3::Y;
    tail.twist_min = -0.4;
    tail.twist_max = 0.7;
    let mut kept = rig_of(desc).unwrap();
    kept.stretch = Some(Mat4::from_scale(Vec3::new(2., 1., 1.)));
    let rig = kept.physics_rig();
    let tail = &rig.bones[1];
    assert_eq!((tail.twist_min, tail.twist_max), (-0.4, 0.7));
    assert!(tail.hinge_axis.dot(tail.axis).abs() < 1e-5);
}
