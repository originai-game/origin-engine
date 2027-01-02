//! BVH → glTF: a motion capture's skeleton as nodes and its frames as one
//! clip, named after the file. It holds no mesh, so it is a library of that
//! clip for another model's `animation.libraries`.
//!
//! **Rest.** A joint's `OFFSET` with no rotation. Most files put the root at
//! 0, so only the frames say how high it is: a skeleton whose lowest joint is
//! further than a tenth of its height from the ground is stood on it.
//! An `End Site` is a node `<joint>_end`, the tip of its bone.
//!
//! **Channels** turn a joint in the order they are listed, each about the
//! axis the ones before it left. A joint's position channels take the place
//! of its `OFFSET`, as Blender and MotionBuilder write them.
//!
//! **Axes.** +Y is up by convention, but Blender writes +Z: a skeleton more
//! than twice as long along Z as along Y is taken for that and turned.
//!
//! **Unit.** The file names none. Of metres, centimetres, millimetres and the
//! unit of the Carnegie Mellon captures, it is the one that leaves the
//! skeleton nearest a person's height; the import's `unit` says it outright.

use super::foreign::Converted;
use super::vox::Bin;
use glam::{DMat3, DQuat, DVec3};
use serde_json::json;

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

/// A file as a glTF binary. `name` is its clip's, `unit` the metres one of
/// its units is, inferred when absent.
pub(super) fn to_glb(bytes: &[u8], name: &str, unit: Option<f64>) -> Result<Converted, String> {
    let File {
        joints,
        step,
        frames,
    } = parse(&String::from_utf8_lossy(bytes))?;
    let mut places: Vec<DVec3> = Vec::with_capacity(joints.len());
    for j in &joints {
        places.push(j.parent.map_or(DVec3::ZERO, |p| places[p]) + j.offset);
    }
    let low = places
        .iter()
        .copied()
        .reduce(DVec3::min)
        .unwrap_or_default();
    let high = places
        .iter()
        .copied()
        .reduce(DVec3::max)
        .unwrap_or_default();
    let size = high - low;
    let z_up = size.z > 2.0 * size.y;
    let (height, floor) = if z_up {
        (size.z, low.z)
    } else {
        (size.y, low.y)
    };
    let mut notes = Vec::new();
    let unit = match unit {
        Some(unit) => unit,
        None => {
            if height <= 0.0 {
                return Err("BVH: the skeleton has no height to tell its unit by; say what one of its units is in metres: unit: 0.01".into());
            }
            let off = |u: f64| (height * u / PERSON).ln().abs();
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
    let turn = if z_up {
        notes.push("BVH: +Z is up in the file, as Blender writes it; turned to +Y".into());
        DQuat::from_mat3(&DMat3::from_cols(DVec3::X, DVec3::NEG_Z, DVec3::Y))
    } else {
        DQuat::IDENTITY
    };
    // Turning every joint's own axes alike leaves each one unturned at rest.
    let place = |v: DVec3| turn * v * unit;
    let axes = [DVec3::X, DVec3::Y, DVec3::Z].map(|a| turn * a);

    // 0.016667 is a sixtieth of a second.
    let rate = 1.0 / step;
    let rate = if (rate - rate.round()).abs() < 0.01 {
        rate.round()
    } else {
        rate
    };
    let times: Vec<f32> = (0..frames.len())
        .map(|i| (i as f64 / rate) as f32)
        .collect();
    let mut bin = Bin::default();
    let input = bin.add(
        bytemuck::cast_slice(&times),
        None,
        json!({ "componentType": 5126, "count": times.len(), "type": "SCALAR", "min": [0.0], "max": [times.last()] }),
    );
    let (mut nodes, mut channels, mut samplers) = (Vec::new(), Vec::new(), Vec::new());
    let mut first = 0;
    for (i, j) in joints.iter().enumerate() {
        let mut rest = place(j.offset);
        if j.parent.is_none() && floor.abs() > 0.1 * height {
            // Stood on the ground.
            rest.y -= floor * unit;
        }
        let children: Vec<usize> = (0..joints.len())
            .filter(|&c| joints[c].parent == Some(i))
            .collect();
        let mut node = json!({ "name": j.name, "translation": rest.as_vec3().to_array() });
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        nodes.push(node);
        let columns = first..first + j.channels.len();
        first = columns.end;
        let (mut positions, mut rotations) = (Vec::new(), Vec::new());
        let mut last = DQuat::IDENTITY;
        for frame in &frames {
            let (mut p, mut q) = (j.offset, DQuat::IDENTITY);
            for (channel, &v) in j.channels.iter().zip(&frame[columns.clone()]) {
                match *channel {
                    Channel::Position(axis) => p[axis] = v,
                    Channel::Rotation(axis) => {
                        q *= DQuat::from_axis_angle(axes[axis], v.to_radians())
                    }
                }
            }
            // Neighbouring keys on one hemisphere interpolate the short way.
            q = if q.dot(last) < 0.0 { -q } else { q };
            last = q;
            positions.push(place(p).as_vec3().to_array());
            rotations.push(q.normalize().as_quat().to_array());
        }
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
        let still = place(j.offset).as_vec3();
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
