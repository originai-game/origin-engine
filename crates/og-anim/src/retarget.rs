//! Humanoid retargeting: a clip made for one rig played by another with
//! other proportions, rest orientations and bone names.
//!
//! - [`HumanoidMap`]: which node of a skeleton is each of the 52 standard
//!   humanoid bones ([`HUMAN_BONES`]), from imported roles, rest chains and the
//!   common naming schemes ([`SCHEMES`]: Mixamo, VRM, Unity's humanoid,
//!   Blender Rigify, Unreal's mannequin, plain Blender names, NVIDIA's SOMA,
//!   Tripo, Poser and Daz) or written in
//!   a checked TS rig declaration ([`RigAsset`]), which can name the scheme and
//!   override single bones.
//! - [`retarget`]: a clip of the source rig rewritten for the target rig;
//!   [`PreparedRetarget`] does the per-rig work once for clips that share
//!   their channels.
//!   Per frame, each mapped bone's model-space rotation change from the
//!   source's rest pose is applied to the target bone, after a rest
//!   correction that turns the target's rest bone direction onto the
//!   source's (so a T-posed rig plays an A-posed rig's clip); the target
//!   keeps its own bone lengths; the hips travel by the source's travel
//!   scaled by the ratio of leg lengths (root motion preserved, hip height
//!   scaled). No joint is solved: the legs bend as the recording's do.
//!
//! The cook uses it for a model's `animation { library … }` (clips of an
//! animation library glTF written into the model's `#anim` blob) and the
//! runtime for `og.anim.retarget`. Deterministic like the rest of the crate:
//! `+ - * /` and `sqrt` on f32, in node order.

mod detect;
mod hands;
mod limits;
mod motion;

pub(crate) use hands::Hand;
use motion::parent_model;
pub use motion::{
    FootPlants, PLANT_HEIGHT, PreparedRetarget, RetargetOptions, Retargeted, mirror, mirror_name,
    retarget,
};
pub(crate) use motion::{TwistBone, share_twist, twist_bones};

use crate::asset::{Channel, ChannelPath, ClipAsset, NONE, SkeletonAsset, bind};
use crate::pose::{Pose, sample};
use crate::samples::Samples;
use crate::xform::{Trs, rotation_arc, unit};
use og_core::glam::{Quat, Vec3};
use og_core::{Error, ErrorKind, Result};

/// The standard humanoid bones, in the order [`HumanoidMap::nodes`] holds
/// them (a parent comes before its children). The names are VRM's and
/// Unity's humanoid names.
pub const HUMAN_BONES: [&str; HUMAN_BONE_COUNT] = [
    "hips",
    "spine",
    "chest",
    "upperChest",
    "neck",
    "head",
    "leftShoulder",
    "leftUpperArm",
    "leftLowerArm",
    "leftHand",
    "rightShoulder",
    "rightUpperArm",
    "rightLowerArm",
    "rightHand",
    "leftUpperLeg",
    "leftLowerLeg",
    "leftFoot",
    "leftToes",
    "rightUpperLeg",
    "rightLowerLeg",
    "rightFoot",
    "rightToes",
    "leftThumbMetacarpal",
    "leftThumbProximal",
    "leftThumbDistal",
    "leftIndexProximal",
    "leftIndexIntermediate",
    "leftIndexDistal",
    "leftMiddleProximal",
    "leftMiddleIntermediate",
    "leftMiddleDistal",
    "leftRingProximal",
    "leftRingIntermediate",
    "leftRingDistal",
    "leftLittleProximal",
    "leftLittleIntermediate",
    "leftLittleDistal",
    "rightThumbMetacarpal",
    "rightThumbProximal",
    "rightThumbDistal",
    "rightIndexProximal",
    "rightIndexIntermediate",
    "rightIndexDistal",
    "rightMiddleProximal",
    "rightMiddleIntermediate",
    "rightMiddleDistal",
    "rightRingProximal",
    "rightRingIntermediate",
    "rightRingDistal",
    "rightLittleProximal",
    "rightLittleIntermediate",
    "rightLittleDistal",
];

/// How many standard bones there are: 22 for the body, then 15 per hand
/// (VRM 1.0's finger bones: thumb, index, middle, ring and little, three
/// each, from the hand out).
pub const HUMAN_BONE_COUNT: usize = 52;

/// The naming schemes [`HumanoidMap::detect`] tries, in tie-break order.
pub const SCHEMES: [&str; 9] = [
    "mixamo", "vrm", "unity", "rigify", "ue", "blender", "soma", "tripo", "daz",
];

const HIPS: usize = 0;
const SPINE: usize = 1;
const CHEST: usize = 2;
const UPPER_CHEST: usize = 3;
const NECK: usize = 4;
const HEAD: usize = 5;
/// The first bone of each side's arm and leg.
const ARM: [usize; 2] = [6, 10];
const LEG: [usize; 2] = [14, 18];
/// The first finger bone of each hand (the thumb's metacarpal); a hand's
/// fingers are thumb, index, middle, ring, little, three bones each.
const FINGERS: [usize; 2] = [22, 37];

/// Which bone a standard bone hangs from (`usize::MAX` for the hips).
fn parent_bone(bone: usize) -> usize {
    match bone {
        HIPS => usize::MAX,
        SPINE | 14 | 18 => HIPS,
        CHEST..=HEAD => bone - 1,
        6 | 10 => UPPER_CHEST,
        7..=9 | 11..=13 | 15..=17 | 19..=21 => bone - 1,
        _ => {
            let side = (bone >= FINGERS[1]) as usize;
            let k = bone - FINGERS[side];
            if k.is_multiple_of(3) {
                ARM[side] + 3
            } else {
                bone - 1
            }
        }
    }
}

/// The bones a bone points at, in preference order (its rest direction is
/// towards the first one mapped on both rigs).
fn children(bone: usize) -> &'static [usize] {
    // A hand points at its middle finger (else index, ring, little).
    const HAND_L: [usize; 4] = [
        FINGERS[0] + 6,
        FINGERS[0] + 3,
        FINGERS[0] + 9,
        FINGERS[0] + 12,
    ];
    const HAND_R: [usize; 4] = [
        FINGERS[1] + 6,
        FINGERS[1] + 3,
        FINGERS[1] + 9,
        FINGERS[1] + 12,
    ];
    static NEXT: [usize; HUMAN_BONE_COUNT] = {
        let mut n = [0; HUMAN_BONE_COUNT];
        let mut i = 0;
        while i < HUMAN_BONE_COUNT {
            n[i] = i + 1;
            i += 1;
        }
        n
    };
    if bone >= FINGERS[0] && bone < HUMAN_BONE_COUNT {
        let k = (bone - FINGERS[(bone >= FINGERS[1]) as usize]) % 3;
        return if k < 2 { &NEXT[bone..bone + 1] } else { &[] };
    }
    match bone {
        9 => &HAND_L,
        13 => &HAND_R,
        SPINE => &[CHEST, UPPER_CHEST, NECK],
        CHEST => &[UPPER_CHEST, NECK],
        UPPER_CHEST => &[NECK],
        NECK => &[HEAD],
        6 => &[7],
        7 => &[8],
        8 => &[9],
        10 => &[11],
        11 => &[12],
        12 => &[13],
        14 => &[15],
        15 => &[16],
        16 => &[17],
        18 => &[19],
        19 => &[20],
        20 => &[21],
        _ => &[],
    }
}

/// The index of a standard bone by name ([`HUMAN_BONES`]).
pub fn human_bone(name: &str) -> Option<usize> {
    HUMAN_BONES.iter().position(|b| *b == name)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Centre,
    Left,
    Right,
}

/// A part of the body, before its side.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Hips,
    Spine,
    Chest,
    UpperChest,
    Neck,
    Head,
    Shoulder,
    UpperArm,
    LowerArm,
    Hand,
    UpperLeg,
    LowerLeg,
    Foot,
    Toes,
    /// A finger (0 thumb … 4 little) and its bone from the hand out (0..3).
    Finger(usize, usize),
}

/// The hand a finger bone hangs from, `None` for a bone that is not a finger.
fn hand_of(bone: usize) -> Option<usize> {
    (bone >= FINGERS[0] && bone < HUMAN_BONE_COUNT).then(|| ARM[(bone >= FINGERS[1]) as usize] + 3)
}

/// The finger bone a squashed name is: an optional `hand`, `finger` or
/// `f` prefix (Mixamo's `HandIndex1`, Rigify's `f_index.01`), the finger
/// (`thumb`, `index`, `middle`, `ring`, `pinky` or `little`) and its bone
/// from the hand, 1 to 3 (`1` or `01`).
fn finger(squashed: &str) -> Option<Part> {
    const NAMES: [(&str, usize); 6] = [
        ("thumb", 0),
        ("index", 1),
        ("middle", 2),
        ("ring", 3),
        ("pinky", 4),
        ("little", 4),
    ];
    let named = |s: &str| NAMES.iter().find(|(n, _)| s.starts_with(n)).copied();
    let mut s = squashed;
    for prefix in ["hand", "finger", "f"] {
        if let Some(r) = s.strip_prefix(prefix)
            && named(r).is_some()
        {
            s = r;
            break;
        }
    }
    let (name, f) = named(s)?;
    let k = match &s[name.len()..] {
        "1" | "01" => 0,
        "2" | "02" => 1,
        "3" | "03" => 2,
        _ => return None,
    };
    Some(Part::Finger(f, k))
}

fn bone_of(side: Side, part: Part) -> Option<usize> {
    let centre = match part {
        Part::Hips => Some(HIPS),
        Part::Spine => Some(SPINE),
        Part::Chest => Some(CHEST),
        Part::UpperChest => Some(UPPER_CHEST),
        Part::Neck => Some(NECK),
        Part::Head => Some(HEAD),
        _ => None,
    };
    let offset = |base: [usize; 2], k: usize| match side {
        Side::Left => Some(base[0] + k),
        Side::Right => Some(base[1] + k),
        Side::Centre => None,
    };
    match (side, centre) {
        (Side::Centre, Some(b)) => Some(b),
        (_, Some(_)) => None,
        _ => match part {
            Part::Shoulder => offset(ARM, 0),
            Part::UpperArm => offset(ARM, 1),
            Part::LowerArm => offset(ARM, 2),
            Part::Hand => offset(ARM, 3),
            Part::UpperLeg => offset(LEG, 0),
            Part::LowerLeg => offset(LEG, 1),
            Part::Foot => offset(LEG, 2),
            Part::Toes => offset(LEG, 3),
            Part::Finger(f, k) => offset(FINGERS, 3 * f + k),
            _ => None,
        },
    }
}

/// `name` lower-cased without `_`, `-`, `.` and spaces.
fn squash(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '_' | '-' | '.' | ' '))
        .flat_map(char::to_lowercase)
        .collect()
}

/// The name after any namespace (`mixamorig:Hips`, `Armature|Hips`).
fn local_name(name: &str) -> &str {
    name.rsplit([':', '|']).next().unwrap_or(name)
}

/// Splits a `Left`/`Right` prefix off a squashed name.
fn side_prefix(s: &str) -> (Side, &str) {
    if let Some(r) = s.strip_prefix("left") {
        (Side::Left, r)
    } else if let Some(r) = s.strip_prefix("right") {
        (Side::Right, r)
    } else {
        (Side::Centre, s)
    }
}

/// Splits a side suffix (`.L`, `_L`, `.Left`, `_left`, ...) off a lower-cased name.
fn side_suffix(s: &str) -> (Side, &str) {
    for (suffix, side) in [
        (".left", Side::Left),
        ("_left", Side::Left),
        (".right", Side::Right),
        ("_right", Side::Right),
        (".l", Side::Left),
        ("_l", Side::Left),
        (".r", Side::Right),
        ("_r", Side::Right),
    ] {
        if let Some(r) = s.strip_suffix(suffix) {
            return (side, r);
        }
    }
    (Side::Centre, s)
}

/// The standard bone a node name is in `scheme`, if any.
fn classify(scheme: &str, name: &str) -> Option<usize> {
    let lower = local_name(name).to_lowercase();
    match scheme {
        "mixamo" => {
            // mixamorig:Hips, mixamorig1:LeftUpLeg, mixamorig_LeftArm, Hips.
            let full = name.to_lowercase();
            let s = match full.strip_prefix("mixamorig") {
                Some(r) => r
                    .trim_start_matches(|c: char| c.is_ascii_digit())
                    .trim_start_matches([':', '_']),
                None => lower.as_str(),
            };
            let (side, rest) = side_prefix(s);
            let part = match rest {
                "hips" => Part::Hips,
                "spine" => Part::Spine,
                // Meshy's rigs write Mixamo's names with two digits.
                "spine1" | "spine01" => Part::Chest,
                "spine2" | "spine02" => Part::UpperChest,
                "neck" => Part::Neck,
                "head" => Part::Head,
                "shoulder" => Part::Shoulder,
                "arm" => Part::UpperArm,
                "forearm" => Part::LowerArm,
                "hand" => Part::Hand,
                "upleg" => Part::UpperLeg,
                "leg" => Part::LowerLeg,
                "foot" => Part::Foot,
                "toebase" => Part::Toes,
                r => finger(r)?,
            };
            bone_of(side, part)
        }
        "vrm" => {
            // VRoid's J_Bip_C_Hips, J_Bip_L_UpperLeg, ...
            let s = lower.strip_prefix("j_bip_")?;
            let (side, rest) = match s.split_once('_')? {
                ("c", r) => (Side::Centre, r),
                ("l", r) => (Side::Left, r),
                ("r", r) => (Side::Right, r),
                _ => return None,
            };
            let part = match squash(rest).as_str() {
                "hips" => Part::Hips,
                "spine" => Part::Spine,
                "chest" => Part::Chest,
                "upperchest" => Part::UpperChest,
                "neck" => Part::Neck,
                "head" => Part::Head,
                "shoulder" => Part::Shoulder,
                "upperarm" => Part::UpperArm,
                "lowerarm" => Part::LowerArm,
                "hand" => Part::Hand,
                "upperleg" => Part::UpperLeg,
                "lowerleg" => Part::LowerLeg,
                "foot" => Part::Foot,
                "toebase" | "toes" => Part::Toes,
                r => finger(r)?,
            };
            bone_of(side, part)
        }
        "unity" => {
            // The standard names themselves: Hips, LeftUpperLeg, leftUpperLeg.
            let s = squash(local_name(name));
            HUMAN_BONES.iter().position(|b| b.to_lowercase() == s)
        }
        "rigify" => {
            // Rigify's deform bones: DEF-spine (the hips), DEF-thigh.L, ...
            let s = lower.strip_prefix("def-")?;
            let (side, rest) = side_suffix(s);
            let part = match rest {
                "spine" => Part::Hips,
                "spine.001" => Part::Spine,
                "spine.002" => Part::Chest,
                "spine.003" => Part::UpperChest,
                "spine.004" => Part::Neck,
                "spine.006" => Part::Head,
                "shoulder" => Part::Shoulder,
                "upper_arm" => Part::UpperArm,
                "forearm" => Part::LowerArm,
                "hand" => Part::Hand,
                "thigh" => Part::UpperLeg,
                "shin" => Part::LowerLeg,
                "foot" => Part::Foot,
                "toe" => Part::Toes,
                r => finger(&squash(r))?,
            };
            bone_of(side, part)
        }
        "ue" => {
            // Unreal's mannequin: pelvis, spine_01, thigh_l, calf_l, ball_l.
            let (side, rest) = match lower.as_str() {
                s if s.ends_with("_l") => (Side::Left, &s[..s.len() - 2]),
                s if s.ends_with("_r") => (Side::Right, &s[..s.len() - 2]),
                s => (Side::Centre, s),
            };
            let part = match rest {
                "pelvis" => Part::Hips,
                "spine_01" => Part::Spine,
                "spine_02" => Part::Chest,
                "spine_03" => Part::UpperChest,
                "neck_01" => Part::Neck,
                "head" => Part::Head,
                "clavicle" => Part::Shoulder,
                "upperarm" => Part::UpperArm,
                "lowerarm" => Part::LowerArm,
                "hand" => Part::Hand,
                "thigh" => Part::UpperLeg,
                "calf" => Part::LowerLeg,
                "foot" => Part::Foot,
                "ball" => Part::Toes,
                r => finger(&squash(r))?,
            };
            bone_of(side, part)
        }
        "blender" => {
            // Plain names with a side suffix: hips, spine, thigh.L, shin_R, upper_arm.L.
            let (mut side, rest) = side_suffix(&lower);
            let mut rest = squash(rest);
            if side == Side::Centre {
                let (s, r) = side_prefix(&rest);
                side = s;
                rest = r.to_string();
            }
            let part = match rest.as_str() {
                "hips" | "pelvis" => Part::Hips,
                "spine" => Part::Spine,
                "chest" => Part::Chest,
                "upperchest" => Part::UpperChest,
                "neck" => Part::Neck,
                "head" => Part::Head,
                "shoulder" | "clavicle" => Part::Shoulder,
                "upperarm" | "arm" => Part::UpperArm,
                "forearm" | "lowerarm" => Part::LowerArm,
                "hand" => Part::Hand,
                "thigh" | "upperleg" => Part::UpperLeg,
                "shin" | "calf" | "lowerleg" => Part::LowerLeg,
                "foot" => Part::Foot,
                "toe" | "toes" => Part::Toes,
                r => finger(r)?,
            };
            bone_of(side, part)
        }
        "soma" => {
            // NVIDIA's SOMA: Spine1, Spine2, Chest,
            // Neck1, LeftLeg (the thigh), LeftShin, LeftToeBase; a finger's 1
            // is its metacarpal (the thumb's is the standard one).
            let (side, rest) = side_prefix(&lower);
            let part = match rest {
                "hips" => Part::Hips,
                "spine1" => Part::Spine,
                "spine2" => Part::Chest,
                "chest" => Part::UpperChest,
                "neck1" => Part::Neck,
                "head" => Part::Head,
                "shoulder" => Part::Shoulder,
                "arm" => Part::UpperArm,
                "forearm" => Part::LowerArm,
                "hand" => Part::Hand,
                "leg" => Part::UpperLeg,
                "shin" => Part::LowerLeg,
                "foot" => Part::Foot,
                "toebase" => Part::Toes,
                r => {
                    let r = r.strip_prefix("hand")?;
                    let digit = r.find(|c: char| c.is_ascii_digit())?;
                    let (name, k) = (&r[..digit], r[digit..].parse::<usize>().ok()?);
                    let k = if name == "thumb" {
                        k
                    } else {
                        k.checked_sub(1)?
                    };
                    finger(&format!("{name}{k}"))?
                }
            };
            bone_of(side, part)
        }
        "tripo" => {
            // Tripo's rigs: Hip, Spine01, NeckTwist01, L_Thigh, L_ToeBase.
            // Waist stands on the Hip, so the spine begins at Spine01.
            let (side, rest) = match lower.split_at_checked(2) {
                Some(("l_", r)) => (Side::Left, r),
                Some(("r_", r)) => (Side::Right, r),
                _ => (Side::Centre, lower.as_str()),
            };
            let part = match rest {
                "hip" => Part::Hips,
                "spine01" => Part::Spine,
                "spine02" => Part::Chest,
                "necktwist01" => Part::Neck,
                "head" => Part::Head,
                "clavicle" => Part::Shoulder,
                "upperarm" => Part::UpperArm,
                "forearm" => Part::LowerArm,
                "hand" => Part::Hand,
                "thigh" => Part::UpperLeg,
                "calf" => Part::LowerLeg,
                "foot" => Part::Foot,
                "toebase" => Part::Toes,
                r => finger(r)?,
            };
            bone_of(side, part)
        }
        "daz" => {
            // Poser's figures and Daz's to Genesis 2, and their BVH: hip,
            // abdomen, rCollar, rShldr (the upper arm), rButtock over rThigh.
            let name = local_name(name);
            let (side, rest) = match name.chars().next()? {
                'l' if name[1..].starts_with(char::is_uppercase) => (Side::Left, &lower[1..]),
                'r' if name[1..].starts_with(char::is_uppercase) => (Side::Right, &lower[1..]),
                _ => (Side::Centre, lower.as_str()),
            };
            let part = match rest {
                "hip" => Part::Hips,
                "abdomen" => Part::Spine,
                "abdomen2" => Part::Chest,
                "chest" => Part::UpperChest,
                "neck" => Part::Neck,
                "head" => Part::Head,
                "collar" => Part::Shoulder,
                "shldr" => Part::UpperArm,
                "forearm" => Part::LowerArm,
                "hand" => Part::Hand,
                "thigh" => Part::UpperLeg,
                "shin" => Part::LowerLeg,
                "foot" => Part::Foot,
                "toe" => Part::Toes,
                r => finger(&r.replace("mid", "middle"))?,
            };
            bone_of(side, part)
        }
        _ => None,
    }
}

/// Which node of a skeleton each standard humanoid bone is.
#[derive(Clone, Debug, PartialEq)]
pub struct HumanoidMap {
    /// The primary scheme ([`SCHEMES`], including `vrm` for embedded roles),
    /// `topology` for unnamed rest chains, `custom`
    /// when a rig file named every bone it maps, `none` when nothing matched.
    pub scheme: String,
    /// Per standard bone ([`HUMAN_BONES`] order): the node index, or [`NONE`].
    pub nodes: [u32; HUMAN_BONE_COUNT],
    /// Per-role evidence, since one rig may mix overrides, embedded roles and names.
    pub sources: [&'static str; HUMAN_BONE_COUNT],
}

fn invalid(reason: String) -> Error {
    Error::new(ErrorKind::Invalid, reason)
}

/// Unity's legacy (and VRM 0.x's) thumb is Proximal, Intermediate, Distal,
/// its Proximal the metacarpal: on a side whose thumb has an `Intermediate`
/// node and no `Metacarpal`, the names are read so, Proximal as the
/// metacarpal and Intermediate as the proximal (VRM 1.0's names, which
/// have no thumb Intermediate, stay as they are).
fn unity_legacy_thumbs(skeleton: &SkeletonAsset, nodes: &mut [u32; HUMAN_BONE_COUNT]) {
    for (side, base) in [("left", FINGERS[0]), ("right", FINGERS[1])] {
        let intermediate = format!("{side}thumbintermediate");
        let Some(i) = skeleton
            .nodes
            .iter()
            .position(|n| squash(local_name(&n.name)) == intermediate)
        else {
            continue;
        };
        // The thumb's bones are base (metacarpal), base + 1, base + 2.
        if nodes[base] == NONE {
            nodes[base] = nodes[base + 1];
            nodes[base + 1] = i as u32;
        }
    }
}

/// The spine's bones (spine, chest, upper chest) in the order they hang
/// from the hips, whatever their names number: Meshy's auto-rig names
/// Mixamo's spine from the top down (Hips, Spine02, Spine01, Spine, neck),
/// so read by name its upper chest sat under its chest and the torso was
/// drawn folded.
fn spine_by_hierarchy(skeleton: &SkeletonAsset, nodes: &mut [u32; HUMAN_BONE_COUNT]) {
    let depth = |mut n: u32| {
        let mut d = 0;
        while let Some(node) = skeleton.nodes.get(n as usize) {
            n = node.parent;
            d += 1;
        }
        d
    };
    let mut spine: Vec<u32> = [SPINE, CHEST, UPPER_CHEST]
        .iter()
        .map(|&b| nodes[b])
        .filter(|&n| n != NONE)
        .collect();
    spine.sort_by_key(|&n| depth(n));
    let slots: Vec<usize> = [SPINE, CHEST, UPPER_CHEST]
        .into_iter()
        .filter(|&b| nodes[b] != NONE)
        .collect();
    for (b, n) in slots.into_iter().zip(spine) {
        nodes[b] = n;
    }
}

/// Semantic rest geometry. Helper nodes contribute their transforms but
/// never replace the landmarks that define segment lengths and palm roll.
pub struct HumanRest {
    pub forward: Option<Vec3>,
    pub missing_core: Vec<String>,
    pub invalid_chains: Vec<String>,
    pub segments: [Option<Vec3>; HUMAN_BONE_COUNT],
    pub palms: [Option<Vec3>; HUMAN_BONE_COUNT],
    pub foot_heights: [Option<f32>; HUMAN_BONE_COUNT],
}

impl HumanoidMap {
    fn palm(&self, rest: &[Trs], hand: usize) -> Option<Vec3> {
        let side = ARM.iter().position(|a| a + 3 == hand)?;
        let base = FINGERS[side];
        let at = |b: usize| rest.get(self.nodes[b] as usize).map(|t| t.translation);
        let along = (at(base + 6)? - at(hand)?).try_normalize()?;
        let across = (at(base + 3)? - at(base + 12)?).try_normalize()?;
        let normal = along.cross(across);
        (normal.length_squared() > 1e-4)
            .then(|| if side == 0 { normal } else { -normal }.normalize())
    }

    /// Inspect this map against its skeleton and model-space rest pose.
    pub fn inspect_rest(&self, skeleton: &SkeletonAsset, rest: &[Trs]) -> HumanRest {
        let at = |b: usize| rest.get(self.nodes[b] as usize).map(|t| t.translation);
        let forward = [LEG, [ARM[0] + 1, ARM[1] + 1]]
            .into_iter()
            .find_map(|[l, r]| (at(l)? - at(r)?).cross(Vec3::Y).try_normalize());
        let mut report = HumanRest {
            forward,
            missing_core: Vec::new(),
            invalid_chains: Vec::new(),
            segments: [None; HUMAN_BONE_COUNT],
            palms: [None; HUMAN_BONE_COUNT],
            foot_heights: [None; HUMAN_BONE_COUNT],
        };
        for (b, name) in HUMAN_BONES.into_iter().enumerate() {
            let Some(point) = at(b) else {
                if matches!(b, HIPS | SPINE | HEAD | 7..=9 | 11..=16 | 18..=20) {
                    report.missing_core.push(name.into());
                }
                continue;
            };
            let parent = detect::mapped_parent(&self.nodes, b);
            let segment = if b == HIPS {
                at(SPINE)
            } else {
                children(b).iter().find_map(|&c| at(c))
            }
            .map(|end| end - point);
            if (parent != NONE && !detect::ancestor(skeleton, self.nodes[b], parent))
                || segment.is_some_and(|v| v.length_squared() < 1e-12)
            {
                report.invalid_chains.push(name.into());
            }
            report.segments[b] = segment;
            report.palms[b] = self.palm(rest, b);
            if LEG.iter().any(|l| l + 2 == b) {
                report.foot_heights[b] = Some(point.y);
            }
        }
        report
    }

    /// The map `scheme` reads from the node names (the first node of each
    /// bone, in node order); an unknown scheme is refused.
    pub fn with_scheme(skeleton: &SkeletonAsset, scheme: &str) -> Result<HumanoidMap> {
        let Some(scheme) = SCHEMES.into_iter().find(|&s| s == scheme) else {
            return Err(invalid(format!(
                "'{scheme}' is not a rig naming scheme ({})",
                SCHEMES.join(", ")
            )));
        };
        let mut nodes = [NONE; HUMAN_BONE_COUNT];
        for (i, n) in skeleton.nodes.iter().enumerate() {
            if let Some(b) = classify(scheme, &n.name)
                && nodes[b] == NONE
            {
                nodes[b] = i as u32;
            }
        }
        if scheme == "unity" {
            unity_legacy_thumbs(skeleton, &mut nodes);
        }
        spine_by_hierarchy(skeleton, &mut nodes);
        Ok(HumanoidMap {
            scheme: scheme.to_string(),
            sources: [scheme; HUMAN_BONE_COUNT],
            nodes,
        })
    }

    /// The standard skeleton, by its exact names: what the cook makes of every
    /// person it imports. `None` when a person's body is not all there.
    pub fn standard(skeleton: &SkeletonAsset) -> Option<HumanoidMap> {
        let mut nodes = [NONE; HUMAN_BONE_COUNT];
        for (i, n) in skeleton.nodes.iter().enumerate() {
            if let Some(b) = human_bone(&n.name)
                && nodes[b] == NONE
            {
                nodes[b] = i as u32;
            }
        }
        let map = HumanoidMap {
            scheme: "vrm".into(),
            sources: ["vrm"; HUMAN_BONE_COUNT],
            nodes,
        };
        map.is_person().then_some(map)
    }

    /// Whether hips, both knees and both elbows are mapped with what holds them.
    pub fn is_person(&self) -> bool {
        self.missing().is_empty()
    }

    /// The bones [`HumanoidMap::is_person`] asks for that are not mapped.
    pub fn missing(&self) -> Vec<&'static str> {
        let legs = LEG.into_iter().flat_map(|b| [b, b + 1]);
        let arms = ARM.into_iter().flat_map(|b| [b + 1, b + 2]);
        std::iter::once(HIPS)
            .chain(legs)
            .chain(arms)
            .filter(|&b| self.nodes[b] == NONE)
            .map(|b| HUMAN_BONES[b])
            .collect()
    }

    /// Best-effort map for probes and pose display. Ambiguous roles stay
    /// empty; use [`RigAsset::map`] with a default rig for checked auto detection.
    pub fn detect(skeleton: &SkeletonAsset) -> HumanoidMap {
        Self::standard(skeleton)
            .unwrap_or_else(|| detect::infer(skeleton, None, &[None; HUMAN_BONE_COUNT]).0)
    }

    /// The node of the standard bone `bone` (a [`HUMAN_BONES`] name).
    pub fn node(&self, bone: &str) -> Option<u32> {
        human_bone(bone)
            .map(|b| self.nodes[b])
            .filter(|&n| n != NONE)
    }

    /// How many standard bones are mapped.
    pub fn count(&self) -> usize {
        self.nodes.iter().filter(|&&n| n != NONE).count()
    }

    /// (standard bone, node name) of every mapped bone, in [`HUMAN_BONES`] order.
    pub fn bones<'a>(&self, skeleton: &'a SkeletonAsset) -> Vec<(&'static str, &'a str)> {
        HUMAN_BONES
            .iter()
            .zip(self.nodes)
            .filter(|(_, n)| *n != NONE)
            .filter_map(|(b, n)| Some((*b, skeleton.nodes.get(n as usize)?.name.as_str())))
            .collect()
    }
}

/// What a file's bones are, from a checked TS declaration, read as it imports. A naming scheme detects bones; explicit mappings override it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RigAsset {
    /// The scheme, or `None` for `auto`.
    pub scheme: Option<String>,
    /// Bones named outright: (standard bone index, node name or `None` for absent, line).
    pub bones: Vec<(usize, Option<String>, usize)>,
}

impl RigAsset {
    /// Shared domain invariants for checked input and native blob loading.
    pub fn validate(&self) -> Result<()> {
        if let Some(scheme) = &self.scheme
            && !SCHEMES.contains(&scheme.as_str())
        {
            return Err(invalid(format!("unknown humanoid scheme '{scheme}'")));
        }
        let mut seen = [false; HUMAN_BONE_COUNT];
        for (bone, _, _) in &self.bones {
            let Some(named) = seen.get_mut(*bone) else {
                return Err(invalid("unknown standard humanoid bone index".into()));
            };
            if std::mem::replace(named, true) {
                return Err(invalid(format!("'{}' is named twice", HUMAN_BONES[*bone])));
            }
        }
        Ok(())
    }

    /// The map of `skeleton`: its scheme's (or the detected one), then the
    /// bones named outright. A named node the skeleton lacks is refused.
    pub fn map(&self, skeleton: &SkeletonAsset) -> Result<HumanoidMap> {
        self.validate()?;
        let mut overrides = [None; HUMAN_BONE_COUNT];
        for (b, node, line) in &self.bones {
            overrides[*b] = Some(match node {
                None => NONE,
                Some(name) => {
                    let mut matches = skeleton
                        .nodes
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| n.name == *name);
                    let (i, _) = matches.next().ok_or_else(|| {
                        let at = if *line == 0 {
                            String::new()
                        } else {
                            format!("line {line}: ")
                        };
                        invalid(format!(
                            "{at}{} is '{name}', which the skeleton does not have",
                            HUMAN_BONES[*b]
                        ))
                    })?;
                    if matches.next().is_some() {
                        return Err(invalid(format!(
                            "{}: rename duplicate node '{name}' before using file.rig",
                            HUMAN_BONES[*b]
                        )));
                    }
                    if overrides.contains(&Some(i as u32)) {
                        return Err(invalid(format!(
                            "file.rig assigns '{name}' twice; name a distinct node for {}",
                            HUMAN_BONES[*b]
                        )));
                    }
                    i as u32
                }
            });
        }
        let (mut m, conflict) = detect::infer(skeleton, self.scheme.as_deref(), &overrides);
        if let Some(reason) = conflict {
            return Err(invalid(reason));
        }
        if m.count() > 0 && self.scheme.is_none() && m.scheme == "none" {
            m.scheme = "custom".into();
        }
        Ok(m)
    }

    /// An internal text dump, not an author input or a cooked transport.
    pub fn to_text(&self) -> String {
        let mut s = String::from("type rig\n---\n");
        s.push_str(&format!(
            "scheme {}\n",
            self.scheme.as_deref().unwrap_or("auto")
        ));
        for (b, node, _) in &self.bones {
            match node {
                Some(n) => s.push_str(&format!("{} {n:?}\n", HUMAN_BONES[*b])),
                None => s.push_str(&format!("{} none\n", HUMAN_BONES[*b])),
            }
        }
        s
    }
}
