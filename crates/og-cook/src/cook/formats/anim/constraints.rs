//! VRMC_node_constraint 1.0: remap glTF indices and schedule the drivers once.

use super::{CookError, NONE, NodeConstraintRow, model, node_constraint::*};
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

pub(super) fn read(
    doc: &gltf::Document,
    order: &model::NodeOrder,
) -> Result<Vec<NodeConstraintRow>, CookError> {
    let mut drivers = Vec::new();
    for n in doc.nodes() {
        if let Some(ext) = n.extension_value(EXTENSION) {
            let i = n.index();
            drivers.push(
                parse(ext, order.new_index[i], &order.new_index)
                    .map_err(|why| CookError(format!("{EXTENSION} node {i}: {why}")))?,
            );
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
