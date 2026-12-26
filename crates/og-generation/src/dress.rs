use crate::place::pack;
use crate::weathering::mesh;
use og_api::wire::{self, DressDesc, PlaceResult};
use og_worldgen::dress::{Cover, Dress, dress};
use og_worldgen::place::{Band, Cluster};
use og_worldgen::region::{Field, Lattice, Region};

pub fn og_procgen_dress(desc: Option<&[u8]>) -> Result<PlaceResult, String> {
    let d: DressDesc = wire::decode(desc, "desc")?;
    let (at, triangles) = mesh("desc", &d.positions, &d.indices)?;
    let corners: Vec<_> = (triangles.iter())
        .map(|t| t.map(|v| at[v as usize]))
        .collect();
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
    let roofs = d.layers.iter().any(|l| l.headroom > 0.0);
    let cover = Cover::new(if roofs { &corners } else { &[] }, ground);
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
        if !l.density.is_empty() && l.density.len() != at.len()
            || l.density.iter().any(|v| !(0.0..=1.0).contains(v))
        {
            return Err(format!("layers[{i}].density must hold 0 to 1 per vertex"));
        }
        let density: Option<Vec<_>> = (!l.density.is_empty()).then(|| {
            (triangles.iter())
                .map(|t| t.map(|v| l.density[v as usize]))
                .collect()
        });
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
        };
        let some = dress(&corners, density.as_deref(), &cover, &layer)
            .map_err(|why| format!("layers[{i}]: {why}"))?;
        placed.extend(some);
        reach = reach.max(f64::from(l.radius));
    }
    Ok(pack(&placed, [0.0; 3], reach))
}
