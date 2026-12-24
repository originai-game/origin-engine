//! `OG_pose_shapes`: a generated model's table of the bones that lift with
//! their child and the morph targets sampled over its joints' poses.
use super::{CookError, FollowRow, JointShapesRow};
use og_bundle::format::joint_shapes;
use serde::{Deserialize, Serialize};

pub(crate) const EXTENSION: &str = "OG_pose_shapes";

/// The extension as the document carries it; nodes and meshes are its own.
#[derive(Default, Deserialize, Serialize)]
pub(crate) struct PoseShapes {
    pub follows: Vec<Follow>,
    pub joints: Vec<Joint>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Follow {
    pub node: usize,
    pub source: usize,
    pub share: f32,
    pub rest: [f32; 3],
    pub up: [f32; 3],
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Joint {
    pub node: usize,
    pub mesh: u32,
    pub first: u32,
    /// The hinge's axis where `angles` has samples, else the bone's rest
    /// direction.
    pub way: [f32; 3],
    #[serde(default)]
    pub angles: Vec<f32>,
    #[serde(default)]
    pub directions: Vec<[f32; 3]>,
}

#[derive(Default)]
pub(super) struct Rows {
    pub follows: Vec<FollowRow>,
    pub joints: Vec<JointShapesRow>,
    pub samples: Vec<[f32; 3]>,
}

pub(super) fn read(doc: &gltf::Document, indices: &[u32]) -> Result<Rows, CookError> {
    let Some(v) = doc.extension_value(EXTENSION) else {
        return Ok(Rows::default());
    };
    let bad = |why: String| CookError(format!("{EXTENSION}: {why}"));
    let table: PoseShapes = serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?;
    let node = |i: usize| {
        let at = indices.get(i).copied();
        at.ok_or_else(|| bad(format!("there is no node {i}")))
    };
    let mut rows = Rows::default();
    for f in table.follows {
        rows.follows.push(FollowRow {
            node: node(f.node)?,
            source: node(f.source)?,
            share: f.share,
            x: f.rest[0],
            y: f.rest[1],
            z: f.rest[2],
            up_x: f.up[0],
            up_y: f.up[1],
            up_z: f.up[2],
        });
    }
    for j in table.joints {
        let first = rows.samples.len() as u32;
        let kind = if j.angles.is_empty() {
            rows.samples.extend(j.directions);
            joint_shapes::DIRECTIONS
        } else {
            rows.samples.extend(j.angles.iter().map(|a| [*a, 0.0, 0.0]));
            joint_shapes::ANGLES
        };
        rows.joints.push(JointShapesRow {
            node: node(j.node)?,
            mesh: j.mesh,
            kind,
            x: j.way[0],
            y: j.way[1],
            z: j.way[2],
            target_first: j.first,
            sample_first: first,
            sample_count: rows.samples.len() as u32 - first,
        });
    }
    Ok(rows)
}
