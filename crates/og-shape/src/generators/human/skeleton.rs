//! The model's rig on the names of the standard skeleton, `og_anim::HUMAN_BONES`.
use super::Model;
use glam::DVec3;

/// A joint at rest. Rest rotations are none.
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub head: DVec3,
}

/// A rig bone's name: `left_elbow_twist_2` is `leftLowerArmTwist2`.
fn name(rig: &str) -> Result<String, String> {
    let (side, rest) = ["left", "right"]
        .into_iter()
        .find_map(|s| Some((s, rig.strip_prefix(s)?.strip_prefix('_')?)))
        .unwrap_or(("", rig));
    let (part, twist) = match rest.split_once("_twist_") {
        Some((p, i)) => (p, format!("Twist{i}")),
        None => (rest, String::new()),
    };
    let part = match part {
        "hips" => "hips",
        "spine_1" => "spine",
        "spine_2" => "chest",
        "spine_3" => "upperChest",
        "neck" => "neck",
        "head" => "head",
        "eye" => "Eye",
        "shoulder" => "Shoulder",
        "arm" => "UpperArm",
        "elbow" => "LowerArm",
        "hand" => "Hand",
        "leg" => "UpperLeg",
        "knee" => "LowerLeg",
        "foot" => "Foot",
        "toe_base" => "Toes",
        finger => {
            let (f, i) = finger
                .strip_prefix("hand_")
                .unwrap_or(finger)
                .rsplit_once('_')
                .ok_or_else(|| format!("the human model has an unknown bone '{rig}'"))?;
            let finger = match f {
                "thumb" => "Thumb",
                "index" => "Index",
                "middle" => "Middle",
                "ring" => "Ring",
                "pinky" => "Little",
                _ => return Err(format!("the human model has an unknown bone '{rig}'")),
            };
            let bone = match (f, i) {
                ("thumb", "1") => "Metacarpal",
                ("thumb", "2") | (_, "1") => "Proximal",
                (_, "2") => "Intermediate",
                (_, "3") => "Distal",
                _ => "Tip",
            };
            return Ok(format!("{side}{finger}{bone}"));
        }
    };
    Ok(format!("{side}{part}{twist}"))
}

/// The bones, and which of them each of the rig's drives.
///
/// The joints come first, so a parent leads its children. A twist helper
/// lies along its joint's bone at its share. An upper arm's and a thigh's own
/// flesh goes to a helper too: a clip turns that joint about its bone, and
/// only the flesh further down should follow.
pub(super) fn bones(m: &Model, joints: &[DVec3]) -> Result<(Vec<Bone>, Vec<u16>), String> {
    let mut out = Vec::with_capacity(m.rig_names.len() + 4);
    for (i, rig) in m.rig_names.iter().enumerate() {
        let (parent, head) = if i < joints.len() {
            (m.joint_parents[i], joints[i])
        } else {
            let c = m.rig_controls[i];
            let child = m.joint_parents.iter().position(|&p| p == Some(c));
            let quarter = rig
                .rsplit_once('_')
                .and_then(|(_, n)| n.parse::<f64>().ok());
            let (Some(child), Some(quarter)) = (child, quarter) else {
                return Err(format!("the human model's twist '{rig}' has no bone"));
            };
            let along = joints[child] - joints[c];
            (Some(c), joints[c] + along * (quarter / 4.0))
        };
        out.push(Bone {
            name: name(rig)?,
            parent,
            head,
        });
    }
    let mut of_rig: Vec<u16> = (0..out.len() as u16).collect();
    for limb in ["left_arm", "left_leg", "right_arm", "right_leg"] {
        let at = m.joint(limb);
        of_rig[at] = out.len() as u16;
        out.push(Bone {
            name: format!("{}Twist0", out[at].name),
            parent: Some(at),
            head: joints[at],
        });
    }
    Ok((out, of_rig))
}
