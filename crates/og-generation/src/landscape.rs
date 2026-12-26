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
fn contacts(
    p: &mut wire::PlaceDesc,
    placed: &mut [Placed],
    cover: &BTreeMap<u16, (CoverShape, f32)>,
    strength: f32,
    mut shade: Option<&mut [f32]>,
) -> Result<(), String> {
    let lattice = Lattice {
        spacing: [p.spacing_x, p.spacing_z],
    };
    let region = Region {
        start: [0, 0],
        size: [p.columns, p.rows],
        halo: 0,
    };
    let mut bank = if strength > 0. {
        vec![0f32; p.heights.len()]
    } else {
        Vec::new()
    };
    let mut budget = 32_000_000usize;
    for v in placed.iter() {
        let Some(&(shape, size)) = cover.get(&v.kind) else {
            continue;
        };
        let stone = matches!(shape, CoverShape::Gravel | CoverShape::Slab);
        if !stone && shade.is_none() {
            continue;
        }
        let footprint = match shape {
            CoverShape::Gravel => 1.,
            CoverShape::Slab => 0.8,
            CoverShape::Grass => 0.24,
            CoverShape::Litter => 0.29,
            CoverShape::Twig => 0.12,
            CoverShape::Moss => 1.,
        };
        let r = f64::from(size * v.scale[1] * footprint);
        if !r.is_finite() || r <= 0. {
            return Err("invalid contact radius".into());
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
            .ok_or("ground contacts exceed 32 million grid visits")?;
        for z in zs {
            for x in xs.clone() {
                let dx = (x as f64 * p.spacing_x - v.at[0]) / r;
                let dz = (z as f64 * p.spacing_z - v.at[2]) / r;
                let distance = (dx * dx + dz * dz).sqrt();
                let i = z * region.columns() + x;
                if let Some(s) = &mut shade {
                    let t = (1. - distance / 1.6).max(0.) as f32;
                    s[i] = s[i].max(t * t * (3. - 2. * t));
                }
                if stone && strength > 0. {
                    let t = (1. - (distance - 0.83).abs() / 0.74).max(0.);
                    bank[i] = bank[i].max((r * 0.095 * t * t * (3. - 2. * t)) as f32 * strength);
                }
            }
        }
    }
    if bank.is_empty() {
        return Ok(());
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

fn soil_page(p: &wire::PlaceDesc, seed: u32, shade: Vec<f32>) -> Vec<u8> {
    let cols = p.columns as usize;
    let mut rgba = Vec::with_capacity(4 * shade.len());
    let radius =
        |step: f64, count: u32| (0.23 / step).round().clamp(1., f64::from(count - 1)) as usize;
    let rx = radius(p.spacing_x, p.columns);
    let rz = radius(p.spacing_z, p.rows);
    for (i, contact) in shade.into_iter().enumerate() {
        let (x, z) = (i % cols, i / cols);
        let h = |x: usize, z: usize| p.heights[z * cols + x];
        // A shallow basin holds water; a ridge sheds it. Keep the stencil
        // symmetric on slopes, even at the edge of a rectangular grid.
        let a = rx.min(x).min(cols - 1 - x);
        let b = rz.min(z).min(p.rows as usize - 1 - z);
        let basin = (h(x - a, z) + h(x + a, z) + h(x, z - b) + h(x, z + b)) * 0.25 - h(x, z);
        let (x, z) = (
            (x as f64 * p.spacing_x) as f32,
            (z as f64 * p.spacing_z) as f32,
        );
        let noise = |k, s| og_core::noise::perlin2(seed ^ k, x / s + 0.41, z / s + 0.83);
        let damp = (0.34 + basin * 13. + noise(91, 1.47) + 0.44 * noise(92, 0.24)).clamp(0., 1.);
        let rock = (0.27 + noise(93, 0.68) + 0.56 * noise(94, 0.087) - basin * 9.).clamp(0., 1.);
        let c = (255. * contact).round() as u8;
        let humus = (f32::from(255 - c) * damp).round() as u8;
        let mineral = (f32::from(255 - c - humus) * rock).round() as u8;
        rgba.extend([255 - c - humus - mineral, mineral, humus, c]);
    }
    rgba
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
        if let Some(model) = &c.model
            && (!c.prototype || model.trim().is_empty())
        {
            return Err(format!("cover[{i}] needs a prototype and a model path"));
        }
        if !(0. ..=1.).contains(&c.dry)
            || !c.size.is_finite()
            || c.size <= 0.
            || c.kind > 65535
            || c.plant.is_some() && c.shape != CoverShape::Litter
            || kinds.insert(c.kind, i).is_some()
        {
            return Err(format!(
                "cover[{i}] needs a unique u16 kind, positive size, dry in 0..1 and a plant only for litter"
            ));
        }
    }
    let mut variants: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    let mut reserved = std::collections::BTreeSet::new();
    for c in &d.cover {
        let Some(source) = c.variant_of else { continue };
        let base = &d.cover[*kinds.get(&source).ok_or("unknown variantOf kind")?];
        if base.variant_of.is_some()
            || !base.prototype
            || !c.prototype
            || base.shape != c.shape
            || base.size != c.size
        {
            return Err("variantOf needs a base prototype of the same shape and size".into());
        }
        reserved.insert(c.kind);
        variants
            .entry(source as u16)
            .or_insert_with(|| vec![source as u16])
            .push(c.kind as u16);
    }
    let reserved_pin = d.edits.iter().any(|e| match e {
        wire::PlaceEdit::Pin(p) => p.pins.iter().any(|q| reserved.contains(&q.kind)),
        _ => false,
    });
    if reserved_pin || d.layers.iter().any(|l| reserved.contains(&l.kind)) {
        return Err("variant kinds cannot have their own layers or pins".into());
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
    let mut shade = d.soil_control.then(|| vec![0.; p.heights.len()]);
    if d.weathering > 0. || d.soil_control {
        let footprints = d
            .cover
            .iter()
            .map(|c| (c.kind as u16, (c.shape, c.size)))
            .collect();
        contacts(
            &mut p,
            &mut placed,
            &footprints,
            d.weathering,
            shade.as_deref_mut(),
        )?;
    }
    let soil_control = shade.map(|s| soil_page(&p, t.seed, s));
    for v in &mut placed {
        if let Some(options) = variants.get(&v.kind) {
            let key = og_core::hash::hash_words([
                u64::from(t.seed),
                u64::from(v.kind),
                v.at[0].to_bits(),
                v.at[2].to_bits(),
            ]);
            // Grid-aligned positions share low mantissa bits, even after FNV.
            v.kind = options[(og_core::hash::mix64(key) % options.len() as u64) as usize];
        }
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
                if c.model.is_none() && sites[i].is_empty() {
                    sites[i].extend([0., 0., 0., c.size]);
                }
                continue;
            }
            let left = match c.shape {
                CoverShape::Grass | CoverShape::Litter | CoverShape::Twig | CoverShape::Moss => {
                    &mut grass
                }
                CoverShape::Gravel | CoverShape::Slab => &mut stones,
            };
            if *left == 0 {
                return Err("landscape exceeds 8192 tufts and debris or 65536 stones".into());
            }
            *left -= 1;
            sites[i].extend(v.at.map(|x| x as f32));
            sites[i].push(c.size * v.scale[1]);
        }
    }
    let mut cover = Vec::with_capacity(sites.len());
    let mut models = Vec::with_capacity(sites.len());
    let (mut coarse, mut coarse_errors) = (Vec::new(), Vec::new());
    let (mut far, mut far_errors) = (Vec::new(), Vec::new());
    for (c, sites) in d.cover.into_iter().zip(sites) {
        models.push(c.model.unwrap_or_default());
        let shed = c.plant.map(crate::plant::shed).transpose()?;
        let needles = shed.as_ref().filter(|s| s.margin.is_none());
        let input = GroundSitesDesc {
            sites,
            seed: c.seed,
            dry: c.dry,
        };
        let litter = matches!(c.shape, CoverShape::Litter | CoverShape::Twig);
        let levels = match needles {
            Some(s) if c.prototype && !input.sites.is_empty() => {
                let [near, far] = ground::needles_stray(c.size);
                Some([
                    (ground::needles(&input, s, 3)?, near),
                    (ground::needles(&input, s, 9)?, far),
                ])
            }
            _ if c.shape == CoverShape::Moss && c.prototype && !input.sites.is_empty() => Some([
                (ground::shoots(&input, 1)?, 0.3 * c.size),
                (ground::shoots(&input, 2)?, 0.6 * c.size),
            ]),
            // How far a chord lies from the arc of the blade that curls most.
            _ if c.shape == CoverShape::Grass && c.prototype && !input.sites.is_empty() => Some([
                (ground::grass(&input, 1)?, 0.05 * c.size),
                (ground::grass(&input, 2)?, 0.15 * c.size),
            ]),
            _ => None,
        };
        let mut mesh = if input.sites.is_empty() {
            wire::GroundMesh::default()
        } else if let Some(s) = needles {
            ground::needles(&input, s, 1)?
        } else {
            match c.shape {
                CoverShape::Grass => ground::grass(&input, 0)?,
                CoverShape::Gravel => ground::gravel(input, d.weathering)?,
                CoverShape::Slab => ground::slabs(input, c.thickness, c.aspect, c.broken, c.age)?,
                CoverShape::Moss => ground::shoots(&input, 0)?,
                CoverShape::Twig | CoverShape::Litter => {
                    ground::debris(input, c.shape == CoverShape::Twig, shed.as_ref())?
                }
            }
        };
        // One mesh stands for every copy, so it can afford worn edges.
        if c.prototype && c.shape == CoverShape::Gravel {
            ground::abrade(&mut mesh);
        }
        let [near, distant] = if let Some(levels) = levels {
            levels
        } else if c.prototype && litter {
            ground::coarse_debris(&mesh, c.size, c.shape == CoverShape::Twig, shed.is_some())
        } else {
            Default::default()
        };
        coarse.push(near.0);
        coarse_errors.push(near.1);
        far.push(distant.0);
        far_errors.push(distant.1);
        cover.push(mesh);
    }
    Ok(LandscapeResult {
        models,
        soil_control,
        terrain,
        placement: place::pack(&placed, [0.; 3], reach),
        cover,
        coarse,
        coarse_errors,
        far,
        far_errors,
    })
}
