//! Reuse the same CPU kernels in source generators and in a running game.
use crate::{ground, place, terrain};
use og_api::wire::{self, CoverShape, GroundSitesDesc, LandscapeDesc, LandscapeResult};
use std::collections::BTreeMap;

pub fn og_procgen_landscape(
    desc: Option<&[u8]>,
    heights: Option<&[u8]>,
    preserve: Option<&[u8]>,
) -> Result<LandscapeResult, String> {
    let d: LandscapeDesc = wire::decode(desc, "desc")?;
    let t = &d.terrain;
    let (cols, rows) = match &t.detail {
        Some(grid) => {
            let side = grid.samples.saturating_sub(1);
            let span = |n: u32| n.saturating_mul(side).saturating_add(1);
            (span(grid.tiles_x), span(grid.tiles_z))
        }
        None => (t.columns, t.rows),
    };
    if cols
        .saturating_mul(rows)
        .max(t.columns.saturating_mul(t.rows))
        > 4_194_304
    {
        return Err("landscape exceeds 4194304 height samples".into());
    }
    let mut kinds = BTreeMap::new();
    for (i, c) in d.cover.iter().enumerate() {
        if !(0. ..=1.).contains(&c.dry)
            || !c.size.is_finite()
            || c.size <= 0.
            || c.kind > 65535
            || kinds.insert(c.kind, i).is_some()
        {
            return Err(format!(
                "cover[{i}] needs a unique u16 kind, positive size and dry in 0..1"
            ));
        }
    }
    let mut terrain = terrain::heightmap(t, heights, preserve)?;
    let mut p = wire::PlaceDesc {
        columns: terrain.columns,
        rows: terrain.rows,
        spacing_x: f64::from(t.size.x) / f64::from(terrain.columns - 1),
        spacing_z: f64::from(t.size.y) / f64::from(terrain.rows - 1),
        heights: std::mem::take(&mut terrain.heights),
        layers: d.layers,
        edits: d.edits,
        ..Default::default()
    };
    // Only materialize channels actually sampled by the species. A landscape
    // can have many RGBA pages but a single density mask.
    let mut fields = BTreeMap::new();
    let mut bind = |field: &mut u32| -> Result<(), String> {
        let index = fields.len() as u32;
        if let Some(&old) = fields.get(field) {
            *field = old;
            return Ok(());
        }
        if *field == 0 {
            p.fields.extend_from_slice(&p.heights);
        } else {
            let channel = (*field - 1) as usize;
            let page = terrain
                .control
                .as_deref()
                .unwrap_or_default()
                .chunks_exact(4 * p.heights.len())
                .nth(channel / 4)
                .ok_or_else(|| format!("landscape has no material channel {channel}"))?;
            p.fields.extend(
                page.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|v| f32::from(v[channel % 4]) / 255.),
            );
        }
        fields.insert(*field, index);
        *field = index;
        Ok(())
    };
    for layer in &mut p.layers {
        for band in &mut layer.density {
            bind(&mut band.field)?;
        }
        for field in [&mut layer.radius_field, &mut layer.scale_field]
            .into_iter()
            .flatten()
        {
            bind(field)?;
        }
        for exclusion in &mut layer.exclude {
            if exclusion.kind == wire::PlaceExclusionKind::Mask {
                bind(&mut exclusion.field)?;
            }
        }
    }
    let (mut placed, reach) = place::place_sites(&p)?;
    terrain.heights = p.heights;
    if let Some(holes) = &terrain.holes {
        placed.retain(|v| {
            let x = (v.at[0] / p.spacing_x) as usize;
            let z = (v.at[2] / p.spacing_z) as usize;
            x < p.columns as usize - 1
                && z < p.rows as usize - 1
                && holes[z * (p.columns as usize - 1) + x] == 0
        });
    }
    // Expand before packing: the instance stream stores half-precision scale.
    let mut sites = vec![Vec::new(); d.cover.len()];
    let (mut grass, mut stones) = (8192u32, 65536u32);
    for v in &placed {
        if let Some(&i) = kinds.get(&u32::from(v.kind)) {
            let c = &d.cover[i];
            let left = match c.shape {
                CoverShape::Grass => &mut grass,
                CoverShape::Gravel => &mut stones,
            };
            if *left == 0 {
                return Err("landscape exceeds 8192 tufts or 65536 stones".into());
            }
            *left -= 1;
            sites[i].extend(v.at.map(|x| x as f32));
            sites[i].push(c.size * v.scale[1]);
        }
    }
    let mut cover = Vec::with_capacity(sites.len());
    for (c, sites) in d.cover.into_iter().zip(sites) {
        let input = GroundSitesDesc {
            sites,
            seed: c.seed,
            dry: c.dry,
        };
        cover.push(if input.sites.is_empty() {
            wire::GroundMesh::default()
        } else {
            match c.shape {
                CoverShape::Grass => ground::grass(input)?,
                CoverShape::Gravel => ground::gravel(input)?,
            }
        });
    }
    Ok(LandscapeResult {
        terrain,
        placement: place::pack(&placed, [0.; 3], reach),
        cover,
    })
}
