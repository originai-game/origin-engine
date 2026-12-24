//! `OG_coats`: the hair a generated model grows, on nodes of its own.
use super::{CoatRow, CookError, GltfSource, NONE, plain};
use serde::{Deserialize, Serialize};

pub(crate) const EXTENSION: &str = "OG_coats";

/// The extension as the document carries it; nodes and materials are its own.
#[derive(Default, Deserialize, Serialize)]
pub(crate) struct Coats {
    pub coats: Vec<Coat>,
    /// The accessor of all their numbers, laid out as [`CoatRow`] tells.
    pub data: usize,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Coat {
    pub node: usize,
    pub material: u32,
    pub first: u32,
    pub vertices: u32,
    pub triangles: u32,
    pub curves: u32,
    pub segments: u32,
    pub capsules: u32,
    pub strands: u32,
    pub seed: u32,
    pub length: f32,
    pub width: f32,
    pub clump: f32,
}

pub(super) fn read(
    src: &GltfSource,
    indices: &[u32],
) -> Result<(Vec<CoatRow>, Vec<f32>), CookError> {
    let Some(v) = src.doc.extension_value(EXTENSION) else {
        return Ok(Default::default());
    };
    let bad = |why: String| CookError(format!("{EXTENSION}: {why}"));
    let table: Coats = serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?;
    let (data, _) = plain::read_accessor(&src.json, &src.buffers, table.data).map_err(bad)?;
    let rows = table.coats.into_iter().map(|c| {
        let node = indices.get(c.node).copied().filter(|n| *n != NONE);
        Ok(CoatRow {
            node: node.ok_or_else(|| bad(format!("there is no node {}", c.node)))?,
            material: c.material,
            first: c.first,
            vertices: c.vertices,
            triangles: c.triangles,
            curves: c.curves,
            segments: c.segments,
            capsules: c.capsules,
            strands: c.strands,
            seed: c.seed,
            length: c.length,
            width: c.width,
            clump: c.clump,
        })
    });
    Ok((rows.collect::<Result<_, CookError>>()?, data))
}
