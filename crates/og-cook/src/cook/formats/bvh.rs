//! BVH → glTF: a motion capture's skeleton as nodes and its frames as one
//! clip, named after the file. It holds no mesh, so it is a library of that
//! clip for another model's `animation.libraries`.
//!
//! **Rest.** A joint's `OFFSET` with no rotation. Most files put the root at
//! 0, so only the frames say how high it is: a skeleton whose lowest joint is
//! further than a tenth of its height from the ground is stood on it, and one
//! as far to the side is brought back over the origin.
//!
//! In many files (MotionBuilder's, and those of bones along X or Y) the joints
//! unturned are no person standing but a line of bones, or one with its arms
//! straight up, and the rest pose is nowhere. Where the names tell the body,
//! the rest is then the frame it stands straightest in, one with its arms out
//! to the sides before any other, turned to face +Z, and the clip's turns are
//! as they were. Where they do not, or it never
//! stands straight, a note says that the rest is wrong.
//!
//! An `End Site` is a node `<joint>_end`, the tip of its bone.
//!
//! **Channels** turn a joint in the order they are listed, each about the
//! axis the ones before it left. A joint's position channels take the place
//! of its `OFFSET`, as Blender and MotionBuilder write them.
//!
//! **Axes.** +Y is up by convention, but Blender writes +Z: the axis the head
//! is over the feet along, or for a body the names do not tell the one the
//! skeleton is more than twice as long along, is taken for up.
//!
//! **Unit.** The file names none. Of metres, centimetres, millimetres and the
//! unit of the Carnegie Mellon captures, it is the one that leaves the
//! skeleton nearest a person's height; the import's `unit` says it outright.
//!
//! The same bytes on every host: the trigonometry is `og_core::math::double`.

use super::foreign::Converted;
use super::vox::Bin;
use glam::{DMat3, DQuat, DVec3};
use og_anim::{HumanoidMap, SkeletonAsset, SkeletonNode, Trs};
use og_core::math::double;
use serde_json::json;
use std::cmp::Reverse;

/// What a file's numbers may count: the name the report uses, and metres.
const UNITS: [(&str, f64); 4] = [
    ("metres", 1.0),
    ("centimetres", 0.01),
    ("millimetres", 0.001),
    (
        "the Carnegie Mellon captures' 0.45 to the inch",
        0.0254 / 0.45,
    ),
];
const PERSON: f64 = 1.7;

#[derive(Clone, Copy)]
enum Channel {
    Position(usize),
    Rotation(usize),
}

struct Joint {
    name: String,
    parent: Option<usize>,
    offset: DVec3,
    channels: Vec<Channel>,
}

struct File {
    /// Parents before children.
    joints: Vec<Joint>,
    step: f64,
    /// A row of every channel's value per frame.
    frames: Vec<Vec<f64>>,
}

fn number(word: Option<&str>, at: usize, what: &str) -> Result<f64, String> {
    word.and_then(|w| w.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("BVH: line {at}: {what} needs a number"))
}

fn parse(text: &str) -> Result<File, String> {
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim()))
        .filter(|(_, l)| !l.is_empty());
    if !lines
        .next()
        .is_some_and(|(_, l)| l.eq_ignore_ascii_case("HIERARCHY"))
    {
        return Err("BVH: the file does not begin with HIERARCHY".into());
    }
    let mut joints: Vec<Joint> = Vec::new();
    // The joints whose braces are open.
    let mut open: Vec<usize> = Vec::new();
    loop {
        let (at, line) = lines.next().ok_or("BVH: no MOTION section")?;
        // `ROOT Hips {` and `ROOT Hips` over `{` are both written.
        let line = line.strip_suffix('{').unwrap_or(line).trim_end();
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        match word.to_ascii_uppercase().as_str() {
            "" => {}
            "MOTION" if open.is_empty() => break,
            key @ ("ROOT" | "JOINT" | "END") => {
                let parent = open.last().copied();
                let name = match (key, parent) {
                    ("END", Some(p)) => format!("{}_end", joints[p].name),
                    // 3ds Max names bones with spaces.
                    ("ROOT", None) | ("JOINT", Some(_)) => rest.to_string(),
                    _ => return Err(format!("BVH: line {at}: {key} is out of place")),
                };
                open.push(joints.len());
                joints.push(Joint {
                    name,
                    parent,
                    offset: DVec3::ZERO,
                    channels: Vec::new(),
                });
            }
            "}" => {
                open.pop()
                    .ok_or_else(|| format!("BVH: line {at}: a brace too many"))?;
            }
            key @ ("OFFSET" | "CHANNELS") => {
                let joint = open.last().map(|&j| &mut joints[j]);
                let joint =
                    joint.ok_or_else(|| format!("BVH: line {at}: {key} is out of place"))?;
                let mut words = rest.split_whitespace();
                if key == "OFFSET" {
                    for axis in 0..3 {
                        joint.offset[axis] = number(words.next(), at, "OFFSET")?;
                    }
                    continue;
                }
                let count = number(words.next(), at, "CHANNELS")?;
                for word in words {
                    joint
                        .channels
                        .push(match word.to_ascii_lowercase().as_str() {
                            "xposition" => Channel::Position(0),
                            "yposition" => Channel::Position(1),
                            "zposition" => Channel::Position(2),
                            "xrotation" => Channel::Rotation(0),
                            "yrotation" => Channel::Rotation(1),
                            "zrotation" => Channel::Rotation(2),
                            _ => return Err(format!("BVH: line {at}: '{word}' is no channel")),
                        });
                }
                if joint.channels.len() as f64 != count {
                    return Err(format!(
                        "BVH: line {at}: {count} channels declared, {} named",
                        joint.channels.len()
                    ));
                }
            }
            _ => return Err(format!("BVH: line {at}: '{word}' is not expected here")),
        }
    }
    let mut field = |name: &str| {
        let (at, line) = lines
            .next()
            .ok_or_else(|| format!("BVH: no '{name}' after MOTION"))?;
        let value = line
            .split_once(':')
            .filter(|(k, _)| k.trim().eq_ignore_ascii_case(name));
        number(value.map(|(_, v)| v.trim()), at, name)
    };
    let count = field("Frames")?;
    let step = field("Frame Time")?;
    if step <= 0.0 {
        return Err("BVH: the frame time is not positive".into());
    }
    let width: usize = joints.iter().map(|j| j.channels.len()).sum();
    if width == 0 {
        return Err("BVH: no joint has a channel".into());
    }
    // A frame is a line, but long ones are found wrapped.
    let mut frames = Vec::new();
    let mut row = Vec::with_capacity(width);
    for (at, line) in lines {
        for word in line.split_whitespace() {
            row.push(number(Some(word), at, "a frame")?);
            if row.len() == width {
                frames.push(std::mem::replace(&mut row, Vec::with_capacity(width)));
            }
        }
    }
    if !row.is_empty() || frames.len() as f64 != count || frames.is_empty() {
        return Err(format!(
            "BVH: {count} frames of {width} values declared, {} whole ones found: the file is cut short or its frames do not fit its channels",
            frames.len()
        ));
    }
    Ok(File {
        joints,
        step,
        frames,
    })
}

/// Every joint's turn and place within its parent at a frame.
type Pose = Vec<(DQuat, DVec3)>;

impl File {
    /// The joints at each frame, in the file's own unit and axes.
    fn poses(&self) -> Vec<Pose> {
        let mut last = vec![DQuat::IDENTITY; self.joints.len()];
        (self.frames.iter())
            .map(|frame| {
                let mut values = frame.iter();
                (self.joints.iter().zip(&mut last))
                    .map(|(joint, last)| {
                        let (mut q, mut at) = (DQuat::IDENTITY, joint.offset);
                        for (channel, &v) in joint.channels.iter().zip(&mut values) {
                            match *channel {
                                Channel::Position(axis) => at[axis] = v,
                                Channel::Rotation(axis) => {
                                    let (sin, cos) = double::sin_cos(double::to_radians(v) * 0.5);
                                    let mut turn = [0.0, 0.0, 0.0, cos];
                                    turn[axis] = sin;
                                    q *= DQuat::from_array(turn);
                                }
                            }
                        }
                        // Neighbouring keys on one hemisphere interpolate the short way.
                        *last = if q.dot(*last) < 0.0 { -q } else { q }.normalize();
                        (*last, at)
                    })
                    .collect()
            })
            .collect()
    }

    /// Each joint's turn and place in the file's space.
    fn placed(&self, pose: &Pose) -> Pose {
        let mut out: Pose = Vec::with_capacity(pose.len());
        for (joint, &(q, at)) in self.joints.iter().zip(pose) {
            out.push(match joint.parent {
                Some(p) => (out[p].0 * q, out[p].1 + out[p].0 * at),
                None => (q, at),
            });
        }
        out
    }

    /// The joints a body's names tell, by human bone.
    fn body(&self) -> Option<impl Fn(&str) -> Option<usize> + use<>> {
        let nodes = self.joints.iter().map(|j| SkeletonNode {
            name: j.name.clone(),
            parent: j.parent.map_or(og_anim::NONE, |p| p as u32),
            rest: Trs::IDENTITY,
            mesh: og_anim::NONE,
        });
        let map = HumanoidMap::detect(&SkeletonAsset {
            nodes: nodes.collect(),
            ..Default::default()
        });
        map.is_person()
            .then_some(move |bone: &str| map.node(bone).map(|n| n as usize))
    }
}

/// How straight a body stands, 1 upright on straight legs with straight arms
/// not held up: the cosine of whatever is furthest from it.
fn upright(pose: &Pose, up: DVec3, bone: &dyn Fn(&str) -> Option<usize>) -> f64 {
    let way = |from: &str, to: &str| {
        let (from, to) = (bone(from)?, bone(to)?);
        (pose[to].1 - pose[from].1).try_normalize()
    };
    let mut least = f64::MAX;
    let mut hold = |cos: Option<f64>| least = least.min(cos.unwrap_or(1.0));
    hold(
        way("hips", "neck")
            .or(way("hips", "head"))
            .map(|v| v.dot(up)),
    );
    for [hip, knee, foot, shoulder, elbow, hand] in [
        [
            "leftUpperLeg",
            "leftLowerLeg",
            "leftFoot",
            "leftUpperArm",
            "leftLowerArm",
            "leftHand",
        ],
        [
            "rightUpperLeg",
            "rightLowerLeg",
            "rightFoot",
            "rightUpperArm",
            "rightLowerArm",
            "rightHand",
        ],
    ] {
        hold(way(hip, knee).map(|v| -v.dot(up)));
        hold(way(knee, foot).map(|v| -v.dot(up)));
        let arm = way(shoulder, elbow).zip(way(elbow, hand));
        // Bones along +Y unturned hold the arms straight up, where nothing
        // tells which way a shoulder is rolled.
        hold(arm.map(|(upper, lower)| upper.dot(lower).min(1.5 - upper.dot(up))));
    }
    least
}

/// Whether both arms are held at least 30° out to their sides, as in a T-pose
/// or an A-pose: one put into a take to be rested in, which hanging arms,
/// however straight, are not told from a walk by.
fn arms_out(pose: &Pose, bone: &dyn Fn(&str) -> Option<usize>) -> bool {
    let at = |name: &str| bone(name).map(|j| pose[j].1);
    let out = || {
        let across = (at("leftUpperLeg")? - at("rightUpperLeg")?).try_normalize()?;
        let arm = |from, to| (at(to)? - at(from)?).try_normalize();
        let left = arm("leftUpperArm", "leftLowerArm")?.dot(across);
        let right = arm("rightUpperArm", "rightLowerArm")?.dot(-across);
        Some(left.min(right) >= 0.5)
    };
    out().unwrap_or(false)
}

/// An upright pose unturned but for what it is taken for: about 45°, which a
/// skeleton with its legs astride or its arms bent at rest is still within.
const STANDING: f64 = 0.7;
/// What a frame must come to to be the rest of a file without one: 25°.
const STRAIGHT: f64 = 0.9;

/// A file as a glTF binary. `name` is its clip's, `unit` the metres one of
/// its units is, inferred when absent.
pub(super) fn to_glb(bytes: &[u8], name: &str, unit: Option<f64>) -> Result<Converted, String> {
    let file = parse(&String::from_utf8_lossy(bytes))?;
    let poses = file.poses();
    let unturned: Pose = (file.joints.iter())
        .map(|j| (DQuat::IDENTITY, j.offset))
        .collect();
    let extent = |pose: &Pose, axis: DVec3| {
        let along = file.placed(pose).into_iter().map(|(_, at)| at.dot(axis));
        along.fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)))
    };
    let size = |axis| {
        let (low, high) = extent(&unturned, axis);
        high - low
    };
    let mut notes = Vec::new();
    let body = file.body();
    let mut z_up = size(DVec3::Z) > 2.0 * size(DVec3::Y);
    let mut rest = unturned.clone();
    if let Some(bone) = &body {
        let (hips, feet) = (bone("hips"), [bone("leftLowerLeg"), bone("rightLowerLeg")]);
        let over = poses.iter().fold(DVec3::ZERO, |sum, pose| {
            let placed = file.placed(pose);
            let at = |joint: Option<usize>| joint.map_or(DVec3::ZERO, |j| placed[j].1);
            sum + at(hips) * 2.0 - at(feet[0]) - at(feet[1])
        });
        z_up = over.z > over.y;
        let up = if z_up { DVec3::Z } else { DVec3::Y };
        if upright(&file.placed(&unturned), up, bone) < STANDING {
            let (_, cos, Reverse(frame)) = (poses.iter().enumerate())
                .map(|(i, pose)| {
                    let pose = file.placed(pose);
                    let cos = upright(&pose, up, bone);
                    (cos >= STRAIGHT && arms_out(&pose, bone), cos, Reverse(i))
                })
                .max_by(|a, b| {
                    (a.0.cmp(&b.0))
                        .then(a.1.total_cmp(&b.1))
                        .then(a.2.cmp(&b.2))
                })
                .expect("a file has a frame");
            let at = frame as f64 * file.step;
            if cos >= STRAIGHT {
                rest.clone_from(&poses[frame]);
                notes.push(format!(
                    "BVH: with its joints unturned the skeleton does not stand, so its rest is the frame it stands straightest in, at {at:.2} s; how its limbs are rolled there is not in the file, and is taken for how a person's are at rest"
                ));
            } else {
                notes.push(format!(
                    "warning: BVH: with its joints unturned the skeleton does not stand, and no frame stands straight enough to rest in (the nearest, at {at:.2} s, is {:.0}° off): on another body the motion is wrong. Add a frame of the actor in a T-pose and export again",
                    double::to_degrees(double::acos(cos.clamp(-1.0, 1.0)))
                ));
            }
        }
    } else if 2.0 * size(DVec3::Y).max(size(DVec3::Z)) < size(DVec3::X) {
        notes.push("warning: BVH: with its joints unturned the skeleton lies along X, and its names do not tell a person's bones, so its rest pose is unknown: on another body the motion is wrong. Export it with the joints unturned in a T-pose".into());
    }
    let up = if z_up { DVec3::Z } else { DVec3::Y };
    let turn = if z_up {
        notes.push("BVH: +Z is up in the file, as Blender writes it; turned to +Y".into());
        DQuat::from_mat3(&DMat3::from_cols(DVec3::X, DVec3::NEG_Z, DVec3::Y))
    } else {
        DQuat::IDENTITY
    };
    let (mut floor, top) = extent(&rest, up);
    let height = top - floor;
    let root = (file.joints.iter())
        .position(|j| j.parent.is_none())
        .expect("a file has a root");
    if rest[root].0 != DQuat::IDENTITY
        && let Some(bone) = &body
    {
        // Face +Z over the origin: where the actor stood in the take is no rest.
        let placed = file.placed(&rest);
        let at = |name| bone(name).map_or(DVec3::ZERO, |j| placed[j].1);
        let across = at("leftUpperLeg") - at("rightUpperLeg");
        let across = (across - up * across.dot(up)).normalize_or(DVec3::X);
        let face = DQuat::from_mat3(&DMat3::from_cols(DVec3::X, up, DVec3::X.cross(up)))
            * DQuat::from_mat3(&DMat3::from_cols(across, up, across.cross(up))).inverse();
        let (q, at) = rest[root];
        rest[root] = (face * q, up * at.dot(up));
    }
    // Some write the root's first frame as its offset, others the capture
    // volume's origin: no rest is so far from its own.
    let aside = rest[root].1 - up * rest[root].1.dot(up);
    if aside.length() > 0.1 * height {
        rest[root].1 -= aside;
    }
    if floor.abs() <= 0.1 * height {
        floor = 0.0;
    }
    rest[root].1 -= up * floor;
    let unit = match unit {
        Some(unit) => unit,
        None => {
            if height <= 0.0 {
                return Err("BVH: the skeleton has no height to tell its unit by; say what one of its units is in metres: unit: 0.01".into());
            }
            let off = |u: f64| (height * u / PERSON).max(PERSON / (height * u));
            let (what, unit) = UNITS
                .into_iter()
                .min_by(|a, b| off(a.1).total_cmp(&off(b.1)))
                .expect("units");
            notes.push(format!(
                "BVH: read in {what}, which makes the skeleton {:.2} m tall; `unit` on the import says another",
                height * unit
            ));
            unit
        }
    };
    // Turning every joint's own axes alike leaves each one unturned at rest.
    let place = |v: DVec3| (turn * v * unit).as_vec3();
    let turned = |q: DQuat| (turn * q * turn.inverse()).normalize().as_quat();

    // 0.016667 is a sixtieth of a second.
    let rate = 1.0 / file.step;
    let rate = if (rate - rate.round()).abs() < 0.01 {
        rate.round()
    } else {
        rate
    };
    let times: Vec<f32> = (0..poses.len()).map(|i| (i as f64 / rate) as f32).collect();
    let mut bin = Bin::default();
    let input = bin.add(
        bytemuck::cast_slice(&times),
        None,
        json!({ "componentType": 5126, "count": times.len(), "type": "SCALAR", "min": [0.0], "max": [times.last()] }),
    );
    let (mut nodes, mut channels, mut samplers) = (Vec::new(), Vec::new(), Vec::new());
    let joints = &file.joints;
    for (i, j) in joints.iter().enumerate() {
        let children: Vec<usize> = (0..joints.len())
            .filter(|&c| joints[c].parent == Some(i))
            .collect();
        let mut node = json!({
            "name": j.name,
            "translation": place(rest[i].1).to_array(),
            "rotation": turned(rest[i].0).to_array(),
        });
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        nodes.push(node);
        let positions: Vec<[f32; 3]> = (poses.iter())
            .map(|pose| place(pose[i].1).to_array())
            .collect();
        let rotations: Vec<[f32; 4]> = (poses.iter())
            .map(|pose| turned(pose[i].0).to_array())
            .collect();
        let moves = |axis: fn(&Channel) -> bool| j.channels.iter().any(axis);
        let mut key = |path: &str, data: &[f32], kind: &str| {
            let output = bin.add(
                bytemuck::cast_slice(data),
                None,
                json!({ "componentType": 5126, "count": times.len(), "type": kind }),
            );
            channels
                .push(json!({ "sampler": samplers.len(), "target": { "node": i, "path": path } }));
            samplers.push(json!({ "input": input, "output": output }));
        };
        // Blender gives every joint position channels that hold its offset.
        let still = place(rest[i].1);
        if moves(|c| matches!(c, Channel::Position(_)))
            && (j.parent.is_none()
                || positions
                    .iter()
                    .any(|&p| glam::Vec3::from(p).distance(still) > 1e-5))
        {
            key("translation", positions.as_flattened(), "VEC3");
        }
        if moves(|c| matches!(c, Channel::Rotation(_))) {
            key("rotation", rotations.as_flattened(), "VEC4");
        }
    }
    let roots: Vec<usize> = (0..joints.len())
        .filter(|&i| joints[i].parent.is_none())
        .collect();
    let glb = bin.finish(json!({
        "asset": { "version": "2.0", "generator": "og-cook BVH import" },
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "nodes": nodes,
        "animations": [{ "name": name, "channels": channels, "samplers": samplers }],
    }))?;
    Ok(Converted {
        glb,
        read: Vec::new(),
        notes,
    })
}
