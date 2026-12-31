//! Clip mirroring, foot plants and humanoid motion retargeting.

use super::*;

/// The node name on the other side: the side tokens the naming schemes
/// read swapped (a `Left`/`Right` prefix after any namespace, as Mixamo,
/// Unity and plain names write it; VRM's `_L_`/`_R_`; a `.L`, `_R`, `.left`,
/// `_l` suffix, as Blender, Rigify and Unreal write it), keeping the case;
/// `None` for a name with no side.
pub fn mirror_name(name: &str) -> Option<String> {
    let cut = name.rfind([':', '|']).map_or(0, |i| i + 1);
    let (ns, local) = name.split_at(cut);
    for (a, b) in [("Left", "Right"), ("left", "right"), ("LEFT", "RIGHT")] {
        for (from, to) in [(a, b), (b, a)] {
            if let Some(rest) = local.strip_prefix(from) {
                return Some(format!("{ns}{to}{rest}"));
            }
        }
    }
    for (from, to) in [
        ("_L_", "_R_"),
        ("_R_", "_L_"),
        ("_l_", "_r_"),
        ("_r_", "_l_"),
    ] {
        if let Some(i) = local.find(from) {
            return Some(format!(
                "{ns}{}{to}{}",
                &local[..i],
                &local[i + from.len()..]
            ));
        }
    }
    for sep in ['.', '_', '-', ' '] {
        for (a, b) in [
            ("Left", "Right"),
            ("left", "right"),
            ("LEFT", "RIGHT"),
            ("L", "R"),
            ("l", "r"),
        ] {
            for (from, to) in [(a, b), (b, a)] {
                if let Some(rest) = local.strip_suffix(from)
                    && rest.ends_with(sep)
                {
                    return Some(format!("{ns}{rest}{to}"));
                }
            }
        }
    }
    None
}

/// Pair the humanoid roles of `map` first. Other nodes use [`mirror_name`]:
/// themselves for unsided names, [`NONE`] for unmatched sided names.
fn mirror_pairs(skeleton: &SkeletonAsset, map: &HumanoidMap) -> Vec<u32> {
    let mut pairs: Vec<u32> = (0..skeleton.nodes.len())
        .map(|i| match mirror_name(&skeleton.nodes[i].name) {
            None => i as u32,
            Some(other) => skeleton
                .node(&other)
                .filter(|&k| {
                    mirror_name(&skeleton.nodes[k as usize].name).as_deref()
                        == Some(skeleton.nodes[i].name.as_str())
                })
                .unwrap_or(NONE),
        })
        .collect();
    for [left, right] in [ARM, LEG, FINGERS] {
        for offset in 0..right - left {
            let (a, b) = (map.nodes[left + offset], map.nodes[right + offset]);
            if a != NONE && b != NONE {
                pairs[a as usize] = b;
                pairs[b as usize] = a;
            }
        }
    }
    // A semantic pair can displace an unrelated name match.
    for i in 0..pairs.len() {
        if pairs[i] != NONE && pairs[pairs[i] as usize] != i as u32 {
            pairs[i] = NONE;
        }
    }
    pairs
}

/// `v` reflected in the model's x = 0 plane.
fn reflect(v: Vec3) -> Vec3 {
    Vec3::new(-v.x, v.y, v.z)
}

/// A rotation reflected in the model's x = 0 plane (`M q M`).
fn reflect_rotation(q: Quat) -> Quat {
    Quat::from_xyzw(q.x, -q.y, -q.z, q.w)
}

/// `clip` (made for `skeleton`) played on the other side: every frame
/// reflected in the model's x = 0 plane, each node taking its
/// counterpart's motion: the bone `map` gives the same role on the other
/// side, else the node of the mirrored name ([`mirror_name`]). Rotations move in model space
/// (a node's model rotation is its counterpart's change from rest,
/// reflected, applied to its own rest), so left and right bone frames need
/// not mirror each other; translations are the counterpart's travel from
/// rest, reflected (root motion's x and yaw flip); scales and blendshape
/// weights are copied, visibility channels move to the counterpart.
/// Assumes a symmetric rest pose. A node gets a channel
/// when it or its counterpart is animated; a sided node without a
/// counterpart gets none (it keeps its rest pose). Mirroring twice gives
/// the clip back. Same name, duration, rate and markers.
pub fn mirror(skeleton: &SkeletonAsset, clip: &ClipAsset, map: &HumanoidMap) -> Result<ClipAsset> {
    if map
        .nodes
        .iter()
        .any(|&n| n != NONE && n as usize >= skeleton.nodes.len())
    {
        return Err(invalid("the mirror map names a missing node".into()));
    }
    clip.validate()?;
    let pairs = mirror_pairs(skeleton, map);
    let binding = bind(skeleton, clip);
    let n = skeleton.nodes.len();
    let animated = |node: u32, path: ChannelPath| {
        node != NONE
            && clip
                .channels
                .iter()
                .zip(&binding)
                .any(|(c, &b)| b == node && c.path == path)
    };
    let wants = |path: ChannelPath| -> Vec<bool> {
        (0..n)
            .map(|i| pairs[i] != NONE && (animated(i as u32, path) || animated(pairs[i], path)))
            .collect()
    };
    let (rot, pos, scl) = (
        wants(ChannelPath::Rotation),
        wants(ChannelPath::Translation),
        wants(ChannelPath::Scale),
    );
    let rest_pose = skeleton.rest_pose();
    let rest = model(skeleton, &rest_pose);
    let mut samples: Vec<[Vec<f32>; 3]> = vec![Default::default(); n];
    for i in 0..clip.frames {
        let t = (i as f32 / clip.rate).min(clip.duration);
        let mut src = Pose::rest(skeleton);
        sample(skeleton, clip, &binding, t, NONE, &mut src);
        let ms = model(skeleton, &src.nodes);
        let mut pose = rest_pose.clone();
        let mut mt: Vec<Trs> = Vec::with_capacity(n);
        for j in 0..n {
            let parent = parent_model(skeleton, &mt, j);
            let k = pairs[j] as usize;
            if rot[j] {
                let change = ms[k].rotation * rest[k].rotation.conjugate();
                let want = unit(reflect_rotation(change) * rest[j].rotation);
                pose[j].rotation = unit(parent.rotation.conjugate() * want);
            }
            if pos[j] {
                let at = rest[j].translation + reflect(ms[k].translation - rest[k].translation);
                pose[j].translation = parent.inverse_transform_point(at);
                samples[j][0].extend_from_slice(&pose[j].translation.to_array());
            }
            if scl[j] {
                pose[j].scale = src.nodes[k].scale;
                samples[j][2].extend_from_slice(&pose[j].scale.to_array());
            }
            mt.push(parent.mul(&pose[j]));
        }
        for j in 0..n {
            if rot[j] {
                samples[j][1].extend_from_slice(&pose[j].rotation.to_array());
            }
        }
    }
    let mut channels = Vec::new();
    for (j, s) in samples.into_iter().enumerate() {
        for (path, lanes, data) in [
            (ChannelPath::Translation, 3, &s[0]),
            (ChannelPath::Rotation, 4, &s[1]),
            (ChannelPath::Scale, 3, &s[2]),
        ] {
            if !data.is_empty() {
                channels.push(Channel {
                    node: j as u32,
                    node_name: skeleton.nodes[j].name.clone(),
                    path,
                    step: false,
                    lanes,
                    samples: data.clone().into(),
                });
            }
        }
    }
    for (c, &b) in clip.channels.iter().zip(&binding) {
        if c.path == ChannelPath::Weights && b != NONE {
            channels.push(Channel {
                node: b,
                node_name: skeleton.nodes[b as usize].name.clone(),
                ..c.clone()
            });
        }
    }
    channels.extend(crate::visibility::mirrored(
        skeleton, clip, &binding, &pairs,
    ));
    let mut out = ClipAsset {
        channels,
        ..clip.clone()
    };
    let p = &mut out.placement;
    p.start_yaw = -p.start_yaw;
    p.relative_yaw = -p.relative_yaw;
    p.offset_x = -p.offset_x;
    p.velocity_x = -p.velocity_x;
    out.validate()?;
    Ok(out)
}

/// How far above its lowest a foot may be and still be planted, in the
/// skeleton's model units: 5 mm.
pub const PLANT_HEIGHT: f32 = 0.005;

/// Contact candidates under the ankle and ball. A low point can still be
/// travelling: FootLock checks its world motion after blending and root motion.
#[derive(Clone, Debug, PartialEq)]
pub struct FootPlants {
    /// Lower sole point at each frame, in model space.
    pub heights: Vec<f32>,
    /// The lowest of them (the clip's ground for this foot).
    pub lowest: f32,
    pub(crate) offsets: [Vec3; 2],
    pub(crate) toe_support: Option<(u32, Vec3)>,
    pub(crate) estimated_tip: bool,
    contacts: Vec<[f32; 2]>,
}

impl FootPlants {
    /// The plants of node `foot` of `skeleton` over `clip` (made for it).
    pub fn new(skeleton: &SkeletonAsset, clip: &ClipAsset, foot: u32) -> FootPlants {
        let map = HumanoidMap::detect(skeleton);
        Self::with_map(skeleton, clip, foot, &map)
    }

    pub(crate) fn with_map(
        skeleton: &SkeletonAsset,
        clip: &ClipAsset,
        foot: u32,
        map: &HumanoidMap,
    ) -> FootPlants {
        let binding = bind(skeleton, clip);
        let rest = model(skeleton, &skeleton.rest_pose());
        let ankle = rest[foot as usize];
        let mut offsets = [Vec3::ZERO; 2];
        let mut shoe = None;
        if let Some(side) = LEG.iter().position(|&l| map.nodes[l + 2] == foot) {
            let depth = foot_y(&rest, map, side).max(0.);
            let toe = map.nodes[LEG[side] + 3];
            let ball = if toe == NONE {
                Vec3::ZERO
            } else {
                let toe = toe as usize;
                let ball = rest[toe].translation - ankle.translation;
                if depth > 0. {
                    shoe = Some((toe, depth, ball, toe_tip(skeleton, &rest, toe)));
                }
                ball
            };
            offsets = [Vec3::ZERO, ball].map(|p| ankle.rotation.conjugate() * p.with_y(-depth));
        }
        let contacts: Vec<_> = (0..clip.frames)
            .map(|i| {
                let t = (i as f32 / clip.rate).min(clip.duration);
                let mut pose = Pose::rest(skeleton);
                sample(skeleton, clip, &binding, t, NONE, &mut pose);
                let joints = model(skeleton, &pose.nodes);
                let at = joints[foot as usize];
                // Use the same rolling heel and articulated toe as retargeting.
                // The lock still tracks fixed material points for velocity.
                if let Some((toe, depth, ball, tip)) = shoe {
                    let turn = at.rotation * ankle.rotation.conjugate();
                    let bend = joints[toe].rotation * rest[toe].rotation.conjugate();
                    return sole_depths(depth, ball, tip, turn, bend).map(|d| at.translation.y - d);
                }
                offsets.map(|offset| (at.translation + at.rotation * offset).y)
            })
            .collect();
        let heights: Vec<_> = contacts.iter().map(|p| p[0].min(p[1])).collect();
        let lowest = heights.iter().copied().fold(f32::MAX, f32::min);
        FootPlants {
            heights,
            lowest,
            offsets,
            estimated_tip: shoe.is_some_and(|(_, _, _, tip)| tip == Vec3::ZERO),
            toe_support: shoe.and_then(|(toe, height, ball, tip)| {
                let joint = rest[toe];
                if joint.scale.abs().min_element() < 1e-8 {
                    return None;
                }
                let depth = (height + ball.y).max(0.);
                // A terminal toe has no end marker. Extend the last segment
                // for swing clearance only; never plant an estimated tip.
                let tip = if tip == Vec3::ZERO {
                    ball.with_y(0.).try_normalize()? * (ball.length() + depth)
                } else {
                    tip
                };
                let local = joint.rotation.conjugate() * tip.with_y(-depth);
                Some((toe as u32, local / joint.scale))
            }),
            contacts,
        }
    }

    /// Whether the foot is planted at frame `frame`.
    pub fn planted(&self, frame: usize) -> bool {
        self.heights
            .get(frame)
            .is_some_and(|&h| h <= self.lowest + PLANT_HEIGHT)
    }

    /// Whether the foot is planted at clip time `t` of `clip` (the clip the
    /// plants were made from): its height interpolated between the frames
    /// around `t`, as the frames are.
    pub fn planted_at(&self, clip: &ClipAsset, t: f32) -> bool {
        self.contacts_at(clip, t).into_iter().any(|low| low)
    }

    pub(crate) fn contacts_at(&self, clip: &ClipAsset, t: f32) -> [bool; 2] {
        let p = clip.frame_pos(t);
        let (Some(a), Some(b)) = (self.contacts.get(p.i0), self.contacts.get(p.i1)) else {
            return [false; 2];
        };
        [0, 1].map(|j| a[j] + (b[j] - a[j]) * p.frac <= self.lowest + PLANT_HEIGHT)
    }
}

/// How [`retarget`] pairs the joints.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct RetargetOptions {
    /// Non-humanoid source=target pairs. Other joints match by name.
    pub bones: Vec<String>,
}

/// What [`retarget`] made.
#[derive(Clone, Debug, PartialEq)]
pub struct Retargeted {
    /// The clip for the target skeleton (same name, duration, rate and markers).
    pub clip: ClipAsset,
    /// The leg-length ratio target / source the hips' travel was scaled by.
    pub scale: f32,
    /// Standard bones mapped on both rigs.
    pub bones: u32,
    /// Twist bones of the target driven from their limb segments.
    pub twists: u32,
    /// The quarter turn about +Y, in degrees counter-clockwise seen from
    /// above (0, 90, 180 or 270), the source was given so it faces as the
    /// target does.
    pub turn: u32,
}

/// The quarter turn about +Y that best carries the source's mapped rest
/// joints onto the target's, each about its own centroid, seen from
/// above: its degrees and rotation. The least-squares angle has `cos ∝
/// Σ a·b` and `sin ∝ Σ a×b` over the horizontal parts (`a` source, `b`
/// target); the quarter turn nearest it is picked from those two sums
/// alone, ties to the smaller turn, and a skeleton whose joints barely
/// spread sideways (a spine alone) is not turned, so one that faces as
/// the target does is left exactly as it is.
fn facing(pairs: &[(Vec3, Vec3)]) -> (u32, Quat) {
    if pairs.is_empty() {
        return (0, Quat::IDENTITY);
    }
    let n = pairs.len() as f32;
    let (ca, cb) = pairs
        .iter()
        .fold((Vec3::ZERO, Vec3::ZERO), |(x, y), (a, b)| (x + *a, y + *b));
    let (ca, cb) = (ca / n, cb / n);
    // Seen from above with +Y up, a turn about +Y takes z towards x.
    let (mut dot, mut cross, mut size) = (0f32, 0f32, 0f32);
    for (a, b) in pairs {
        let (a, b) = (*a - ca, *b - cb);
        dot += a.z * b.z + a.x * b.x;
        cross += a.z * b.x - a.x * b.z;
        size += (a.z * a.z + a.x * a.x).sqrt() * (b.z * b.z + b.x * b.x).sqrt();
    }
    let half = std::f32::consts::FRAC_1_SQRT_2;
    if dot.abs() + cross.abs() <= 1e-3 * size || (dot.abs() >= cross.abs() && dot >= 0.0) {
        (0, Quat::IDENTITY)
    } else if dot.abs() >= cross.abs() {
        (180, Quat::from_xyzw(0.0, 1.0, 0.0, 0.0))
    } else if cross > 0.0 {
        (90, Quat::from_xyzw(0.0, half, 0.0, half))
    } else {
        (270, Quat::from_xyzw(0.0, -half, 0.0, half))
    }
}

/// The height of the foot of `leg` (0 left, 1 right) above the ground the
/// character stands on: the rig's `footHeight`, else the rest pose's.
pub(super) fn foot_y(rest: &[Trs], map: &HumanoidMap, leg: usize) -> f32 {
    map.foot_height
        .map_or(rest[map.nodes[LEG[leg] + 2] as usize].translation.y, |h| {
            h[leg]
        })
}

fn toe_tip(skeleton: &SkeletonAsset, rest: &[Trs], toe: usize) -> Vec3 {
    skeleton
        .nodes
        .iter()
        .position(|n| n.parent == toe as u32)
        .map_or(Vec3::ZERO, |end| {
            rest[end].translation - rest[toe].translation
        })
}

/// Depth below the ankle at the heel and forefoot (ball or toe tip).
/// The skeleton has no vertices: approximate the heel
/// by a disk of radius half the ankle height. The toe can bend separately.
fn sole_depths(height: f32, ball: Vec3, tip: Vec3, foot: Quat, toe: Quat) -> [f32; 2] {
    let up = foot.conjugate() * Vec3::Y;
    let heel = height * (up.y + 0.5 * up.with_y(0.).length());
    let at_ball = (foot * ball).y;
    let depth = (height + ball.y).max(0.);
    let under_ball = at_ball - up.y * depth;
    let under_tip = at_ball + (toe * tip.with_y(-depth)).y;
    [heel, -under_ball.min(under_tip)]
}

/// A twist bone of the target (a node no standard bone maps whose name
/// says `twist`, or a Rigify deform segment `….001`) on the limb segment
/// from standard bone `a` to the next one, `c`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TwistBone {
    pub(crate) node: usize,
    /// The segment's first standard humanoid role, independent of node order.
    role: usize,
    /// The segment's bone and the next bone's node; `a`'s parent node.
    pub(crate) a: usize,
    pub(crate) c: usize,
    parent: Option<usize>,
    /// The segment's direction in `a`'s frame (towards `c` at rest).
    axis: Vec3,
    /// How far along the segment the twist bone sits, 0 at `a` to 1 at `c`.
    at: f32,
}

/// Whether a node name is a twist bone's.
fn twist_name(name: &str) -> bool {
    let lower = local_name(name).to_lowercase();
    lower.contains("twist")
        || (lower.starts_with("def-")
            && lower.len() > 4
            && lower[lower.len() - 4..].starts_with('.')
            && lower[lower.len() - 3..].bytes().all(|b| b.is_ascii_digit()))
}

/// The twist of rotation `q` about unit `axis`, in radians.
fn twist_angle(q: Quat, axis: Vec3, role: usize) -> f32 {
    let p = Vec3::new(q.x, q.y, q.z).dot(axis);
    // A deeply flexed knee has very little axial motion. Normalizing its
    // swing-twist projection amplifies small bind-axis errors as w approaches
    // zero. Keep the unnormalized projection here, but preserve elbow roll.
    if LEG.iter().any(|&hip| role == hip + 1) {
        return og_core::math::atan2(2.0 * q.w * p, 1.0 - 2.0 * p * p);
    }
    let (p, w) = if q.w < 0.0 { (-p, -q.w) } else { (p, q.w) };
    2.0 * og_core::math::atan2(p, w)
}

/// The twist bones of `skeleton` (mapped by `map`), on the upper and
/// lower arm and leg segments whose next bone is mapped.
pub(crate) fn twist_bones(
    skeleton: &SkeletonAsset,
    map: &HumanoidMap,
    rest: &[Trs],
) -> Vec<TwistBone> {
    let mapped = |n: usize| map.nodes.iter().position(|&m| m as usize == n);
    let mut out = Vec::new();
    for (n, node) in skeleton.nodes.iter().enumerate() {
        if mapped(n).is_some() || !twist_name(&node.name) {
            continue;
        }
        // The nearest mapped ancestor is the segment.
        let mut p = node.parent;
        let a_bone = loop {
            if p == NONE {
                break None;
            }
            if let Some(b) = mapped(p as usize) {
                break Some(b);
            }
            p = skeleton.nodes[p as usize].parent;
        };
        let Some(ab) = a_bone else { continue };
        let segment = [
            ARM[0] + 1,
            ARM[0] + 2,
            ARM[1] + 1,
            ARM[1] + 2,
            LEG[0],
            LEG[0] + 1,
        ]
        .into_iter()
        .chain([LEG[1], LEG[1] + 1])
        .any(|b| b == ab);
        if !segment || map.nodes[ab + 1] == NONE {
            continue;
        }
        let (a, c) = (map.nodes[ab] as usize, map.nodes[ab + 1] as usize);
        let along = rest[c].translation - rest[a].translation;
        let len2 = along.length_squared();
        if len2 < 1e-12 {
            continue;
        }
        let local = rest[a].inverse_transform_point(rest[c].translation);
        let axis = local / local.length();
        let at = og_core::math::segment_t(
            rest[n].translation,
            rest[a].translation,
            rest[c].translation,
        );
        let parent = match skeleton.nodes[a].parent {
            NONE => None,
            q => Some(q as usize),
        };
        out.push(TwistBone {
            node: n,
            role: ab,
            a,
            c,
            parent,
            axis,
            at,
        });
    }
    out
}

/// Turns each of `twists` in `pose` (whose model space is `fk`; `rest` is
/// the rest pose's) to a linear share of its segment's twist, from none
/// relative to the segment's parent at its head to the next bone's at its
/// end. Every node `keep` names keeps its model rotation from `fk`; the
/// others keep their local rotation.
pub(crate) fn share_twist(
    skeleton: &SkeletonAsset,
    twists: &[&TwistBone],
    rest: &[Trs],
    fk: &[Trs],
    pose: &mut [Trs],
    keep: impl Fn(usize) -> bool,
) {
    let mut m2: Vec<Trs> = Vec::with_capacity(pose.len());
    for n in 0..pose.len() {
        let p = parent_model(skeleton, &m2, n);
        if let Some(tw) = twists.iter().find(|t| t.node == n) {
            let rel = |of: &[Trs], x: usize, y: Option<usize>| -> Quat {
                let base = y.map_or(Quat::IDENTITY, |y| of[y].rotation);
                base.conjugate() * of[x].rotation
            };
            let tau_a = twist_angle(
                rel(rest, tw.a, tw.parent).conjugate() * rel(fk, tw.a, tw.parent),
                tw.axis,
                tw.role,
            );
            let tau_c = twist_angle(
                rel(fk, tw.c, Some(tw.a)) * rel(rest, tw.c, Some(tw.a)).conjugate(),
                tw.axis,
                tw.role + 1,
            );
            let theta = tw.at * tau_c - (1.0 - tw.at) * tau_a;
            let q = og_core::math::quat_from_axis_angle(tw.axis, theta);
            let want = unit(m2[tw.a].rotation * q * rel(rest, n, Some(tw.a)));
            pose[n].rotation = unit(p.rotation.conjugate() * want);
        } else if keep(n) {
            pose[n].rotation = unit(p.rotation.conjugate() * fk[n].rotation);
        }
        m2.push(p.mul(&pose[n]));
    }
}

#[test]
fn deep_knee_flexion_does_not_counter_twist_the_thigh_and_shin() {
    use og_core::math::quat_from_axis_angle;
    let axis = quat_from_axis_angle(Vec3::Z, 6_f32.to_radians()) * -Vec3::Y;
    let mut s = SkeletonAsset::default();
    for (name, parent, distance) in [
        ("LeftUpLeg", NONE, 0.),
        ("LeftLeg", 0, 1.),
        ("LeftFoot", 1, 1.),
        ("LeftUpLegTwist3", 0, 0.9),
        ("LeftLegTwist1", 1, 0.1),
    ] {
        s.nodes.push(crate::SkeletonNode {
            name: name.into(),
            parent,
            mesh: NONE,
            rest: Trs::new(axis * distance, Quat::IDENTITY, Vec3::ONE),
        });
    }
    let rest = s.model_space(&s.rest_pose());
    let bones = twist_bones(&s, &HumanoidMap::detect(&s), &rest);
    assert_eq!(bones.len(), 2);
    let solve = |rotation| {
        let mut pose = s.rest_pose();
        pose[1].rotation = rotation;
        let fk = s.model_space(&pose);
        share_twist(
            &s,
            &bones.iter().collect::<Vec<_>>(),
            &rest,
            &fk,
            &mut pose,
            |n| n < 3,
        );
        [pose[3].rotation, pose[4].rotation]
    };
    for q in solve(quat_from_axis_angle(Vec3::X, 140_f32.to_radians())) {
        let angle = q.angle_between(Quat::IDENTITY).to_degrees();
        assert!(angle < 4., "knee helper turned {angle} degrees");
    }
    for (q, sign) in solve(quat_from_axis_angle(axis, 0.5))
        .into_iter()
        .zip([1., -1.])
    {
        assert!(q.abs_diff_eq(quat_from_axis_angle(axis, sign * 0.45), 1e-5));
    }
}

/// The height of the hips above the feet at rest (model space), or of the
/// hips alone when no foot is mapped.
fn leg_height(rest: &[Trs], map: &HumanoidMap) -> f32 {
    let hips = rest[map.nodes[HIPS] as usize].translation.y;
    let feet: Vec<f32> = [0, 1]
        .into_iter()
        .filter(|&l| map.nodes[LEG[l] + 2] != NONE)
        .map(|l| foot_y(rest, map, l))
        .collect();
    if feet.is_empty() {
        hips
    } else {
        hips - feet.iter().sum::<f32>() / feet.len() as f32
    }
}

/// Model space of a pose (the skeleton's own composition).
fn model(skeleton: &SkeletonAsset, pose: &[Trs]) -> Vec<Trs> {
    skeleton.model_space(pose)
}

/// The parent's model transform of node `n` (identity at a root).
pub(super) fn parent_model(skeleton: &SkeletonAsset, m: &[Trs], n: usize) -> Trs {
    match skeleton.nodes[n].parent {
        NONE => Trs::IDENTITY,
        p => m[p as usize],
    }
}

/// Rewrites `clip` (made for `source`) for `target`. Humanoid maps need
/// hips; other rigs match joints by name or explicit pairs. Target nodes no
/// mapped bone covers keep their rest pose. A target bone gets a channel
/// when the clip animates its source bone (the hips also when it animates a
/// leg), so a partial clip (a wave) stays partial. Visibility
/// channels follow their bone, else their node's name.
pub fn retarget(
    source: &SkeletonAsset,
    source_map: &HumanoidMap,
    target: &SkeletonAsset,
    target_map: &HumanoidMap,
    clip: &ClipAsset,
    options: &RetargetOptions,
) -> Result<Retargeted> {
    let prepared = PreparedRetarget::new(source, source_map, target, target_map, clip, options)?;
    let mut out = ClipAsset {
        name: String::new(),
        duration: 0.0,
        rate: 0.0,
        source_rate: 0.0,
        placement: Default::default(),
        frames: 0,
        channels: Vec::new(),
        events: Vec::new(),
    };
    prepared.apply(source, target, clip, &mut out)?;
    out.validate()?;
    Ok(Retargeted {
        clip: out,
        scale: prepared.k,
        bones: prepared.bones,
        twists: prepared.twists.len() as u32,
        turn: prepared.turn,
    })
}

/// A [`retarget`] prepared once for a source rig, a target rig and the
/// channels of the clips it rewrites: the clip's binding to the source,
/// both rest poses in model space, the facing turn, the leg ratio, each
/// bone's rest correction, the target's twist bones and
/// the output clip's channels. [`PreparedRetarget::apply`] then does only
/// the per-frame work, and gives the bits [`retarget`] gives.
#[derive(Clone, Debug)]
pub struct PreparedRetarget {
    source_nodes: usize,
    target_nodes: usize,
    /// The clip channels it was prepared for: node and path, in order.
    layout: Vec<(u32, ChannelPath)>,
    binding: Vec<u32>,
    source_map: HumanoidMap,
    target_map: HumanoidMap,
    t_rest_pose: Vec<Trs>,
    t_rest: Vec<Trs>,
    /// The source's rest in model space, turned to face as the target does.
    s_rest: Vec<Trs>,
    turn: u32,
    face: Quat,
    k: f32,
    correction: [Quat; HUMAN_BONE_COUNT],
    /// How much higher the hips stand on legs held as the source's are at
    /// rest than in the target's bind pose.
    raise: f32,
    twists: Vec<TwistBone>,
    /// Human role by target node, or a direct source joint for other rigs.
    by_node: Vec<Option<usize>>,
    joints: Vec<Option<(usize, bool)>>,
    /// The output channels (no samples), in the order [`retarget`] writes
    /// them; the visibility ones last, each copied from `visibility`'s
    /// channel of the clip.
    channels: Vec<Channel>,
    visibility: Vec<usize>,
    bones: u32,
}

/// A channel's samples as a plain f32 list, emptied.
fn emptied(samples: &mut Samples) -> &mut Vec<f32> {
    if !matches!(samples, Samples::F32(_)) {
        *samples = Samples::F32(Vec::new());
    }
    let Samples::F32(v) = samples else {
        unreachable!()
    };
    v.clear();
    v
}

/// Match an arbitrary hierarchy without assigning it human roles. A paw
/// attached outside its leg has to travel as well as rotate.
fn match_joints(
    source: &SkeletonAsset,
    target: &SkeletonAsset,
    pairs: &[String],
) -> Result<Vec<Option<(usize, bool)>>> {
    let key = |name: &str| {
        name.rsplit([':', '|'])
            .next()
            .unwrap_or_default()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect::<String>()
    };
    let mut joints = vec![None; target.nodes.len()];
    let mut used = vec![false; source.nodes.len()];
    for pair in pairs {
        let (s, t) = pair
            .split_once('=')
            .ok_or_else(|| invalid(format!("expected source=target, got '{pair}'")))?;
        let (Some(a), Some(b)) = (source.node(s.trim()), target.node(t.trim())) else {
            return Err(invalid(format!(
                "missing joint in '{pair}'; use exact source=target names"
            )));
        };
        if used[a as usize] || joints[b as usize].is_some() {
            return Err(invalid(format!("duplicate mapping '{pair}'")));
        }
        used[a as usize] = true;
        joints[b as usize] = Some((a as usize, false));
    }
    let keys: Vec<_> = source.nodes.iter().map(|n| key(&n.name)).collect();
    for (i, node) in target.nodes.iter().enumerate() {
        if joints[i].is_some() || node.name.is_empty() {
            continue;
        }
        let name = key(&node.name);
        let mut matches = keys
            .iter()
            .enumerate()
            .filter(|(j, k)| !used[*j] && !name.is_empty() && **k == name);
        let found = if let Some(n) = source.node(&node.name) {
            Some(n as usize)
        } else {
            let first = matches.next().map(|x| x.0);
            if matches.next().is_some() {
                return Err(invalid(format!(
                    "ambiguous joint '{}'; specify bones as source=target",
                    node.name
                )));
            }
            first
        };
        if let Some(j) = found
            && !used[j]
        {
            joints[i] = Some((j, false));
            used[j] = true;
        }
    }
    for i in 0..joints.len() {
        let Some((j, _)) = joints[i] else { continue };
        let mut parent = target.nodes[i].parent;
        while parent != NONE && joints[parent as usize].is_none() {
            parent = target.nodes[parent as usize].parent;
        }
        let above = if parent == NONE {
            NONE
        } else {
            joints[parent as usize].unwrap().0 as u32
        };
        joints[i] = Some((j, above == NONE || above != source.nodes[j].parent));
    }
    if !joints
        .iter()
        .flatten()
        .any(|&(j, _)| source.nodes[j].parent == NONE)
    {
        return Err(invalid(
            "no matching source root; specify bones as source=target or name the hips in file.rig"
                .into(),
        ));
    }
    Ok(joints)
}

impl PreparedRetarget {
    /// Prepares [`retarget`] of clips with `clip`'s channels (the same
    /// nodes, names and paths, in order) from `source` to `target`.
    pub fn new(
        source: &SkeletonAsset,
        source_map: &HumanoidMap,
        target: &SkeletonAsset,
        target_map: &HumanoidMap,
        clip: &ClipAsset,
        options: &RetargetOptions,
    ) -> Result<PreparedRetarget> {
        let generic = !options.bones.is_empty()
            || (source_map.nodes[HIPS] == NONE && target_map.nodes[HIPS] == NONE);
        let joints = if generic {
            match_joints(source, target, &options.bones)?
        } else {
            Vec::new()
        };
        let mut source_roles = source_map.clone();
        let mut target_roles = target_map.clone();
        if generic {
            source_roles.nodes.fill(NONE);
            target_roles.nodes.fill(NONE);
            let (t, s) = joints
                .iter()
                .enumerate()
                .filter_map(|(t, j)| Some((t, j.as_ref()?.0)))
                .find(|&(_, s)| source.nodes[s].parent == NONE)
                .unwrap();
            source_roles.nodes[HIPS] = s as u32;
            target_roles.nodes[HIPS] = t as u32;
        }
        let (source_map, target_map) = (&source_roles, &target_roles);
        for (map, which, skeleton) in [
            (source_map, "source", source),
            (target_map, "target", target),
        ] {
            if map.nodes[HIPS] == NONE {
                return Err(invalid(format!(
                    "the {which} skeleton has no hips the engine recognises (scheme '{}'); name them in a checked file.rig declaration (bones: {{hips: '<node>'}})",
                    map.scheme
                )));
            }
            if let Some(&n) = map
                .nodes
                .iter()
                .find(|&&n| n != NONE && n as usize >= skeleton.nodes.len())
            {
                return Err(invalid(format!(
                    "the {which} map names node {n}, past the skeleton's {} nodes",
                    skeleton.nodes.len()
                )));
            }
        }
        clip.validate()?;
        let binding = bind(source, clip);
        let animated = |node: u32, path: Option<ChannelPath>| {
            clip.channels
                .iter()
                .zip(&binding)
                .any(|(c, &b)| b == node && path.is_none_or(|p| c.path == p))
        };
        let both = |b: usize| source_map.nodes[b] != NONE && target_map.nodes[b] != NONE;

        let t_rest_pose = target.rest_pose();
        let t_rest = model(target, &t_rest_pose);
        // A source that faces another way than the target is turned first,
        // its rest and every frame of its clip with it, so all that follows
        // compares two skeletons that face alike.
        let s_rest = model(source, &source.rest_pose());
        let pairs: Vec<(Vec3, Vec3)> = (0..HUMAN_BONE_COUNT)
            .filter(|&b| both(b))
            .map(|b| {
                (
                    s_rest[source_map.nodes[b] as usize].translation,
                    t_rest[target_map.nodes[b] as usize].translation,
                )
            })
            .collect();
        let (turn, face) = if generic {
            (0, Quat::IDENTITY)
        } else {
            facing(&pairs)
        };
        let s_rest = faced(turn, face, s_rest);
        // The rest correction of each bone: the target's rest bone direction
        // turned onto the source's; inherited by bones with no child but the
        // head. The head looks where the source's looks: inheriting the
        // correction of a neck leaning at rest (SOMA's, 17°) would
        // pitch it by the lean.
        // The pelvis keeps its own tilt and the collarbones their own slope.
        // Both soles are level at rest: aligning the ankle-to-toe bones would
        // pitch the shoe by the difference between their slopes.
        let mut correction = [Quat::IDENTITY; HUMAN_BONE_COUNT];
        for b in 0..HUMAN_BONE_COUNT {
            let own =
                b == HIPS || ARM.contains(&b) || LEG.iter().any(|&l| b == l + 2 || b == l + 3);
            if own || !both(b) {
                continue;
            }
            let (sb, tb) = (source_map.nodes[b] as usize, target_map.nodes[b] as usize);
            correction[b] = match children(b).iter().find(|&&c| both(c)) {
                Some(&c) => {
                    let (sc, tc) = (source_map.nodes[c] as usize, target_map.nodes[c] as usize);
                    let dst = t_rest[tc].translation - t_rest[tb].translation;
                    let src = s_rest[sc].translation - s_rest[sb].translation;
                    let swing = rotation_arc(dst, src);
                    // A single finger direction leaves roll unconstrained. Resolve
                    // it about the aligned finger, even for opposite palm normals.
                    if let (Some(src), Some(dst)) =
                        (source_map.palm(&s_rest, b), target_map.palm(&t_rest, b))
                    {
                        let axis = (s_rest[sc].translation - s_rest[sb].translation).normalize();
                        let from = swing * dst;
                        let cos = from.dot(src);
                        let roll = if cos < -0.999999 {
                            Quat::from_xyzw(axis.x, axis.y, axis.z, 0.)
                        } else {
                            rotation_arc(from, src)
                        };
                        unit(roll * swing)
                    } else {
                        swing
                    }
                }
                None if b == HEAD => Quat::IDENTITY,
                None => {
                    let mut p = parent_bone(b);
                    while p != usize::MAX && !both(p) {
                        p = parent_bone(p);
                    }
                    if p == usize::MAX {
                        Quat::IDENTITY
                    } else {
                        correction[p]
                    }
                }
            };
        }

        // Legs held as the source's are at rest are as tall as their bones
        // reach that way, not as in a bind pose that slants or spreads them.
        let raised: Vec<f32> = LEG
            .into_iter()
            .filter(|&l| !generic && [l, l + 1, l + 2].iter().all(|&b| both(b)))
            .map(|l| {
                let along = |b: usize| {
                    t_rest[target_map.nodes[b + 1] as usize].translation
                        - t_rest[target_map.nodes[b] as usize].translation
                };
                [l, l + 1]
                    .map(|b| along(b).y - (correction[b] * along(b)).y)
                    .iter()
                    .sum()
            })
            .collect();
        let raise = raised.iter().sum::<f32>() / raised.len().max(1) as f32;
        let k = if generic {
            let a = s_rest[source_map.nodes[HIPS] as usize].translation.y;
            let b = t_rest[target_map.nodes[HIPS] as usize].translation.y;
            if a > 1e-4 && b > 1e-4 { b / a } else { 1. }
        } else {
            let hs = leg_height(&s_rest, source_map);
            let ht = leg_height(&t_rest, target_map) + raise;
            if hs.abs() > 1e-6 && ht.abs() > 1e-6 {
                ht / hs
            } else {
                1.0
            }
        };

        // Which bones get channels.
        let mut emit = [false; HUMAN_BONE_COUNT];
        for (b, e) in emit.iter_mut().enumerate() {
            *e = both(b) && animated(source_map.nodes[b], None);
        }
        // Each joint of a leg is corrected on its own: a clip that turns one
        // has the others stand as the source's do, too.
        for l in LEG {
            let leg = [l, l + 1, l + 2];
            if leg.iter().any(|&b| emit[b]) {
                leg.iter().for_each(|&b| emit[b] = both(b));
            }
        }
        let hips_travel = animated(source_map.nodes[HIPS], Some(ChannelPath::Translation));
        let moves_hips = hips_travel || LEG.iter().any(|&l| emit[l]);
        if moves_hips {
            emit[HIPS] = true;
        }
        let th = target_map.nodes[HIPS] as usize;
        // Twist bones on segments the clip moves (the segment or its next bone).
        let twists: Vec<TwistBone> = twist_bones(target, target_map, &t_rest)
            .into_iter()
            .filter(|t| {
                !generic
                    && emit.iter().enumerate().any(|(b, &e)| {
                        e && (target_map.nodes[b] as usize == t.a
                            || target_map.nodes[b] as usize == t.c)
                    })
            })
            .collect();

        let emitted: Vec<usize> = {
            let mut v: Vec<usize> = (0..HUMAN_BONE_COUNT).filter(|&b| emit[b]).collect();
            og_core::sort::sort_by_key(&mut v, |&b| target_map.nodes[b]);
            v
        };
        let mut by_node: Vec<Option<usize>> = vec![None; target.nodes.len()];
        for &b in &emitted {
            by_node[target_map.nodes[b] as usize] = Some(b);
        }
        let channel = |n: u32, path: ChannelPath| Channel {
            node: n,
            node_name: target.nodes[n as usize].name.clone(),
            path,
            step: false,
            lanes: if path == ChannelPath::Rotation { 4 } else { 3 },
            samples: Samples::F32(Vec::new()),
        };
        let mut channels: Vec<Channel> = Vec::new();
        for (n, role) in by_node.iter().enumerate() {
            if generic {
                let Some((s, travel)) = joints[n] else {
                    continue;
                };
                // A partial clip (e.g. a tail wag) must not overwrite a
                // walking layer. A detached paw also follows its ancestors.
                let mut ancestor = s as u32;
                while ancestor != NONE
                    && !animated(ancestor, Some(ChannelPath::Rotation))
                    && !animated(ancestor, Some(ChannelPath::Translation))
                {
                    ancestor = source.nodes[ancestor as usize].parent;
                }
                if ancestor == NONE {
                    continue;
                }
                if travel && (s != source_map.nodes[HIPS] as usize || hips_travel) {
                    channels.push(channel(n as u32, ChannelPath::Translation));
                }
                if animated(s as u32, Some(ChannelPath::Rotation))
                    || (travel && ancestor != s as u32)
                {
                    channels.push(channel(n as u32, ChannelPath::Rotation));
                }
                continue;
            }
            if role.is_none() {
                continue;
            }
            if n == th && moves_hips {
                channels.push(channel(n as u32, ChannelPath::Translation));
            }
            channels.push(channel(n as u32, ChannelPath::Rotation));
        }
        for tw in &twists {
            channels.push(channel(tw.node as u32, ChannelPath::Rotation));
        }
        let mut visibility = Vec::new();
        for (i, n) in crate::visibility::retargeted(
            source, source_map, target, target_map, clip, &binding, &joints,
        ) {
            let c = &clip.channels[i];
            channels.push(Channel {
                node: n,
                node_name: target.nodes[n as usize].name.clone(),
                path: c.path,
                step: c.step,
                lanes: c.lanes,
                samples: Samples::F32(Vec::new()),
            });
            visibility.push(i);
        }
        Ok(PreparedRetarget {
            source_nodes: source.nodes.len(),
            target_nodes: target.nodes.len(),
            layout: clip.channels.iter().map(|c| (c.node, c.path)).collect(),
            binding,
            source_map: source_map.clone(),
            target_map: target_map.clone(),
            t_rest_pose,
            t_rest,
            s_rest,
            turn,
            face,
            k,
            correction,
            raise,
            twists,
            by_node,
            bones: if generic {
                joints.iter().flatten().count() as u32
            } else {
                (0..HUMAN_BONE_COUNT).filter(|&b| both(b)).count() as u32
            },
            joints,
            channels,
            visibility,
        })
    }

    /// Writes `clip` (with the channels this was prepared for) rewritten
    /// for the target into `out`, reusing `out`'s channels when it holds
    /// this preparation's. `source` and `target` are the skeletons it was
    /// prepared with. The same bits as [`retarget`]'s clip; `out` is not
    /// validated.
    pub fn apply(
        &self,
        source: &SkeletonAsset,
        target: &SkeletonAsset,
        clip: &ClipAsset,
        out: &mut ClipAsset,
    ) -> Result<()> {
        if source.nodes.len() != self.source_nodes
            || target.nodes.len() != self.target_nodes
            || clip.channels.len() != self.layout.len()
            || clip
                .channels
                .iter()
                .zip(&self.layout)
                .any(|(c, &(n, p))| c.node != n || c.path != p)
        {
            return Err(invalid(format!(
                "clip '{}' or its skeletons are not the ones the retarget was prepared for",
                clip.name
            )));
        }
        debug_assert!(bind(source, clip) == self.binding);
        if out.channels.len() != self.channels.len()
            || out
                .channels
                .iter()
                .zip(&self.channels)
                .any(|(a, b)| a.node != b.node || a.path != b.path || a.node_name != b.node_name)
        {
            out.channels = self.channels.clone();
        }
        out.name.clone_from(&clip.name);
        out.duration = clip.duration;
        out.rate = clip.rate;
        out.source_rate = clip.source_rate;
        out.frames = clip.frames;
        out.events.clone_from(&clip.events);
        let (source_map, target_map) = (&self.source_map, &self.target_map);
        let (t_rest, s_rest) = (&self.t_rest, &self.s_rest);
        let k = self.k;
        out.placement = clip.placement;
        let p = &mut out.placement;
        p.scale *= k;
        p.offset_x *= k;
        p.offset_z *= k;
        p.velocity_x *= k;
        p.velocity_z *= k;
        let th = target_map.nodes[HIPS] as usize;
        let sh = source_map.nodes[HIPS] as usize;
        let both = |b: usize| source_map.nodes[b] != NONE && target_map.nodes[b] != NONE;
        let first_twist = self.channels.len() - self.visibility.len() - self.twists.len();
        let moves_hips = self.channels[..first_twist]
            .iter()
            .any(|c| c.node as usize == th && c.path == ChannelPath::Translation);
        for c in &mut out.channels[..first_twist + self.twists.len()] {
            emptied(&mut c.samples);
        }
        for i in 0..clip.frames {
            let t = (i as f32 / clip.rate).min(clip.duration);
            let mut ps = Pose::rest(source);
            sample(source, clip, &self.binding, t, NONE, &mut ps);
            let ms = faced(self.turn, self.face, model(source, &ps.nodes));
            let desired = |b: usize| -> Quat {
                let s = source_map.nodes[b] as usize;
                let tb = target_map.nodes[b] as usize;
                unit(
                    ms[s].rotation
                        * s_rest[s].rotation.conjugate()
                        * self.correction[b]
                        * t_rest[tb].rotation,
                )
            };
            let hips_at = t_rest[th].translation
                + (ms[sh].translation - s_rest[sh].translation) * k
                + Vec3::Y * self.raise;
            // Forward kinematics in node order: each emitted bone at its
            // desired model rotation, the hips at their scaled travel.
            let mut pt = self.t_rest_pose.clone();
            let mut mt: Vec<Trs> = Vec::with_capacity(pt.len());
            for n in 0..pt.len() {
                let p = parent_model(target, &mt, n);
                if let Some(&(s, travel)) = self.joints.get(n).and_then(Option::as_ref) {
                    let want =
                        unit(ms[s].rotation * s_rest[s].rotation.conjugate() * t_rest[n].rotation);
                    pt[n].rotation = unit(p.rotation.conjugate() * want);
                    if travel {
                        let at = t_rest[th].translation
                            + (ms[s].translation - s_rest[sh].translation) * k;
                        pt[n].translation = p.inverse_transform_point(at);
                    }
                } else if let Some(b) = self.by_node[n] {
                    let want = match hand_of(b) {
                        // A finger turns from its hand as the source's does from
                        // its own, so a hand pose holds on an arm the clip
                        // leaves alone (A-posed under a T-posed source's clip).
                        Some(h) if both(h) => {
                            let hand = target_map.nodes[h] as usize;
                            unit(mt[hand].rotation * desired(h).conjugate() * desired(b))
                        }
                        _ => desired(b),
                    };
                    pt[n].rotation = unit(p.rotation.conjugate() * want);
                }
                if n == th && moves_hips {
                    pt[n].translation = p.inverse_transform_point(hips_at);
                }
                mt.push(p.mul(&pt[n]));
            }
            // Twist bones: a linear share of the segment's twist, from none
            // relative to the segment's parent at its head to the next bone's at
            // its end; every other node keeps its model rotation.
            if !self.twists.is_empty() {
                let all: Vec<&TwistBone> = self.twists.iter().collect();
                share_twist(target, &all, t_rest, &mt, &mut pt, |n| {
                    self.by_node[n].is_some()
                });
                for (j, tw) in self.twists.iter().enumerate() {
                    let r = pt[tw.node].rotation;
                    emptied_push(
                        &mut out.channels[first_twist + j].samples,
                        &[r.x, r.y, r.z, r.w],
                    );
                }
            }
            for c in &mut out.channels[..first_twist] {
                let local = pt[c.node as usize];
                if c.path == ChannelPath::Translation {
                    emptied_push(&mut c.samples, &local.translation.to_array());
                } else {
                    emptied_push(&mut c.samples, &local.rotation.to_array());
                }
            }
        }
        let start = first_twist + self.twists.len();
        for (o, &i) in out.channels[start..].iter_mut().zip(&self.visibility) {
            let c = &clip.channels[i];
            o.step = c.step;
            o.lanes = c.lanes;
            o.samples.clone_from(&c.samples);
        }
        Ok(())
    }
}

/// Appends `values` to a channel's f32 samples ([`emptied`] made them f32).
fn emptied_push(samples: &mut Samples, values: &[f32]) {
    if let Samples::F32(v) = samples {
        v.extend_from_slice(values);
    }
}

/// Model transforms turned by the facing turn (none for a turn of 0).
fn faced(turn: u32, face: Quat, m: Vec<Trs>) -> Vec<Trs> {
    if turn == 0 {
        return m;
    }
    m.into_iter()
        .map(|t| Trs {
            translation: face * t.translation,
            rotation: unit(face * t.rotation),
            ..t
        })
        .collect()
}
