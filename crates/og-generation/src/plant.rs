use og_api::wire;
use og_core::glam::DVec3;

fn flatten_plant_part(mesh: &og_shape::generators::Mesh, wind: &[[f32; 8]]) -> wire::PlantMeshPart {
    let mut positions = Vec::with_capacity(mesh.positions.len() * 3);
    for p in &mesh.positions {
        positions.extend_from_slice(p);
    }
    let mut normals = Vec::with_capacity(mesh.normals.len() * 3);
    for n in &mesh.normals {
        normals.extend_from_slice(n);
    }
    let mut uvs = Vec::with_capacity(mesh.uvs.len() * 2);
    for uv in &mesh.uvs {
        uvs.extend_from_slice(uv);
    }
    let mut colors = Vec::with_capacity(mesh.colors.len() * 4);
    for c in &mesh.colors {
        colors.extend_from_slice(c);
    }
    let mut wind_pivot = Vec::with_capacity(wind.len() * 4);
    let mut wind_leaf = Vec::with_capacity(wind.len() * 4);
    for w in wind {
        wind_pivot.extend_from_slice(&w[0..4]);
        wind_leaf.extend_from_slice(&w[4..8]);
    }
    wire::PlantMeshPart {
        positions,
        normals,
        uvs,
        colors,
        indices: mesh.indices.clone(),
        wind_pivot,
        wind_leaf,
    }
}

fn foliage_mesh(
    desc: Option<wire::BufferGeometryDesc>,
) -> Result<Option<og_shape::generators::Mesh>, String> {
    desc.map(|d| {
        let m = og_render_data::geometry::buffer_geometry(
            &og_render_data::geometry::BufferAttributes {
                positions: &d.positions,
                normals: d.normals.as_deref(),
                uvs: d.uvs.as_deref(),
                colors: d.colors.as_deref(),
                tangents: d.tangents.as_deref(),
                indices: d.indices.as_deref(),
                crease: d.crease,
            },
        )?;
        if m.indices.is_empty() {
            return Err("foliage mesh needs at least one triangle".into());
        }
        Ok(og_shape::generators::Mesh {
            positions: m.vertices.iter().map(|v| v.position).collect(),
            normals: m.vertices.iter().map(|v| v.normal).collect(),
            uvs: m.vertices.iter().map(|v| v.uv).collect(),
            colors: m.vertices.iter().map(|v| v.color).collect(),
            tangents: Vec::new(),
            indices: m.indices,
        })
    })
    .transpose()
}

pub fn og_procgen_plant(desc: Option<&[u8]>) -> Result<wire::PlantMeshResult, String> {
    use og_shape::generators::plant::{
        Branch, Flowers, Growth, LEVELS, LeafShape, Leaves, Level, Plant, plant,
    };
    let d: wire::PlantDesc = wire::decode(desc, "desc")?;
    let mut spec = Plant {
        seed: d.seed,
        path: d.path.iter().map(|p| p.as_dvec3()).collect(),
        branches: d
            .branches
            .into_iter()
            .map(|b| Branch {
                parent: b.parent,
                path: b.path.iter().map(|p| p.as_dvec3()).collect(),
                radii: b.radii.into_iter().map(f64::from).collect(),
                segments: b.segments,
            })
            .collect(),
        bounds: d.bounds.map(|b| [b.min.as_dvec3(), b.max.as_dvec3()]),
        leaf_mesh: foliage_mesh(d.leaf_mesh)?,
        flower_mesh: foliage_mesh(d.flower_mesh)?,
        growth: match d.growth {
            wire::PlantGrowth::Deciduous => Growth::Deciduous,
            wire::PlantGrowth::Evergreen => Growth::Evergreen,
        },
        levels: d.levels.min((LEVELS - 1) as u32),
        force_direction: DVec3::new(
            f64::from(d.force_direction.x),
            f64::from(d.force_direction.y),
            f64::from(d.force_direction.z),
        ),
        force_strength: f64::from(d.force_strength),
        leaves: d.leaves.map(|l| Leaves {
            shape: match l.shape {
                wire::PlantLeafShape::Blade => LeafShape::Blade,
                wire::PlantLeafShape::Card => LeafShape::Card,
                wire::PlantLeafShape::Cross => LeafShape::Cross,
                wire::PlantLeafShape::Needles => LeafShape::Needles,
                wire::PlantLeafShape::Tuft => LeafShape::Tuft,
            },
            count: l.count.min(256),
            start: f64::from(l.start).clamp(0.0, 1.0),
            end: f64::from(l.end).clamp(0.0, 1.0),
            angle: f64::from(l.angle).clamp(0.0, 175.0),
            facing: f64::from(l.facing).clamp(0.0, 1.0),
            rows: l.rows.min(16),
            size: f64::from(l.size).max(0.001),
            width: f64::from(l.width).clamp(0.05, 4.0),
            size_variance: f64::from(l.size_variance).clamp(0.0, 1.0),
            color: [l.color.r, l.color.g, l.color.b],
            color2: [l.color2.r, l.color2.g, l.color2.b],
            color_variation: l.color_variation.clamp(0.0, 1.0),
        }),
        flowers: d.flowers.map(|f| Flowers {
            share: f64::from(f.share).clamp(0.0, 1.0),
            count: f.count.min(64),
            petals: f.petals.clamp(3, 24),
            size: f64::from(f.size).max(0.001),
            width: f64::from(f.width).clamp(0.05, 4.0),
            cup: f64::from(f.cup).clamp(0.0, 85.0),
            color: [f.color.r, f.color.g, f.color.b],
            color2: [f.color2.r, f.color2.g, f.color2.b],
            center_color: [f.center_color.r, f.center_color.g, f.center_color.b],
        }),
        ..Plant::default()
    };
    for (i, l) in d.levels_spec.iter().take(LEVELS).enumerate() {
        spec.level[i] = Level {
            length: f64::from(l.length).max(0.0),
            radius: f64::from(l.radius).max(0.0),
            sections: l.sections.clamp(1, 32),
            segments: l.segments.clamp(3, 32),
            taper: f64::from(l.taper).clamp(0.0, 1.0),
            gnarliness: f64::from(l.gnarliness).clamp(0.0, 2.0),
            twist: f64::from(l.twist),
            children: l.children.min(64),
            angle: f64::from(l.angle).clamp(0.0, 175.0),
            start: f64::from(l.start).clamp(0.0, 1.0),
        };
    }
    let out = plant(&spec, 1.0)?;
    let leaves = |m: &og_shape::generators::PlantMesh| {
        (!m.leaves.positions.is_empty()).then(|| flatten_plant_part(&m.leaves, &m.leaf_wind))
    };
    let levels = og_shape::generators::plant_chain(&spec, 1.0, &out)?
        .iter()
        .map(|l| wire::PlantMeshLevel {
            wood: flatten_plant_part(&l.wood, &l.wood_wind),
            leaves: leaves(l),
        })
        .collect();
    Ok(wire::PlantMeshResult {
        wood: flatten_plant_part(&out.wood, &out.wood_wind),
        leaves: leaves(&out),
        branches: out.branches as u32,
        leaf_count: out.leaf_count as u32,
        flower_count: out.flower_count as u32,
        levels,
    })
}
