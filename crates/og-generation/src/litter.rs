use og_api::wire::{self, LitterDesc, LitterResult};
use og_core::glam::Vec2;
use og_worldgen::litter::{Floor, PAST, SLIDES, Shedding, litter};

pub fn og_procgen_litter(desc: Option<&[u8]>) -> Result<LitterResult, String> {
    let d: LitterDesc = wire::decode(desc, "desc")?;
    let halo = d.halo.min(4096);
    let spacing = Vec2::new(d.spacing_x, d.spacing_z);
    if !(spacing.is_finite() && spacing.min_element() > 0.0) || d.columns < 2 || d.rows < 2 {
        return Err("spacingX and spacingZ must be above 0, columns and rows at least 2".into());
    }
    let [columns, rows] = [d.columns, d.rows].map(|n| (n + 2 * halo) as usize);
    let samples = columns * rows;
    for (name, given) in [("heights", &d.heights), ("swept", &d.swept)] {
        if !given.is_empty() && given.len() != samples {
            return Err(format!(
                "{name} holds {} samples; the region and its halo are {samples}",
                given.len()
            ));
        }
    }
    if d.heights.iter().any(|h| !h.is_finite()) || d.swept.iter().any(|s| !(0.0..=1.0).contains(s))
    {
        return Err("heights must be finite and swept 0 to 1".into());
    }
    if !(0.0..=1.0).contains(&d.slide) || !(0.0..=64.0).contains(&d.drift.length()) {
        return Err("slide goes from 0 to 1 and drift up to 64 m".into());
    }
    for (i, s) in d.sheds.iter().enumerate() {
        if !(0.01..=64.0).contains(&s.radius)
            || ![s.leaves, s.twigs].iter().all(|v| (0.0..=16.0).contains(v))
        {
            return Err(format!(
                "sheds[{i}]: radius goes from 0.01 to 64, leaves and twigs from 0 to 16"
            ));
        }
    }
    let (records, rest) = d.plants.as_chunks::<32>();
    if !rest.is_empty() {
        return Err("plants must be instances of 32 bytes each".into());
    }
    let mut widest = 0.0f32;
    let mut plants = Vec::new();
    for r in records {
        let kind = u32::from(u16::from_le_bytes([r[26], r[27]]));
        let Some(s) = d.sheds.iter().find(|s| s.kind == kind) else {
            continue;
        };
        let float = |k: usize| f32::from_le_bytes([r[k], r[k + 1], r[k + 2], r[k + 3]]);
        let wide = og_core::half::f16_to_f32(u16::from_le_bytes([r[20], r[21]]));
        let radius = s.radius * wide;
        let at = Vec2::new(float(0), float(8)) + halo as f32 * spacing;
        if !(at.is_finite() && radius.is_finite() && radius > 0.0) {
            continue;
        }
        widest = widest.max(radius);
        plants.push(Shedding {
            at,
            radius,
            deep: [s.leaves, s.twigs],
        });
    }
    let floor = Floor {
        columns,
        rows,
        spacing,
        heights: &d.heights,
        swept: &d.swept,
    };
    let [leaves, twigs] = litter(&floor, &plants, d.drift, d.slide);
    Ok(LitterResult {
        leaves,
        twigs,
        reach: f64::from(
            PAST[0] * widest + d.drift.length() + SLIDES as f32 * spacing.max_element(),
        ),
    })
}
