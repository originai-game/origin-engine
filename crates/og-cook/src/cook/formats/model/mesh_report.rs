//! A model file's mesh defects as one cook warning: the `issues` of `og
//! inspect model` ([`super::issues`]), counted where the model is cooked,
//! so a broken file says so to whoever uses it and not only to whoever
//! inspects it. Facts only: the cook goes on, and the game decides.
//!
//! The warning is for what no intent explains ([`DEFECTS`]): an edge
//! three faces share, a triangle facing against its neighbours, one with
//! no area, one given twice. Open edges and floating pieces are meant as
//! often as not (a leaf card, a cloak, a rivet), so alone they are no
//! warning; with a defect, the line counts them too. The cook asks only of
//! glTF files in the project (`diagnose_models`): a mesh a generator made has
//! no file to inspect or repair.
//!
//! Entry: [`report`].

use og_shape::mesh::Solid;
use og_shape_tools::{Import, Measure, apply_transform, join_owned, measure};
use serde_json::{Value, json};

use super::GltfSource;
use super::issues::{issues, totals};

/// The issues that are defects whatever the model is meant to be.
const DEFECTS: [&str; 4] = [
    "nonManifoldEdges",
    "flippedTriangles",
    "degenerateTriangles",
    "duplicateTriangles",
];

/// The mesh warning of the glTF at `file` (its path from the project's
/// root), read from its bytes as the model tools read it: `None` for a mesh
/// with none of [`DEFECTS`].
pub(crate) fn report(
    bytes: &[u8],
    gltf: &GltfSource,
    file: &str,
) -> Result<Option<String>, String> {
    // Every external file was read when the source was parsed.
    let resolve = |uri: &str| {
        gltf.external
            .iter()
            .find(|(path, _)| path == uri)
            .map(|(_, bytes)| bytes.to_vec())
            .ok_or_else(|| format!("{uri}: not among the model's files"))
    };
    let mut imported =
        og_interop::import(bytes, &Import::default(), &resolve).map_err(|e| e.to_string())?;
    let skinned = imported.parts.iter().any(|p| p.solid.skin.is_some());
    let mut parts = Vec::new();
    for p in &mut imported.parts {
        // A skinned part as it is: its bones place it, in its bind pose.
        let m = if p.solid.skin.is_some() {
            measures(&mut p.solid)?
        } else {
            measures(&mut apply_transform(p).map_err(|e| e.to_string())?)?
        };
        parts.push(json!({ "measures": m }));
    }
    // A skinned file cannot be joined: each part speaks for itself.
    let whole = if skinned || imported.parts.is_empty() {
        Value::Null
    } else {
        measures(&mut join_owned(&mut imported.parts).map_err(|e| e.to_string())?)?
    };
    let found = issues(&totals(&json!({ "parts": parts, "whole": whole })), None);
    Ok(line(&found, file))
}

/// Only topology enters `issues::totals`. The placed or skinned solid is
/// no longer needed here. Do not rasterise a UV coverage image for it.
/// The original parts still carry their UVs when being placed and joined.
fn measures(s: &mut Solid) -> Result<Value, String> {
    s.uvs = None;
    serde_json::from_str(&measure(s, &Measure::default()).to_json()).map_err(|e| e.to_string())
}

/// The warning for a model's `issues` when one of [`DEFECTS`] is among
/// them: each count under the name `og inspect model` gives it, then the
/// command that lists them with the option that fixes each.
fn line(found: &[Value], file: &str) -> Option<String> {
    if !found
        .iter()
        .any(|i| DEFECTS.iter().any(|d| i["issue"] == *d))
    {
        return None;
    }
    let counts: Vec<String> = found
        .iter()
        .map(|i| {
            format!(
                "{} {}",
                i["count"].as_u64().unwrap_or(0),
                i["issue"].as_str().unwrap_or("issue")
            )
        })
        .collect();
    Some(format!(
        "warning: mesh: {}; og inspect model {file} lists each under `issues` with the command that fixes it",
        counts.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_warnings_match_inspection_on_overlapping_uvs() {
        let mut s = Solid::default();
        s.positions.resize(3, Default::default());
        s.positions[1].x = 1.;
        s.positions[2].y = 1.;
        s.push_triangle([0, 1, 2], 0, &[]);
        s.push_triangle([0, 1, 2], 0, &[]);
        s.uvs = Some(vec![Default::default(); 2]);
        for uv in s.uvs.as_mut().unwrap() {
            uv[1].x = 0.25;
            uv[2].y = 0.25;
        }
        let full: Value =
            serde_json::from_str(&measure(&s, &Measure::default()).to_json()).unwrap();
        let topology = measures(&mut s).unwrap();
        let counts = |m: Value| totals(&json!({"parts":[{"measures":m}]}));
        let expected = counts(full);
        assert_eq!(expected["duplicate_triangles"], 1);
        assert_eq!(counts(topology), expected);
    }

    #[test]
    fn a_models_defects_are_one_warning_that_names_the_command_listing_their_fixes() {
        assert_eq!(line(&[], "assets/props/crate.glb"), None);
        // A tree of leaf cards: open and in pieces, as it is meant to be.
        let cards = [
            json!({"issue": "openEdges", "count": 242228, "next": "og process mesh"}),
            json!({"issue": "floatingPieces", "count": 107, "next": "og process mesh"}),
        ];
        assert_eq!(line(&cards, "assets/models/island-oak.glb"), None);
        let found = [
            json!({"issue": "openEdges", "count": 1554, "next": "og process mesh"}),
            json!({"issue": "duplicateTriangles", "count": 4, "next": "og process repair"}),
        ];
        assert_eq!(
            line(&found, "assets/characters/knight.glb").as_deref(),
            Some(
                "warning: mesh: 1554 openEdges, 4 duplicateTriangles; og inspect model assets/characters/knight.glb lists each under `issues` with the command that fixes it"
            )
        );
    }
}
