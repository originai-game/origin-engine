//! Reuse the same CPU kernels in source generators and in a running game.
use crate::{ground, place, terrain};
use og_api::wire::{self, CoverShape, GroundSitesDesc, LandscapeDesc, LandscapeResult};
use og_worldgen::{Field, Lattice, Region, ground::Ground, place::Placed};
use std::collections::BTreeMap;

fn displace(p: &mut wire::PlaceDesc, seed: u32, amplitude: f32) {
    let step = p.spacing_x.max(p.spacing_z) as f32;
    for (i, h) in p.heights.iter_mut().enumerate() {
        let x = (i % p.columns as usize) as f32 * p.spacing_x as f32;
        let z = (i / p.columns as usize) as f32 * p.spacing_z as f32;
        // Do not alias grit smaller than a grid cell into large ridges.
        for (key, size, gain) in [
            (11, 0.43, 0.75),
            (23, 0.137, 0.48),
            (31, 0.059, 0.26),
            (47, 0.021, 0.13),
            (59, 0.008, 0.06),
        ] {
            if size >= step * 2. {
                let n = og_core::noise::perlin2(seed ^ key, x / size + 0.37, z / size + 0.71);
                *h += amplitude * gain * n;
            }
        }
    }
}

/// Bank loose grains at the contact line. Overlapping banks form one
/// envelope rather than a spike. Preserve each pin's authored ground offset.
fn sediment(
    p: &mut wire::PlaceDesc,
    placed: &mut [Placed],
    radii: &BTreeMap<u16, f32>,
    strength: f32,
) -> Result<(), String> {
    let lattice = Lattice {
        spacing: [p.spacing_x, p.spacing_z],
    };
    let region = Region {
        start: [0, 0],
        size: [p.columns, p.rows],
        halo: 0,
    };
    let mut bank = vec![0f32; p.heights.len()];
    let mut budget = 32_000_000usize;
    for v in placed.iter() {
        let Some(&size) = radii.get(&v.kind) else {
            continue;
        };
        let r = f64::from(size * v.scale[1]);
        if !r.is_finite() || r <= 0. {
            return Err("invalid gravel radius".into());
        }
        let span = |pos: f64, step: f64, count: u32| {
            let first = ((pos - 1.6 * r) / step).ceil() as usize;
            let last = (((pos + 1.6 * r) / step).floor() as usize).min(count as usize - 1);
            first..last + 1
        };
        let xs = span(v.at[0], p.spacing_x, p.columns);
        let zs = span(v.at[2], p.spacing_z, p.rows);
        budget = budget
            .checked_sub(xs.len() * zs.len())
            .ok_or("sediment exceeds 32 million grid visits")?;
        for z in zs {
            for x in xs.clone() {
                let dx = (x as f64 * p.spacing_x - v.at[0]) / r;
                let dz = (z as f64 * p.spacing_z - v.at[2]) / r;
                let t = (1. - ((dx * dx + dz * dz).sqrt() - 0.83).abs() / 0.74).max(0.);
                let i = z * region.columns() + x;
                bank[i] = bank[i].max((r * 0.095 * t * t * (3. - 2. * t)) as f32 * strength);
            }
        }
    }
    let before = Field {
        region,
        data: std::mem::take(&mut p.heights),
    };
    for (b, h) in bank.iter_mut().zip(&before.data) {
        *b += h;
    }
    let after = Field { region, data: bank };
    let old = Ground::new(&lattice, &before);
    let new = Ground::new(&lattice, &after);
    for v in placed {
        let [x, _, z] = v.at;
        v.at[1] += f64::from(new.clamped(x, z).height) - f64::from(old.clamped(x, z).height);
    }
    p.heights = after.data;
    Ok(())
}

pub fn og_procgen_landscape(
    desc: Option<&[u8]>,
    heights: Option<&[u8]>,
    preserve: Option<&[u8]>,
) -> Result<LandscapeResult, String> {
    let d: LandscapeDesc = wire::decode(desc, "desc")?;
    if !d.soil_relief.is_finite() || d.soil_relief < 0. || !(0. ..=1.).contains(&d.weathering) {
        return Err("expected nonnegative soilRelief and weathering in 0..1".into());
    }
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
    if d.soil_relief > 0. {
        displace(&mut p, t.seed, d.soil_relief);
    }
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
    if let Some(holes) = &terrain.holes {
        placed.retain(|v| {
            let x = (v.at[0] / p.spacing_x) as usize;
            let z = (v.at[2] / p.spacing_z) as usize;
            x < p.columns as usize - 1
                && z < p.rows as usize - 1
                && holes[z * (p.columns as usize - 1) + x] == 0
        });
    }
    if d.weathering > 0. {
        let radii = d
            .cover
            .iter()
            .filter(|c| c.shape == CoverShape::Gravel)
            .map(|c| (c.kind as u16, c.size))
            .collect();
        sediment(&mut p, &mut placed, &radii, d.weathering)?;
    }
    terrain.heights = p.heights;
    if d.weathering > 0. || d.soil_relief > 0. {
        if terrain.heights.iter().any(|h| !h.is_finite()) {
            return Err("surface relief overflow".into());
        }
        terrain.min_height = terrain
            .heights
            .iter()
            .copied()
            .fold(f32::INFINITY, f32::min);
        terrain.max_height = terrain
            .heights
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
    }
    // Expand before packing: the instance stream stores half-precision scale.
    let mut sites = vec![Vec::new(); d.cover.len()];
    let (mut grass, mut stones) = (8192u32, 65536u32);
    for v in &placed {
        if let Some(&i) = kinds.get(&u32::from(v.kind)) {
            let c = &d.cover[i];
            if c.prototype {
                if sites[i].is_empty() {
                    sites[i].extend([0., 0., 0., c.size]);
                }
                continue;
            }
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
                CoverShape::Gravel => ground::gravel(input, d.weathering)?,
            }
        });
    }
    Ok(LandscapeResult {
        terrain,
        placement: place::pack(&placed, [0.; 3], reach),
        cover,
    })
}
