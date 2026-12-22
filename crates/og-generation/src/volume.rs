use crate::noise::fbm;
use og_api::wire;

pub fn og_procgen_terrain_volume(desc: Option<&[u8]>) -> Result<wire::TerrainVolumeResult, String> {
    use og_worldgen::volume::{self, Arch, Cave, Tunnel, Volume};
    use og_worldgen::{Field, Lattice, Region};
    let d: wire::TerrainVolumeDesc = wire::decode(desc, "desc")?;
    if d.columns < 2 || d.rows < 2 || d.columns > 4097 || d.rows > 4097 {
        return Err(format!(
            "columns x rows is {} x {}: each must be 2 to 4097",
            d.columns, d.rows
        ));
    }
    if !(d.size.x.is_finite() && d.size.x > 0.0 && d.size.y.is_finite() && d.size.y > 0.0) {
        return Err("desc.size components must be finite and > 0".into());
    }
    if d.heights.len() as u64 != u64::from(d.columns) * u64::from(d.rows)
        || d.heights.iter().any(|h| !h.is_finite())
    {
        return Err("desc.heights must contain columns × rows finite metre samples".into());
    }
    if !(d.step.is_finite() && (0.01..=100.0).contains(&d.step)) {
        return Err("desc.step must be 0.01 to 100 metres".into());
    }
    // The terrain's samples on a lattice whose index 0 is its -x, -z
    // corner: terrain-local metres are lattice metres minus half the size.
    let lattice = Lattice {
        spacing: [
            f64::from(d.size.x) / f64::from(d.columns - 1),
            f64::from(d.size.y) / f64::from(d.rows - 1),
        ],
    };
    let half = [f64::from(d.size.x) * 0.5, f64::from(d.size.y) * 0.5];
    let to_lattice = |p: &og_core::glam::Vec3| {
        [
            f64::from(p.x) + half[0],
            f64::from(p.y),
            f64::from(p.z) + half[1],
        ]
    };
    let region = Region {
        start: [0, 0],
        size: [d.columns, d.rows],
        halo: 0,
    };
    let heights = Field {
        region,
        data: d.heights,
    };
    let mut volumes = Vec::with_capacity(d.volumes.len());
    for (i, v) in d.volumes.iter().enumerate() {
        let finite = v.points.iter().all(|p| p.is_finite())
            && v.radius.iter().all(|r| r.is_finite())
            && v.min.is_finite()
            && v.max.is_finite()
            && v.height.is_finite()
            && v.threshold.is_finite()
            && v.blend.is_finite()
            && v.blend >= 0.0;
        if !finite {
            return Err(format!(
                "desc.volumes[{i}] has a non-finite or negative value"
            ));
        }
        if v.radius.iter().any(|r| *r <= 0.0) {
            return Err(format!("desc.volumes[{i}].radius must be above 0"));
        }
        volumes.push(match v.kind {
            wire::TerrainVolumeKind::Tunnel => {
                if v.points.is_empty() || v.radius.is_empty() {
                    return Err(format!(
                        "desc.volumes[{i}]: a tunnel needs at least one point and one radius"
                    ));
                }
                Volume::Tunnel(Tunnel {
                    points: v.points.iter().map(to_lattice).collect(),
                    radius: v.radius.clone(),
                    spline: v.spline,
                    blend: v.blend,
                })
            }
            wire::TerrainVolumeKind::Arch => {
                let ([from, to], [radius, ..]) = (v.points.as_slice(), v.radius.as_slice()) else {
                    return Err(format!(
                        "desc.volumes[{i}]: an arch needs exactly two points (its feet) and a radius"
                    ));
                };
                Volume::Arch(Arch {
                    from: to_lattice(from),
                    to: to_lattice(to),
                    height: v.height.max(0.0),
                    radius: *radius,
                    blend: v.blend,
                })
            }
            wire::TerrainVolumeKind::Cave => {
                if !(v.min.x < v.max.x && v.min.y < v.max.y && v.min.z < v.max.z) {
                    return Err(format!(
                        "desc.volumes[{i}]: a cave's min must be below its max on every axis"
                    ));
                }
                if !(v.noise.frequency.is_finite()
                    && v.noise.frequency > 0.0
                    && v.noise.lacunarity.is_finite()
                    && v.noise.gain.is_finite()
                    && v.noise.ping_pong.is_finite()
                    && (0.0..=1.0).contains(&v.noise.height_weight))
                {
                    return Err(format!(
                        "desc.volumes[{i}].noise needs a finite frequency above 0, lacunarity, gain and pingPong, and heightWeight 0 to 1"
                    ));
                }
                Volume::Cave(Cave {
                    min: to_lattice(&v.min),
                    max: to_lattice(&v.max),
                    fbm: fbm(&v.noise),
                    threshold: v.threshold,
                    blend: v.blend,
                })
            }
        });
    }
    let cells = (d.columns as usize - 1) * (d.rows as usize - 1);
    let Some(surface) = volume::carve(
        &lattice,
        &heights,
        &volumes,
        d.subdivide.clamp(1, 8),
        f64::from(d.step),
        region,
    )?
    else {
        return Ok(wire::TerrainVolumeResult {
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
            holes: vec![0; cells],
            cut: 0,
        });
    };
    // The surface's cells into the whole terrain's hole mask.
    let mut holes = vec![0u8; cells];
    let r = surface.holes.region;
    let mut cut = 0;
    for y in 0..r.rows() {
        for x in 0..r.columns() {
            if surface.holes.at(x, y) != 0 {
                let [c, row] = r.index(x, y);
                holes[row as usize * (d.columns as usize - 1) + c as usize] = 1;
                cut += 1;
            }
        }
    }
    let mut positions = Vec::with_capacity(surface.positions.len() * 3);
    for p in &surface.positions {
        positions.extend([
            (p[0] - half[0]) as f32,
            p[1] as f32,
            (p[2] - half[1]) as f32,
        ]);
    }
    Ok(wire::TerrainVolumeResult {
        positions,
        normals: surface.normals.into_iter().flatten().collect(),
        indices: surface.indices,
        holes,
        cut,
    })
}
