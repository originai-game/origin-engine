//! Unified canonical [`ShapeIr`] for `og-shape` v2 (`m` + `+Y-up` + `+Z-front`),
//! carrying semantic [`PartId`]s, named anchors, material slots, declarative
//! constraints, and deduplicated non-zero `texture_bytes` accounting.

use crate::mesh::Solid;
use crate::model::constraints::SpatialConstraint;
use crate::model::part_id::{COORD_UNIT, FRONT_AXIS, PartId, UP_AXIS};
use crate::tools::Material;
use glam::DVec3;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

/// One named semantic anchor authored on a [`ShapePart`] (e.g. `"door"`, `"seat"`, `"socket"`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeAnchor {
    /// Anchor name.
    pub name: String,
    /// Anchor position in canonical metres (`+Y-up`, `+Z-front`).
    pub position: DVec3,
    /// Outward or forward unit direction.
    pub direction: DVec3,
}

/// One semantic part in a [`ShapeIr`].
#[derive(Clone, Debug, PartialEq)]
pub struct ShapePart {
    /// Stable semantic identifier.
    pub id: PartId,
    /// Geometry solid.
    pub solid: Solid,
    /// Assigned material (including any embedded texture maps).
    pub material: Material,
    /// Named semantic anchors attached to this part.
    pub anchors: Vec<ShapeAnchor>,
}

/// Unified procedural shape IR produced by all `og-shape` v2 generators and
/// models in canonical `m` + `+Y-up` + `+Z-front` coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeIr {
    /// Model or asset name.
    pub name: String,
    /// Coordinate unit (always [`COORD_UNIT`] = `"m"`).
    pub unit: &'static str,
    /// Up axis (always [`UP_AXIS`] = `[0, 1, 0]`).
    pub up_axis: [f64; 3],
    /// Front axis (always [`FRONT_AXIS`] = `[0, 0, 1]`).
    pub front_axis: [f64; 3],
    /// Ordered semantic parts.
    pub parts: Vec<ShapePart>,
    /// Declarative spatial constraints between parts.
    pub constraints: Vec<SpatialConstraint>,
}

impl ShapeIr {
    /// Creates an empty canonical [`ShapeIr`] (`m`, `+Y-up`, `+Z-front`).
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            unit: COORD_UNIT,
            up_axis: UP_AXIS,
            front_axis: FRONT_AXIS,
            parts: Vec::new(),
            constraints: Vec::new(),
        }
    }

    /// Appends a semantic part to the IR.
    pub fn push_part(&mut self, part: ShapePart) {
        self.parts.push(part);
    }

    /// Computes exact deduplicated encoded texture bytes across every part's
    /// material maps (base-colour, metallic-roughness, normal, emissive, AO).
    pub fn texture_bytes(&self) -> u64 {
        dedup_material_texture_bytes(self.parts.iter().map(|p| &p.material))
    }

    /// Total triangle count across all parts.
    pub fn triangle_count(&self) -> usize {
        self.parts.iter().map(|p| p.solid.triangles.len()).sum()
    }
}

/// Sums unique embedded texture payload sizes across an iterator of [`Material`]s
/// using deterministic SHA-256 content deduplication.
pub fn dedup_material_texture_bytes<'a>(materials: impl IntoIterator<Item = &'a Material>) -> u64 {
    let mut seen: BTreeSet<[u8; 32]> = BTreeSet::new();
    let mut total = 0u64;
    for mat in materials {
        for (_, tex) in mat.maps() {
            if tex.bytes.is_empty() {
                continue;
            }
            let digest: [u8; 32] = Sha256::digest(&tex.bytes).into();
            if seen.insert(digest) {
                total = total.saturating_add(tex.bytes.len() as u64);
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::constraints::{
        ConstraintError, ConstraintGraph, PartState, SpatialConstraint,
    };
    use crate::model::part_id::{AnchorRef, FaceKind, PartBounds3};
    use crate::model::sdf_blend::{SdfNode, SdfPrimitive, extract_sdf_blend};
    use crate::tools::Texture;
    use std::collections::BTreeMap;

    #[test]
    fn unified_coords_constraints_sdf_blend_and_texture_bytes() {
        // 1. Canonical coordinate contract: m + +Y-up + +Z-front.
        let mut ir = ShapeIr::new("table_and_blend");
        assert_eq!(ir.unit, "m");
        assert_eq!(ir.up_axis, [0.0, 1.0, 0.0]);
        assert_eq!(ir.front_axis, [0.0, 0.0, 1.0]);

        // 2. Declarative SpatialConstraint graph recomputes dependent parts on param change.
        let leg = PartId::new("leg");
        let top = PartId::new("top");
        let lamp = PartId::new("lamp");
        let mut graph = ConstraintGraph::new();
        graph.push(SpatialConstraint::Snap {
            target: top.clone(),
            target_anchor: AnchorRef::PartFace {
                part: top.clone(),
                face: FaceKind::NegY,
                u: 0.5,
                v: 0.5,
            },
            source_anchor: AnchorRef::PartFace {
                part: leg.clone(),
                face: FaceKind::PosY,
                u: 0.5,
                v: 0.5,
            },
            offset: DVec3::ZERO,
        });
        graph.push(SpatialConstraint::Attach {
            child: lamp.clone(),
            parent: top.clone(),
            parent_anchor: AnchorRef::PartFace {
                part: top.clone(),
                face: FaceKind::PosY,
                u: 0.5,
                v: 0.5,
            },
            child_anchor: AnchorRef::PartFace {
                part: lamp.clone(),
                face: FaceKind::NegY,
                u: 0.5,
                v: 0.5,
            },
            offset: DVec3::ZERO,
        });

        let mut parts = BTreeMap::new();
        parts.insert(
            leg.clone(),
            PartState::new(
                leg.clone(),
                PartBounds3::new(DVec3::new(-0.2, 0.0, -0.2), DVec3::new(0.2, 0.75, 0.2)),
            ),
        );
        parts.insert(
            top.clone(),
            PartState::new(
                top.clone(),
                PartBounds3::new(DVec3::new(-0.5, 0.0, -0.5), DVec3::new(0.5, 0.05, 0.5)),
            ),
        );
        parts.insert(
            lamp.clone(),
            PartState::new(
                lamp.clone(),
                PartBounds3::new(DVec3::new(-0.1, 0.0, -0.1), DVec3::new(0.1, 0.3, 0.1)),
            ),
        );
        graph.solve(&mut parts).expect("solve constraint DAG");
        assert!((parts[&top].world_bounds().min.y - 0.75).abs() < 1e-9);
        assert!((parts[&lamp].world_bounds().min.y - 0.80).abs() < 1e-9);

        // Increase leg height parameter from 0.75 m -> 1.10 m and re-solve.
        parts.get_mut(&leg).unwrap().local_bounds.max.y = 1.10;
        graph
            .solve(&mut parts)
            .expect("re-solve after param change");
        assert!((parts[&top].world_bounds().min.y - 1.10).abs() < 1e-9);
        assert!((parts[&lamp].world_bounds().min.y - 1.15).abs() < 1e-9);

        // Cycle detection.
        let mut cyclic = ConstraintGraph::new();
        cyclic.push(SpatialConstraint::Snap {
            target: leg.clone(),
            target_anchor: AnchorRef::PartFace {
                part: leg.clone(),
                face: FaceKind::NegY,
                u: 0.5,
                v: 0.5,
            },
            source_anchor: AnchorRef::PartFace {
                part: top.clone(),
                face: FaceKind::PosY,
                u: 0.5,
                v: 0.5,
            },
            offset: DVec3::ZERO,
        });
        cyclic.push(SpatialConstraint::Snap {
            target: top.clone(),
            target_anchor: AnchorRef::PartFace {
                part: top.clone(),
                face: FaceKind::NegY,
                u: 0.5,
                v: 0.5,
            },
            source_anchor: AnchorRef::PartFace {
                part: leg.clone(),
                face: FaceKind::PosY,
                u: 0.5,
                v: 0.5,
            },
            offset: DVec3::ZERO,
        });
        assert!(matches!(
            cyclic.solve(&mut parts),
            Err(ConstraintError::Cycle(_))
        ));

        // 3. SdfBlend smooth union extracts a closed manifold Solid.
        let blended = SdfNode::smooth_union(
            SdfNode::Primitive(SdfPrimitive::Sphere {
                center: DVec3::new(-0.25, 0.0, 0.0),
                radius: 0.4,
            }),
            SdfNode::Primitive(SdfPrimitive::Sphere {
                center: DVec3::new(0.25, 0.0, 0.0),
                radius: 0.4,
            }),
            0.15,
        );
        let solid = extract_sdf_blend(
            &blended,
            PartBounds3::new(DVec3::new(-0.8, -0.5, -0.5), DVec3::new(0.8, 0.5, 0.5)),
            0.12,
        )
        .expect("extract SdfBlend");
        let measures = solid.measure();
        assert!(measures.triangles > 20);
        assert!(
            measures.closed,
            "Kuhn tetrahedral SdfBlend surface must be closed/watertight"
        );

        // 4. Non-zero deduplicated textureBytes accounting.
        let tex_bytes = vec![0x89, 0x50, 0x4E, 0x47, 1, 2, 3, 4, 5, 6, 7, 8];
        let mat = Material {
            name: "painted".into(),
            map: Some(Texture {
                name: "albedo.png".into(),
                mime: "image/png".into(),
                bytes: tex_bytes.clone(),
            }),
            ..Default::default()
        };
        ir.push_part(ShapePart {
            id: PartId::new("blob_a"),
            solid: solid.clone(),
            material: mat.clone(),
            anchors: Vec::new(),
        });
        ir.push_part(ShapePart {
            id: PartId::new("blob_b"),
            solid,
            material: mat,
            anchors: Vec::new(),
        });
        assert_eq!(
            ir.texture_bytes(),
            tex_bytes.len() as u64,
            "identical texture maps across parts must report non-zero deduplicated textureBytes"
        );
    }
}
