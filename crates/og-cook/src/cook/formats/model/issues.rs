//! Every problem a model's measures show, in one list, each with the
//! option that addresses it, so one pass fixes them all. A problem is a
//! fact against a rule the mesh format or the game's look states: an open
//! or non-manifold edge, a triangle facing against its neighbours, a
//! degenerate or repeated triangle, a floating piece, a budget the look
//! states and the model is past. Nothing here judges taste: a colour's
//! distance from the palette is a fact in `look`, never an issue.
//!
//! Entry: [`issues`], over [`totals`] of a measure report.

use serde_json::{Value, json};

/// The issues of a mesh's measures (`og_shape_tools::MeshMeasures` as
/// JSON) and its look facts (`look` of `og inspect model`, if any). Each
/// is `{issue, count?, ratio?, next}`; `next` is the option or command
/// that addresses it. An empty list is a model with none of them.
pub fn issues(measures: &Value, look: Option<&Value>) -> Vec<Value> {
    let mut out = Vec::new();
    let count = |k: &str| measures.get(k).and_then(Value::as_u64).unwrap_or(0);
    for (key, issue, next) in [
        (
            "boundary_edges",
            "openEdges",
            "og process mesh <input> --holes <rim edges> (or --weld <mm> where the cracks are seams)",
        ),
        (
            "non_manifold_edges",
            "nonManifoldEdges",
            "og process mesh <input> --non-manifold",
        ),
        (
            "pinched_vertices",
            "pinchedVertices",
            "og process mesh <input> --non-manifold (separate sheets touching at a point)",
        ),
        (
            "inconsistent_edges",
            "flippedTriangles",
            "og process repair <input> (it orients every piece)",
        ),
        (
            "degenerate_triangles",
            "degenerateTriangles",
            "og process repair <input>",
        ),
        (
            "duplicate_triangles",
            "duplicateTriangles",
            "og process repair <input>",
        ),
        (
            "floaters",
            "floatingPieces",
            "og process mesh <input> --floaters <share of the diagonal>",
        ),
    ] {
        let n = count(key);
        if n > 0 {
            out.push(json!({ "issue": issue, "count": n, "next": next }));
        }
    }
    let Some(look) = look else { return out };
    for (ratio, budget, issue, next) in [
        (
            "facesRatio",
            "propFaces",
            "overPropFaces",
            "og process mesh <input> --budget <the look's propFaces>",
        ),
        (
            "characterFacesRatio",
            "characterFaces",
            "overCharacterFaces",
            "og process mesh <input> --budget <the look's characterFaces>",
        ),
        (
            "coloursRatio",
            "maxColors",
            "overColours",
            "fewer materials or a texture with fewer colours",
        ),
    ] {
        if let Some(r) = look.get(ratio).and_then(Value::as_f64).filter(|r| *r > 1.0) {
            out.push(json!({
                "issue": issue,
                "ratio": r,
                "budget": look.get(budget),
                "next": next,
            }));
        }
    }
    out
}

/// Sum each part's defect counts. Parts that only touch are an assembly, not a
/// non-manifold edge, so the joined `whole` is used only without parts.
/// Open edges and floaters are the exception, counted on the `whole` when
/// there is one: an importer splits one mesh into a part per material, so
/// a part's rim along another material is no hole, and a part of rivets
/// floats only if no other part holds it.
pub fn totals(report: &Value) -> Value {
    let parts = report.get("parts").and_then(Value::as_array);
    if parts.is_none_or(|p| p.is_empty())
        && let Some(w) = report.get("whole").filter(|w| w.is_object())
    {
        return w.clone();
    }
    let keys = [
        "boundary_edges",
        "non_manifold_edges",
        "pinched_vertices",
        "inconsistent_edges",
        "degenerate_triangles",
        "duplicate_triangles",
        "floaters",
    ];
    let mut out = serde_json::Map::new();
    for p in parts.into_iter().flatten() {
        for key in keys {
            let n = p["measures"][key].as_u64().unwrap_or(0);
            let e = out.entry(key).or_insert(json!(0));
            *e = json!(e.as_u64().unwrap_or(0) + n);
        }
    }
    for key in ["boundary_edges", "floaters"] {
        if let Some(n) = report["whole"][key].as_u64() {
            out.insert(key.into(), json!(n));
        }
    }
    // Alternating materials around a vertex can split its fan in each
    // part even when the assembled surface has no pinch.
    if report["whole"]["pinched_vertices"] == 0 {
        out.insert("pinched_vertices".into(), json!(0));
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_contacts_between_parts_or_across_material_seams_are_not_defects() {
        let contacts = |part, whole| {
            issues(
                &totals(&json!({
                    "parts": [{"measures": {"pinched_vertices": part}}, {"measures": {"pinched_vertices": 0}}],
                    "whole": {"pinched_vertices": whole}
                })),
                None,
            )
        };
        assert!(contacts(0, 1).is_empty());
        assert!(contacts(1, 0).is_empty());
        let issues = contacts(1, 1);
        assert_eq!(issues[0]["issue"], "pinchedVertices");
        assert_eq!(issues[0]["count"], 1);
    }

    #[test]
    fn a_mesh_split_by_material_reports_the_whole_models_holes_and_floaters() {
        // Two material slices of one closed chest: each is open along the
        // other and in several pieces, the whole is neither.
        let slice = |open: u64, loose: u64, crossed: u64| json!({"measures": {"boundary_edges": open, "floaters": loose, "non_manifold_edges": crossed}});
        let report = json!({
            "parts": [slice(1040, 112, 2), slice(1044, 183, 1)],
            "whole": {"boundary_edges": 0, "floaters": 0, "non_manifold_edges": 40},
        });
        let t = totals(&report);
        assert_eq!(t["boundary_edges"], 0);
        assert_eq!(t["floaters"], 0);
        // Parts that touch are an assembly: still each part's own count.
        assert_eq!(t["non_manifold_edges"], 3);
        assert!(
            issues(&t, None)
                .iter()
                .all(|i| i["issue"] == "nonManifoldEdges")
        );

        // A skinned file has no whole: each part speaks for itself.
        let skinned = json!({"parts": [slice(6, 1, 0), slice(0, 2, 0)], "whole": null});
        let t = totals(&skinned);
        assert_eq!(
            (t["boundary_edges"].as_u64(), t["floaters"].as_u64()),
            (Some(6), Some(3))
        );
    }
}
