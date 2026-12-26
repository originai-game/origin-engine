use crate::place::pack;
use crate::weathering::mesh;
use og_api::wire::{self, DressDesc, DressOn, PlaceResult};
use og_core::glam::{Quat, Vec3};
use og_core::math::heightfield_zigzag;
use og_worldgen::dress::{Cover, Dress, dress};
use og_worldgen::place::{Band, Cluster};
use og_worldgen::region::{Field, Lattice, Region};

type Corners = Vec<[Vec3; 3]>;

/// A strewn piece thinner than this both ways across does not keep plants
/// off (m): they come up between leaves, twigs and grit.
const GRIT: f32 = 0.1;

/// The twelve triangles of a box, seen from outside.
fn body(low: Vec3, high: Vec3, to: impl Fn(Vec3) -> Vec3) -> [[Vec3; 3]; 12] {
    let at = |k: usize| {
        to(Vec3::new(
            if k & 1 == 0 { low.x } else { high.x },
            if k & 2 == 0 { low.y } else { high.y },
            if k & 4 == 0 { low.z } else { high.z },
        ))
    };
    [
        [0, 1, 5],
        [0, 5, 4],
        [2, 7, 3],
        [2, 6, 7],
        [0, 3, 1],
        [0, 2, 3],
        [4, 5, 7],
        [4, 7, 6],
        [0, 4, 6],
        [0, 6, 2],
        [1, 3, 7],
        [1, 7, 5],
    ]
    .map(|t| t.map(at))
}

/// Adds the boxes round packed instances whose kind `prototype` knows the
/// bounds of.
fn boxes(
    out: &mut Corners,
    what: &str,
    instances: &[u8],
    prototype: impl Fn(u32) -> Option<[Vec3; 2]>,
) -> Result<(), String> {
    let (records, rest) = instances.as_chunks::<32>();
    if !rest.is_empty() {
        return Err(format!("{what}: instances are 32 bytes each"));
    }
    for r in records {
        let two = |k: usize| u16::from_le_bytes([r[k], r[k + 1]]);
        let float = |k: usize| f32::from_le_bytes([r[k], r[k + 1], r[k + 2], r[k + 3]]);
        let Some([low, high]) = prototype(u32::from(two(26))) else {
            continue;
        };
        let at = Vec3::new(float(0), float(4), float(8));
        let turn = [12, 14, 16, 18].map(|k| f32::from(two(k) as i16) / 32767.0);
        let turn = Quat::from_array(turn).normalize();
        let scale = Vec3::from([20, 22, 24].map(|k| og_core::half::f16_to_f32(two(k))));
        if !(at.is_finite() && turn.is_finite() && scale.is_finite()) {
            return Err(format!("{what}: an instance is not finite"));
        }
        let size = (high - low) * scale;
        let across = size.x + size.y + size.z - size.min_element() - size.max_element();
        if across >= GRIT {
            out.extend(body(low, high, |p| at + turn * (p * scale)));
        }
    }
    Ok(())
}

/// The triangles a terrain draws `heights` with and how often a layer stands
/// at their corners, without those where it never does.
fn soil(heights: &Field<f32>, lattice: &Lattice, density: &[f32]) -> (Corners, Vec<[f32; 3]>) {
    let columns = heights.region.columns();
    let spacing = lattice.spacing.map(|s| s as f32);
    let share = |i: usize| density.get(i).copied().unwrap_or(1.0);
    let at = |i: usize| {
        let (x, z) = ((i % columns) as f32, (i / columns) as f32);
        Vec3::new(x * spacing[0], heights.data[i], z * spacing[1])
    };
    let (mut corners, mut often) = (Vec::new(), Vec::new());
    for r in 0..heights.region.rows() - 1 {
        for c in 0..columns - 1 {
            let i = r * columns + c;
            let cell = [i, i + 1, i + columns, i + columns + 1];
            let [h00, h10, h01, h11] = cell.map(|i| heights.data[i]);
            let [a, b, c, d] = cell;
            let halves = if heightfield_zigzag(h00, h10, h01, h11) {
                [[a, c, d], [a, d, b]]
            } else {
                [[a, c, b], [b, c, d]]
            };
            for t in halves {
                if t.iter().any(|&i| share(i) > 0.0) {
                    corners.push(t.map(at));
                    often.push(t.map(share));
                }
            }
        }
    }
    (corners, often)
}

pub fn og_procgen_dress(desc: Option<&[u8]>) -> Result<PlaceResult, String> {
    let d: DressDesc = wire::decode(desc, "desc")?;
    let faces = |what: &str, positions: &[f32], indices: &[u32]| {
        let (at, triangles) = mesh(what, positions, indices)?;
        let corners: Corners = (triangles.iter())
            .map(|t| t.map(|v| at[v as usize]))
            .collect();
        Ok::<_, String>((corners, triangles))
    };
    let alone = d.cliffs.is_empty() && d.outcrop.is_none() && d.strewn.is_empty();
    let (own, triangles) = if d.positions.is_empty() && !(alone && d.heights.is_empty()) {
        Default::default()
    } else {
        faces("desc", &d.positions, &d.indices)?
    };
    let mut cliffs = Vec::new();
    for (i, c) in d.cliffs.iter().enumerate() {
        let what = format!("cliffs[{i}]");
        let (corners, triangles) = faces(&what, &c.mesh.positions, &c.mesh.indices)?;
        // From half wet or half overgrown up a face is as good as any.
        let vertices = c.mesh.positions.len() / 3;
        let damp: Vec<f32> = match &c.aging {
            None => vec![0.0; vertices],
            Some(a) if a.amounts.len() == 4 * vertices => (a.amounts.as_chunks::<4>().0.iter())
                .map(|&[wet, _, _, moss]| (f32::from(wet.max(moss)) / 127.5).min(1.0))
                .collect(),
            Some(_) => return Err(format!("{what}.aging must hold four amounts a vertex")),
        };
        let damp: Vec<[f32; 3]> = (triangles.iter())
            .map(|t| t.map(|v| damp[v as usize]))
            .collect();
        cliffs.push((corners, damp));
    }
    let mut bodies = Vec::new();
    if let Some(o) = &d.outcrop {
        let (sizes, rest) = o.sizes.as_chunks::<3>();
        if sizes.is_empty() || !rest.is_empty() || sizes.iter().flatten().any(|v| !v.is_finite()) {
            return Err("outcrop.sizes must be a width, height and depth per variant".into());
        }
        boxes(&mut bodies, "outcrop", &o.placement.instances, |kind| {
            let [x, y, z] = sizes[kind as usize % sizes.len()];
            let half = Vec3::new(0.5 * x, 0.0, 0.5 * z);
            Some([-half, half + Vec3::Y * y])
        })?;
    }
    for (i, s) in d.strewn.iter().enumerate() {
        if !s.kinds.is_empty() && s.kinds.len() != s.meshes.len() {
            return Err(format!("strewn[{i}].kinds must name one kind per mesh"));
        }
        let bounds: Vec<_> = (s.meshes.iter())
            .map(|m| {
                let points = m
                    .positions
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|&p| Vec3::from(p));
                points.fold(None, |b: Option<[Vec3; 2]>, p| {
                    Some(b.map_or([p; 2], |[low, high]| [low.min(p), high.max(p)]))
                })
            })
            .collect();
        boxes(&mut bodies, &format!("strewn[{i}]"), &s.instances, |kind| {
            let k = if s.kinds.is_empty() {
                kind as usize
            } else {
                s.kinds.iter().position(|&k| k == kind)?
            };
            bounds.get(k).copied().flatten()
        })?;
    }
    let ground = if d.heights.is_empty() {
        None
    } else {
        let columns = d.columns as usize;
        if columns < 2
            || !d.heights.len().is_multiple_of(columns)
            || d.heights.len() < 2 * columns
            || d.heights.iter().any(|h| !h.is_finite())
            || !(d.spacing.is_finite() && d.spacing.min_element() > 0.0)
        {
            return Err(
                "heights must be finite, in whole rows of `columns`, 2 or more, spacing above 0"
                    .into(),
            );
        }
        let region = Region {
            start: [0, 0],
            size: [d.columns, (d.heights.len() / columns) as u32],
            halo: 0,
        };
        let spacing = d.spacing.as_dvec2().to_array();
        let data = d.heights.clone();
        Some((Lattice { spacing }, Field { region, data }))
    };
    let roofs = !alone || d.layers.iter().any(|l| l.headroom > 0.0);
    if roofs {
        bodies.extend_from_slice(&own);
        bodies.extend(cliffs.iter().flat_map(|c| &c.0));
    }
    let cover = Cover::new(bodies, !alone, ground);
    let mut placed = Vec::new();
    let mut reach = 0.0f64;
    for (i, l) in d.layers.iter().enumerate() {
        let numbers = [
            ("radius", l.radius, 1e-3, 1e3),
            ("minSlope", l.min_slope, 0.0, 180.0),
            ("maxSlope", l.max_slope, l.min_slope, 180.0),
            ("slopeFade", l.slope_fade, 0.0, 180.0),
            ("minScale", l.min_scale, 0.0, 1e4),
            ("maxScale", l.max_scale, 0.0, 1e4),
            ("align", l.align, 0.0, 1.0),
            ("tilt", l.tilt, 0.0, 90.0),
            ("sink", l.sink, 0.0, 1.0),
            ("damp", l.damp, 0.0, 1.0),
            ("headroom", l.headroom, 0.0, 1e3),
            ("clusterScale", l.cluster_scale, 1e-2, 1e3),
            ("clusterThreshold", l.cluster_threshold, 0.0, 1.0),
        ];
        for (name, value, low, high) in numbers {
            if !(low..=high).contains(&value) {
                return Err(format!(
                    "layers[{i}].{name} is {value}; it goes from {low} to {high}"
                ));
            }
        }
        let (given, per) = match l.on {
            DressOn::Mesh => (d.positions.len() / 3, "vertex of the mesh"),
            DressOn::Ground => (d.heights.len(), "sample of the ground"),
            DressOn::Cliffs => (0, "nothing: a cliff takes damp"),
        };
        if !l.density.is_empty() && l.density.len() != given
            || l.density.iter().any(|v| !(0.0..=1.0).contains(v))
        {
            return Err(format!("layers[{i}].density must hold 0 to 1 per {per}"));
        }
        if l.on != DressOn::Cliffs && l.damp > 0.0 {
            return Err(format!("layers[{i}].damp is for a layer on the cliffs"));
        }
        let layer = Dress {
            kind: u16::try_from(l.kind)
                .map_err(|_| format!("layers[{i}]: kind {} is past 65535", l.kind))?,
            tags: l.tags,
            seed: l.seed,
            radius: l.radius,
            slope: Band {
                min: l.min_slope,
                max: l.max_slope,
                fade: l.slope_fade,
            },
            cluster: (l.cluster_threshold > 0.0).then_some(Cluster {
                scale: l.cluster_scale,
                threshold: l.cluster_threshold,
            }),
            scale: [l.min_scale, l.max_scale],
            align: l.align,
            tilt: l.tilt.to_radians(),
            sink: l.sink,
            headroom: l.headroom,
            ground: l.on == DressOn::Ground,
        };
        let mut put = |corners: &Corners, density: Option<&[[f32; 3]]>, layer: &Dress| {
            let some = dress(corners, density, &cover, layer)
                .map_err(|why| format!("layers[{i}]: {why}"))?;
            placed.extend(some);
            Ok::<_, String>(())
        };
        match (l.on, &cover.ground) {
            (DressOn::Mesh, _) if own.is_empty() => {
                return Err(format!(
                    "layers[{i}] stands on a mesh: give positions and indices, or set `on`"
                ));
            }
            (DressOn::Mesh, _) => {
                let density: Option<Vec<_>> = (!l.density.is_empty()).then(|| {
                    (triangles.iter())
                        .map(|t| t.map(|v| l.density[v as usize]))
                        .collect()
                });
                put(&own, density.as_deref(), &layer)?;
            }
            (DressOn::Ground, Some((lattice, heights))) => {
                let (corners, density) = soil(heights, lattice, &l.density);
                put(&corners, Some(&density), &layer)?;
            }
            (DressOn::Ground, None) => {
                return Err(format!(
                    "layers[{i}] stands on the ground: give its heights"
                ));
            }
            (DressOn::Cliffs, _) => {
                for (k, (corners, damp)) in cliffs.iter().enumerate() {
                    let density: Vec<_> = (damp.iter())
                        .map(|t| t.map(|wet| 1.0 - l.damp * (1.0 - wet)))
                        .collect();
                    let seed = l.seed.wrapping_add((k as u32).wrapping_mul(0x9e37_79b9));
                    put(corners, Some(&density), &Dress { seed, ..layer })?;
                }
            }
        }
        reach = reach.max(f64::from(l.radius));
    }
    Ok(pack(&placed, [0.0; 3], reach))
}
