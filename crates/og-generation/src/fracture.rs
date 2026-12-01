use og_api::wire;
use og_core::glam::{DVec3, Vec3};
use og_core::rng::Rng;

pub fn og_procgen_fracture(desc: Option<&[u8]>) -> Result<wire::FractureResult, String> {
    use og_shape::boolean::fracture::{bounds, seeds, voronoi};
    use og_shape::generators::Mesh;
    let d: wire::FractureDesc = wire::decode(desc, "desc")?;
    if d.positions.len() < 9 || !d.positions.len().is_multiple_of(3) {
        return Err("desc.positions must hold at least 3 vertices (x y z floats)".into());
    }
    if d.indices.len() < 3 || !d.indices.len().is_multiple_of(3) {
        return Err("desc.indices must hold at least one triangle (multiple of 3)".into());
    }
    if d.positions.iter().any(|x| !x.is_finite()) {
        return Err("desc.positions contains a non-finite coordinate".into());
    }
    let vert_count = d.positions.len() / 3;
    if d.indices.iter().any(|&i| i as usize >= vert_count) {
        return Err("desc.indices contains an out-of-range vertex index".into());
    }
    if !d.sites.is_empty() && !(2..=128).contains(&d.sites.len()) {
        return Err("desc.sites needs 2..128 cell centres".into());
    }
    let chunks = if d.sites.is_empty() {
        d.chunks.clamp(2, 128) as usize
    } else {
        d.sites.len()
    };
    let metric = DVec3::new(
        f64::from(d.metric.x).abs().max(1e-4),
        f64::from(d.metric.y).abs().max(1e-4),
        f64::from(d.metric.z).abs().max(1e-4),
    );
    let uv_scale = if d.uv_scale.is_finite() {
        f64::from(d.uv_scale).max(1e-3)
    } else {
        1.0
    };
    let positions: Vec<[f32; 3]> = d.positions.as_chunks::<3>().0.to_vec();
    let mesh = Mesh {
        normals: vec![[0.0, 1.0, 0.0]; positions.len()],
        uvs: vec![[0.0, 0.0]; positions.len()],
        colors: Vec::new(),
        tangents: Vec::new(),
        positions,
        indices: d.indices,
    };
    let (lo, hi) = bounds(&mesh);
    let extent = hi - lo;
    let diag = extent.length().max(1e-4);
    let mut rng = Rng::new(d.seed);
    let impact = d
        .impact
        .map(|v| DVec3::new(f64::from(v.x), f64::from(v.y), f64::from(v.z)));
    let impact_r = if d.impact_radius.is_finite() && d.impact_radius > 0.0 {
        f64::from(d.impact_radius)
    } else {
        diag * 0.5
    };
    let seeds = if d.sites.is_empty() {
        seeds(
            &mesh,
            chunks as u32,
            &mut rng,
            None,
            impact.map(|p| (p, impact_r)),
        )
    } else {
        d.sites.iter().map(|p| p.as_dvec3()).collect()
    };
    if seeds.len() < 2 {
        return Err(
            "fewer than 2 seeds fell inside the model: is it closed and facing out?".into(),
        );
    }
    let material = vec![0u32; mesh.triangle_count()];
    let out = voronoi(&mesh, &material, &seeds, metric, uv_scale)?;
    let pieces = out
        .pieces
        .into_iter()
        .map(|p| {
            let mut pos = Vec::with_capacity(p.mesh.positions.len() * 3);
            for v in &p.mesh.positions {
                pos.extend_from_slice(v);
            }
            let mut nrm = Vec::with_capacity(p.mesh.normals.len() * 3);
            for v in &p.mesh.normals {
                nrm.extend_from_slice(v);
            }
            let mut uvs = Vec::with_capacity(p.mesh.uvs.len() * 2);
            for v in &p.mesh.uvs {
                uvs.extend_from_slice(v);
            }
            wire::FracturePiece {
                cell: p.cell,
                positions: pos,
                normals: nrm,
                uvs,
                indices: p.mesh.indices,
                volume: p.volume as f32,
                centroid: Vec3::new(
                    p.centroid.x as f32,
                    p.centroid.y as f32,
                    p.centroid.z as f32,
                ),
            }
        })
        .collect();
    let bonds = out
        .bonds
        .into_iter()
        .map(|b| wire::FractureBond {
            a: b.a,
            b: b.b,
            centroid: Vec3::new(
                b.centroid.x as f32,
                b.centroid.y as f32,
                b.centroid.z as f32,
            ),
            normal: Vec3::new(b.normal.x as f32, b.normal.y as f32, b.normal.z as f32),
            area: b.area as f32,
        })
        .collect();
    Ok(wire::FractureResult { pieces, bonds })
}
