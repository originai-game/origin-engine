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

/// Pair resolved humanoid roles first. Other nodes use [`mirror_name`]:
/// themselves for unsided names, [`NONE`] for unmatched sided names.
pub fn mirror_pairs(skeleton: &SkeletonAsset) -> Vec<u32> {
    pairs_for_rig(skeleton, &HumanoidMap::detect(skeleton))
}

fn pairs_for_rig(skeleton: &SkeletonAsset, map: &HumanoidMap) -> Vec<u32> {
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
/// counterpart's motion ([`mirror_pairs`]). Rotations move in model space
/// (a node's model rotation is its counterpart's change from rest,
/// reflected, applied to its own rest), so left and right bone frames need
/// not mirror each other; translations are the counterpart's travel from
/// rest, reflected (root motion's x and yaw flip); scales and blendshape
/// weights are copied, visibility channels move to the counterpart.
/// Assumes a symmetric rest pose. A node gets a channel
/// when it or its counterpart is animated; a sided node without a
/// counterpart gets none (it keeps its rest pose). Mirroring twice gives
/// the clip back. Same name, duration, rate and markers.
pub fn mirror(skeleton: &SkeletonAsset, clip: &ClipAsset) -> Result<ClipAsset> {
    mirror_clip(skeleton, clip, None)
}

/// Mirror a retarget with solved legs. On an asymmetric rig, reflecting
/// joint rotations alone loses the ankle trajectory that IK solved for.
pub fn mirror_with_foot_ik(
    skeleton: &SkeletonAsset,
    clip: &ClipAsset,
    map: &HumanoidMap,
) -> Result<ClipAsset> {
    if map
        .nodes
        .iter()
        .any(|&n| n != NONE && n as usize >= skeleton.nodes.len())
    {
        return Err(invalid("the mirror map names a missing node".into()));
    }
    mirror_clip(skeleton, clip, Some(map))
}

fn mirror_clip(
    skeleton: &SkeletonAsset,
    clip: &ClipAsset,
    ik: Option<&HumanoidMap>,
) -> Result<ClipAsset> {
    clip.validate()?;
    let pairs = ik.map_or_else(
        || mirror_pairs(skeleton),
        |map| pairs_for_rig(skeleton, map),
    );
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
    let legs = ik.filter(|map| {
        (0..3).all(|i| {
            let [a, b] = LEG.map(|l| map.nodes[l + i]);
            a != NONE && b != NONE && pairs[a as usize] == b && rot[a as usize]
        }) && (map.foot_height.is_some_and(|[a, b]| (a - b).abs() > 1e-5)
            || (0..3).any(|i| {
                let [a, b] = LEG.map(|l| rest[map.nodes[l + i] as usize].translation);
                a.distance(reflect(b)) > 1e-5
            }))
    });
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
        if let Some(map) = legs {
            for (side, l) in LEG.into_iter().enumerate() {
                let chain = [l, l + 1, l + 2].map(|b| map.nodes[b] as usize);
                let foot = chain[2];
                let other = pairs[foot] as usize;
                let mut goal = rest[foot].translation
                    + reflect(ms[other].translation - rest[other].translation);
                let height = foot_y(&rest, map, side);
                goal.y = height + (ms[other].translation.y - foot_y(&rest, map, 1 - side));
                let toe = map.nodes[l + 3];
                if toe != NONE && height > 0. {
                    let toe = toe as usize;
                    let delta = |i: usize| mt[i].rotation * rest[i].rotation.conjugate();
                    let ball = rest[toe].translation - rest[foot].translation;
                    goal.y = goal.y.max(sole_height(
                        height,
                        ball,
                        toe_tip(skeleton, &rest, toe),
                        delta(foot),
                        delta(toe),
                    ));
                }
                let rotation = mt[foot].rotation;
                // A fore/aft offset in the receiving bind can put the FK
                // knee on the wrong side of the hip-to-ankle line. Reflect
                // the solved knee's bend, independent of that offset.
                let mirrored = chain.map(|j| reflect(ms[pairs[j] as usize].translation));
                let hint = crate::ik::bend_hint(mirrored, goal - mt[chain[0]].translation);
                solve_leg(skeleton, &mut pose, &mut mt, chain, goal, rotation, hint);
            }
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

/// How [`retarget`] aligns the rest pose and solves the legs.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RetargetOptions {
    /// Solve each leg so the foot lands where the source's foot does,
    /// scaled by the leg ratio (planted feet stay on the target's ground).
    pub foot_ik: bool,
    /// Use the first spine segment, shoulder elevation and hip-width stance.
    pub natural_stance: bool,
    /// Non-humanoid source=target pairs. Other joints match by name.
    pub bones: Vec<String>,
}

impl Default for RetargetOptions {
    fn default() -> Self {
        RetargetOptions {
            foot_ik: true,
            natural_stance: false,
            bones: Vec::new(),
        }
    }
}

/// What [`retarget`] made.
#[derive(Clone, Debug, PartialEq)]
pub struct Retargeted {
    /// The clip for the target skeleton (same name, duration, rate and markers).
    pub clip: ClipAsset,
    /// The leg-height ratio target / source the hips' travel was scaled by.
    pub scale: f32,
    /// Standard bones mapped on both rigs.
    pub bones: u32,
    /// Legs solved for the feet (0, 1 or 2).
    pub legs: u32,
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

fn sole_height(height: f32, ball: Vec3, tip: Vec3, foot: Quat, toe: Quat) -> f32 {
    let [heel, front] = sole_depths(height, ball, tip, foot, toe);
    heel.max(front)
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

/// Interpolating a fast swing into a stationary key carries the ankle
/// sideways through touchdown. Ease its last horizontal step into the
/// preceding three keys, keeping the vertical arc and the landing point.
/// A passing foot (an in-place walk) has no stationary key to land on.
fn approach(positions: &[Vec3], ground: f32, first_plant: Option<f32>) -> Vec3 {
    let at = positions[0];
    for (i, step) in positions.windows(2).take(3).enumerate() {
        let (start, end) = (step[0], step[1]);
        let travel = (end - start).with_y(0.);
        if start.y > ground + 2. * PLANT_HEIGHT
            || start.y <= end.y
            || end.y > ground + PLANT_HEIGHT
            || travel.length() <= PLANT_HEIGHT
        {
            continue;
        }
        // At a loop seam the first step supplies the outgoing velocity.
        let stops = match positions.get(i + 2) {
            Some(&p) => (p - end).with_y(0.).length() <= PLANT_HEIGHT,
            None => first_plant.is_some_and(|y| (end.y - y).abs() < PLANT_HEIGHT),
        };
        if stops {
            return at + travel * ((3 - i) as f32 / 3.);
        }
    }
    at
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
fn parent_model(skeleton: &SkeletonAsset, m: &[Trs], n: usize) -> Trs {
    match skeleton.nodes[n].parent {
        NONE => Trs::IDENTITY,
        p => m[p as usize],
    }
}

/// Turns node `n` (in `pose`) so that its model rotation becomes `rotation`.
fn set_model_rotation(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    m: &[Trs],
    n: usize,
    rotation: Quat,
) {
    let p = parent_model(skeleton, m, n);
    pose[n].rotation = unit(p.rotation.conjugate() * rotation);
}

/// Rewrites `clip` (made for `source`) for `target`. Humanoid maps need
/// hips; other rigs match joints by name or explicit pairs. Target nodes no
/// mapped bone covers keep their rest pose. A target bone gets a channel
/// when the clip animates its source bone (and both legs' bones when their
/// feet are solved), so a partial clip (a wave) stays partial. Visibility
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
        legs: prepared.legs.len() as u32,
        twists: prepared.twists.len() as u32,
        turn: prepared.turn,
    })
}

/// A [`retarget`] prepared once for a source rig, a target rig and the
/// channels of the clips it rewrites: the clip's binding to the source,
/// both rest poses in model space, the facing turn, the leg ratio, each
/// bone's rest correction, the solved legs, the target's twist bones and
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
    stance: [(Vec3, Vec3); 2],
    /// How much higher the hips stand than in the target's bind pose.
    raise: f32,
    source_tips: [Vec3; 2],
    toe_tips: [Vec3; 2],
    legs: Vec<usize>,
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
        let (hs, ht) = (
            leg_height(&s_rest, source_map),
            leg_height(&t_rest, target_map),
        );
        let k = if generic {
            let a = s_rest[source_map.nodes[HIPS] as usize].translation.y;
            let b = t_rest[target_map.nodes[HIPS] as usize].translation.y;
            if a > 1e-4 && b > 1e-4 { b / a } else { 1. }
        } else if hs.abs() > 1e-6 && ht.abs() > 1e-6 {
            ht / hs
        } else {
            1.0
        };

        // The rest correction of each bone: the target's rest bone direction
        // turned onto the source's; inherited by bones with no child but the
        // head. The head looks where the source's looks: inheriting the
        // correction of a neck leaning at rest (SOMA's, 17°) would
        // pitch it by the lean.
        // By default preserve collarbone slope and pelvis orientation.
        let mut correction = [Quat::IDENTITY; HUMAN_BONE_COUNT];
        for b in 0..HUMAN_BONE_COUNT {
            if !both(b) || (!options.natural_stance && (b == HIPS || ARM.contains(&b))) {
                continue;
            }
            let (sb, tb) = (source_map.nodes[b] as usize, target_map.nodes[b] as usize);
            let next = if b == HIPS { &[SPINE][..] } else { children(b) };
            correction[b] = match next.iter().find(|&&c| both(c)) {
                Some(&c) => {
                    let (sc, tc) = (source_map.nodes[c] as usize, target_map.nodes[c] as usize);
                    let dst = t_rest[tc].translation - t_rest[tb].translation;
                    let mut src = s_rest[sc].translation - s_rest[sb].translation;
                    if ARM.contains(&b) {
                        // The inner collar joint can sit far in front of the
                        // chest. Copy elevation, not that rig-specific sweep.
                        let Some(out) = dst.with_y(0.).try_normalize() else {
                            continue;
                        };
                        src = (out * src.with_y(0.).length()).with_y(src.y);
                    }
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

        // Which bones get channels, and which legs are solved.
        let mut emit = [false; HUMAN_BONE_COUNT];
        for (b, e) in emit.iter_mut().enumerate() {
            *e = both(b) && animated(source_map.nodes[b], None);
        }
        let hips_travel = animated(source_map.nodes[HIPS], Some(ChannelPath::Translation));
        let mut legs: Vec<usize> = Vec::new();
        if options.foot_ik {
            for &l in &LEG {
                let chain = [l, l + 1, l + 2];
                if chain.iter().all(|&b| both(b)) && (emit[HIPS] || chain.iter().any(|&b| emit[b]))
                {
                    for b in chain {
                        emit[b] = true;
                    }
                    // Both soles are level at rest. Aligning the ankle-to-toe
                    // bones would pitch the boot by the difference between
                    // their slopes even when the source stands still.
                    correction[l + 2] = Quat::IDENTITY;
                    correction[l + 3] = Quat::IDENTITY;
                    legs.push(l);
                }
            }
        }
        // The hips move when the clip moves them or a solved leg may lower them.
        let moves_hips = hips_travel || !legs.is_empty();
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
        let tips = |skeleton: &SkeletonAsset, map: &HumanoidMap, rest: &[Trs]| {
            LEG.map(|l| match map.nodes[l + 3] {
                NONE => Vec3::ZERO,
                toe => toe_tip(skeleton, rest, toe as usize),
            })
        };
        let source_tips = tips(source, source_map, &s_rest);
        let toe_tips = tips(target, target_map, &t_rest);
        let mut stance = [(Vec3::ZERO, Vec3::ZERO); 2];
        for &l in &legs {
            let side = usize::from(l == LEG[1]);
            let spread = !options.natural_stance;
            stance[side] = (
                source_map.stance_origin(&s_rest, side, Quat::IDENTITY, spread),
                target_map.stance_origin(&t_rest, side, correction[HIPS], spread),
            );
        }
        // Legs swung from their slant in the bind pose to stand as the
        // source's do carry the hips higher at the same extension, as far as
        // both allow.
        let gained = [0, 1].map(|side| {
            let l = LEG[side];
            if ![l, l + 1, l + 2].iter().all(|&b| both(b)) {
                return f32::INFINITY;
            }
            let slant = |rest: &[Trs], map: &HumanoidMap, pelvis| {
                let ankle = rest[map.nodes[l + 2] as usize].translation;
                let origin = map.stance_origin(rest, side, pelvis, !options.natural_stance);
                (ankle - origin).with_y(0.).length_squared()
            };
            let height = t_rest[target_map.nodes[l] as usize].translation.y
                - t_rest[target_map.nodes[l + 2] as usize].translation.y;
            let stood = height * height + slant(&t_rest, target_map, correction[HIPS])
                - slant(&s_rest, source_map, Quat::IDENTITY) * k * k;
            stood.max(0.).sqrt() - height
        });
        let raise = if legs.is_empty() {
            0.
        } else {
            gained[0].min(gained[1])
        };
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
            stance,
            raise,
            source_tips,
            toe_tips,
            legs,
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
        let mut frames = (0..clip.frames).map(|i| {
            let t = (i as f32 / clip.rate).min(clip.duration);
            let mut ps = Pose::rest(source);
            sample(source, clip, &self.binding, t, NONE, &mut ps);
            faced(self.turn, self.face, model(source, &ps.nodes))
        });
        let mut window: [_; 5] = std::array::from_fn(|_| frames.next());
        let mut first_plant = [None; 2];
        for i in 0..clip.frames {
            let ms = window[0].as_ref().unwrap();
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
            // A leg too short for its foot's goal (a straight source leg on a
            // rig with other proportions) lowers the hips until it reaches.
            // On the ground the rigs stand on: each foot's height above it is
            // the rig's `footHeight`, else its rest pose's.
            let mut goals = [Vec3::ZERO; 2];
            let mut swing = [0.; 2];
            let mut floor = [0.; 2];
            for &l in &self.legs {
                let side = (l == LEG[1]) as usize;
                let sf = source_map.nodes[l + 2] as usize;
                let ft = target_map.nodes[l + 2] as usize;
                let (from, base) = self.stance[side];
                let positions = window
                    .each_ref()
                    .map(|p| p.as_ref().map_or(Vec3::ZERO, |m| m[sf].translation));
                let count = ((clip.frames - i) as usize).min(positions.len());
                let at = if i == 0 {
                    if count > 1
                        && (positions[1] - positions[0]).with_y(0.).length() <= PLANT_HEIGHT
                    {
                        first_plant[side] = Some(positions[0].y);
                    }
                    positions[0]
                } else {
                    approach(&positions[..count], from.y, first_plant[side])
                };
                let mut goal = base + (at - from) * k;
                floor[side] = base.y;
                let toe = target_map.nodes[l + 3];
                if toe != NONE && base.y > 0. {
                    let toe = toe as usize;
                    let ball = t_rest[toe].translation - t_rest[ft].translation;
                    let turn = desired(l + 2) * t_rest[ft].rotation.conjugate();
                    let bend = if self.by_node[toe].is_some() {
                        desired(l + 3) * t_rest[toe].rotation.conjugate()
                    } else {
                        turn
                    };
                    let support = sole_height(base.y, ball, self.toe_tips[side], turn, bend);
                    floor[side] = support;
                    // Transfer clearance, not the ankle lift needed to roll
                    // over a differently proportioned source shoe.
                    let source_toe = source_map.nodes[l + 3];
                    if source_toe != NONE && from.y > 0. {
                        let st = source_toe as usize;
                        let depth = sole_height(
                            from.y,
                            s_rest[st].translation - s_rest[sf].translation,
                            self.source_tips[side],
                            ms[sf].rotation * s_rest[sf].rotation.conjugate(),
                            ms[st].rotation * s_rest[st].rotation.conjugate(),
                        );
                        goal.y = support + (at.y - depth).max(0.) * k;
                    } else {
                        goal.y = goal.y.max(support);
                    }
                }
                // Only a supported foot should drive the pelvis. In flight the
                // corrected FK already transfers both segment directions; a
                // bind-relative ankle offset would straighten a bent knee.
                let clearance = goal.y - floor[side];
                let band = ((t_rest[th].translation.y - base.y).abs() * 0.1).max(PLANT_HEIGHT);
                // Keep the first quarter of the band for toe roll and low steps.
                let t = ((clearance / band - 0.25) / 0.75).clamp(0., 1.);
                swing[side] = t * t * (3. - 2. * t);
                goals[side] = goal.lerp(mt[ft].translation, swing[side]);
                goals[side].y = goals[side].y.max(floor[side]);
            }
            let mut drop = 0f32;
            for &l in &self.legs {
                let side = usize::from(l == LEG[1]);
                if swing[side] == 1. {
                    continue;
                }
                let (up, lo, ft) = (
                    target_map.nodes[l] as usize,
                    target_map.nodes[l + 1] as usize,
                    target_map.nodes[l + 2] as usize,
                );
                let (a, b, c) = (mt[up].translation, mt[lo].translation, mt[ft].translation);
                let reach = (b - a).length() + (c - b).length() - 1e-4;
                let v = goals[side] - a;
                if v.length() > reach {
                    // The hips at a + d·y reach the goal: |v - d·y| = reach.
                    drop = drop.min(-crate::ik::support_drop(v, reach, Vec3::NEG_Y));
                }
            }
            if drop < 0.0 {
                let p = parent_model(target, &mt, th);
                pt[th].translation = p.inverse_transform_point(hips_at + Vec3::Y * drop);
                mt = model(target, &pt);
            }
            for &l in &self.legs {
                let chain = [l, l + 1, l + 2].map(|b| target_map.nodes[b] as usize);
                let side = usize::from(l == LEG[1]);
                let mut goal = goals[side];
                goal.y = (goal.y + drop * swing[side]).max(floor[side]);
                if swing[side] == 1. && mt[chain[2]].translation.y >= floor[side] {
                    continue;
                }
                let source_leg =
                    [l, l + 1, l + 2].map(|b| ms[source_map.nodes[b] as usize].translation);
                let hint = crate::ik::bend_hint(source_leg, goal - mt[chain[0]].translation);
                solve_leg(target, &mut pt, &mut mt, chain, goal, desired(l + 2), hint);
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
            window.rotate_left(1);
            window[4] = frames.next();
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

/// Bend in the existing knee plane without changing the foot orientation.
fn solve_leg(
    target: &SkeletonAsset,
    pt: &mut [Trs],
    mt: &mut Vec<Trs>,
    [up, lo, ft]: [usize; 3],
    goal: Vec3,
    rotation: Quat,
    hint: Vec3,
) {
    let (a, b, c) = (mt[up].translation, mt[lo].translation, mt[ft].translation);
    let (l1, l2) = ((b - a).length(), (c - b).length());
    let to = goal - a;
    let dist = to.length();
    if l1 < 1e-6 || l2 < 1e-6 || dist < 1e-6 {
        return;
    }
    let dir = to / dist;
    let fallback = if dir.z.abs() < 0.9999 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let [_, knee, tip] =
        crate::ik::two_bone_positions(a, [l1, l2], dir, dist, hint, fallback, 1e-6);
    let r_up = unit(rotation_arc(b - a, knee - a) * mt[up].rotation);
    set_model_rotation(target, pt, mt, up, r_up);
    let mt2 = model(target, pt);
    let (b2, c2) = (mt2[lo].translation, mt2[ft].translation);
    let r_lo = unit(rotation_arc(c2 - b2, tip - b2) * mt2[lo].rotation);
    set_model_rotation(target, pt, &mt2, lo, r_lo);
    let mt3 = model(target, pt);
    set_model_rotation(target, pt, &mt3, ft, rotation);
    *mt = model(target, pt);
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
