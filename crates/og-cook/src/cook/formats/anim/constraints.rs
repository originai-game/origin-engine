//! VRMC_node_constraint 1.0 and `extras.ogTwist`: remap glTF indices and
//! schedule the drivers once. A mesh's `extras.ogPoseDrivers`: morph
//! targets driven by joint rotations.

use super::{CookError, NONE, NodeConstraintRow, PoseDriverRow, model, node_constraint::*};
use serde_json::Value;

pub(super) const EXTENSION: &str = "VRMC_node_constraint";

pub(super) fn parse(
    ext: &Value,
    node: u32,
    indices: &[u32],
) -> Result<NodeConstraintRow, &'static str> {
    if ext["specVersion"] != "1.0" {
        return Err("expected specVersion 1.0");
    }
    let constraint = &ext["constraint"];
    let (kind, axis, input) = match (
        constraint.get("rotation"),
        constraint.get("roll"),
        constraint.get("aim"),
    ) {
        (Some(v), None, None) => (ROTATION, 0, v),
        (None, Some(v), None) => {
            let axis = match v["rollAxis"].as_str() {
                Some("X") => 1,
                Some("Y") => 2,
                Some("Z") => 3,
                _ => return Err("invalid rollAxis"),
            };
            (ROLL, axis, v)
        }
        (None, None, Some(v)) => {
            let axis = match v["aimAxis"].as_str() {
                Some("PositiveX") => 1,
                Some("PositiveY") => 2,
                Some("PositiveZ") => 3,
                Some("NegativeX") => -1,
                Some("NegativeY") => -2,
                Some("NegativeZ") => -3,
                _ => return Err("invalid aimAxis"),
            };
            (AIM, axis, v)
        }
        _ => return Err("expected exactly one of rotation, roll or aim"),
    };
    let source = input["source"]
        .as_u64()
        .and_then(|i| indices.get(usize::try_from(i).ok()?))
        .copied()
        .ok_or("invalid source node")?;
    if source == node {
        return Err("a node cannot constrain itself");
    }
    let weight = match input.get("weight") {
        None => 1.0,
        Some(v) => v
            .as_f64()
            .filter(|w| (0.0..=1.0).contains(w))
            .ok_or("weight must be in [0, 1]")? as f32,
    };
    Ok(NodeConstraintRow {
        node,
        source,
        kind,
        axis,
        weight,
    })
}

/// A node's `extras.ogTwist` (`{source, fraction, axis}`): it turns about
/// the source's `axis` by `fraction` of the source's twist about it.
pub(super) fn twist(
    twist: &Value,
    node: u32,
    doc: &gltf::Document,
    indices: &[u32],
) -> Result<NodeConstraintRow, String> {
    let name = twist["source"]
        .as_str()
        .ok_or("source must be the name of a node")?;
    let mut named = doc.nodes().filter(|n| n.name() == Some(name));
    let source = match (named.next(), named.next()) {
        (Some(n), None) => indices[n.index()],
        (None, _) => return Err(format!("no node is named '{name}'")),
        (Some(_), Some(_)) => return Err(format!("two nodes are named '{name}'")),
    };
    if source == NONE {
        return Err(format!("'{name}' is not part of the skeleton"));
    }
    if source == node {
        return Err("a node cannot twist with itself".into());
    }
    let weight = twist["fraction"]
        .as_f64()
        .filter(|f| (-1.0..=1.0).contains(f))
        .ok_or("fraction must be a number in [-1, 1]")? as f32;
    let axis = match twist["axis"].as_str() {
        Some("X") => 1,
        Some("Y") => 2,
        Some("Z") => 3,
        _ => return Err("axis must be \"X\", \"Y\" or \"Z\" (the source's twist axis)".into()),
    };
    Ok(NodeConstraintRow {
        node,
        source,
        kind: TWIST,
        axis,
        weight,
    })
}

pub(super) fn read(
    doc: &gltf::Document,
    json: Option<&Value>,
    order: &model::NodeOrder,
) -> Result<Vec<NodeConstraintRow>, CookError> {
    let mut drivers = Vec::new();
    for n in doc.nodes() {
        let i = n.index();
        let node = order.new_index[i];
        if let Some(ext) = n.extension_value(EXTENSION) {
            drivers.push(
                parse(ext, node, &order.new_index)
                    .map_err(|why| CookError(format!("{EXTENSION} node {i}: {why}")))?,
            );
        }
        let extra = json.and_then(|j| j["nodes"][i]["extras"].get("ogTwist"));
        if let Some(t) = extra {
            let what = || format!("node {i} '{}' extras.ogTwist", n.name().unwrap_or(""));
            if node == NONE {
                return Err(CookError(format!(
                    "{}: the node is not part of the skeleton",
                    what()
                )));
            }
            if drivers.iter().any(|d| d.node == node) {
                return Err(CookError(format!(
                    "{}: the node already has a driver",
                    what()
                )));
            }
            let row = twist(t, node, doc, &order.new_index)
                .map_err(|why| CookError(format!("{}: {why}", what())))?;
            let parent = |n: u32| order.rows[n as usize].parent;
            if og_anim::twist_frame(parent, row.node, row.source).is_none() {
                return Err(CookError(format!(
                    "{}: the source must be an ancestor of the node or hang below its parent",
                    what()
                )));
            }
            drivers.push(row);
        }
    }
    if drivers.is_empty() {
        return Ok(drivers);
    }

    // Separate local rotation i and world transform count+i. Only aim needs
    // world transforms; a local copy from a child is not in itself a cycle.
    let count = order.rows.len();
    let mut dependents = vec![Vec::new(); 2 * count];
    let mut pending = vec![0usize; 2 * count];
    let mut requires = |output: usize, input: usize| {
        dependents[input].push(output);
        pending[output] += 1;
    };
    for (i, row) in order.rows.iter().enumerate() {
        requires(count + i, i);
        if row.parent != NONE {
            requires(count + i, count + row.parent as usize);
        }
    }
    let mut by_node = vec![None; count];
    for c in &drivers {
        let i = c.node as usize;
        by_node[i] = Some(*c);
        if c.kind == AIM {
            requires(i, count + c.source as usize);
            let parent = order.rows[i].parent;
            if parent != NONE {
                requires(i, count + parent as usize);
            }
        } else if c.kind == TWIST {
            // Every local rotation between the source and its frame.
            let parent = |n: u32| order.rows[n as usize].parent;
            let frame = og_anim::twist_frame(parent, c.node, c.source).expect("checked twist");
            let mut n = c.source;
            while n != frame && n != NONE {
                requires(i, n as usize);
                n = parent(n);
            }
        } else {
            requires(i, c.source as usize);
        }
    }
    let mut ready: Vec<_> = (0..pending.len()).filter(|&i| pending[i] == 0).collect();
    let mut sorted = Vec::with_capacity(drivers.len());
    while let Some(i) = ready.pop() {
        if i < count
            && let Some(c) = by_node[i]
        {
            sorted.push(c);
        }
        for &j in &dependents[i] {
            pending[j] -= 1;
            if pending[j] == 0 {
                ready.push(j);
            }
        }
    }
    if sorted.len() != drivers.len() {
        return Err(CookError(format!("{EXTENSION}: circular dependency")));
    }
    Ok(sorted)
}

/// Every mesh's `extras.ogPoseDrivers`: `[{target, joint, rotation, cone}]`,
/// `target` one of the mesh's `extras.targetNames`, `joint` a node name,
/// `rotation` the joint's local rotation relative to its rest (`[x, y, z,
/// w]`, the rest's inverse times the posed rotation) at which the target
/// is fully on, `cone` the angle from it in radians (0 to pi) at which the
/// target is off.
pub(super) fn pose_drivers(
    doc: &gltf::Document,
    json: Option<&Value>,
    indices: &[u32],
) -> Result<Vec<PoseDriverRow>, CookError> {
    let mut rows = Vec::new();
    for m in doc.meshes() {
        let extras = json.map(|j| &j["meshes"][m.index()]["extras"]);
        let Some(list) = extras.and_then(|e| e.get("ogPoseDrivers")) else {
            continue;
        };
        let what = |k: usize| {
            format!(
                "mesh '{}' extras.ogPoseDrivers[{k}]",
                m.name().unwrap_or("")
            )
        };
        let list = list
            .as_array()
            .ok_or_else(|| CookError(format!("{}: expected an array", what(0))))?;
        let names = extras.and_then(|e| e["targetNames"].as_array());
        for (k, d) in list.iter().enumerate() {
            let fail = |why: String| CookError(format!("{}: {why}", what(k)));
            let target = d["target"]
                .as_str()
                .ok_or_else(|| fail("target must be a morph target name".into()))?;
            let target = names
                .and_then(|n| n.iter().position(|n| n.as_str() == Some(target)))
                .ok_or_else(|| fail(format!("the mesh's extras.targetNames has no '{target}'")))?;
            if target >= og_anim::BLENDSHAPES {
                return Err(fail(format!(
                    "target {target} is past the {} weights a mesh's morph targets have",
                    og_anim::BLENDSHAPES
                )));
            }
            let joint = d["joint"]
                .as_str()
                .ok_or_else(|| fail("joint must be the name of a node".into()))?;
            let mut named = doc.nodes().filter(|n| n.name() == Some(joint));
            let node = match (named.next(), named.next()) {
                (Some(n), None) if indices[n.index()] != NONE => indices[n.index()],
                (Some(_), None) => {
                    return Err(fail(format!("'{joint}' is not part of the skeleton")));
                }
                (None, _) => return Err(fail(format!("no node is named '{joint}'"))),
                (Some(_), Some(_)) => return Err(fail(format!("two nodes are named '{joint}'"))),
            };
            let q: Vec<f32> = d["rotation"]
                .as_array()
                .filter(|a| a.len() == 4)
                .and_then(|a| a.iter().map(|v| v.as_f64().map(|v| v as f32)).collect())
                .ok_or_else(|| fail("rotation must be a quaternion [x, y, z, w]".into()))?;
            let length = q.iter().map(|v| v * v).sum::<f32>().sqrt();
            if (length - 1.0).abs() > 1e-3 {
                return Err(fail(format!(
                    "rotation is not a unit quaternion (length {length})"
                )));
            }
            let cone = d["cone"]
                .as_f64()
                .filter(|c| *c > 0.0 && *c <= std::f64::consts::PI)
                .ok_or_else(|| {
                    fail("cone must be an angle in radians, above 0 and at most pi".into())
                })? as f32;
            rows.push(PoseDriverRow {
                mesh: m.index() as u32,
                target: target as u32,
                node,
                x: q[0] / length,
                y: q[1] / length,
                z: q[2] / length,
                w: q[3] / length,
                cone,
            });
        }
    }
    Ok(rows)
}
