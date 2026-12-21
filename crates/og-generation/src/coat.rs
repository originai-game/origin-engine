use og_api::wire::{self, CoatDesc, CoatMaps};
use og_core::glam::Vec3;
use og_core::math::smoothstep;

pub fn og_procgen_coat(desc: Option<&[u8]>) -> Result<CoatMaps, String> {
    let d: CoatDesc = wire::decode(desc, "desc")?;
    let count = d.positions.len() / 3;
    let valid = |v: Vec3| v.is_finite() && v.abs().max_element() <= 1e6;
    if count == 0
        || !d.positions.len().is_multiple_of(3)
        || d.positions.len() != d.normals.len()
        || count > 1_048_576
        || count.saturating_mul(d.strokes.len()) > 32_000_000
        || !valid(d.comb)
        || !(0. ..=1.).contains(&d.density)
        || d.strokes.iter().any(|s| {
            !valid(s.start)
                || !valid(s.end)
                || !(0.00001..=1e6).contains(&s.radius)
                || !(0.01..=100.).contains(&s.length)
                || !(0. ..=1.).contains(&s.density)
        })
    {
        return Err("invalid coat surface, stroke or visit budget".into());
    }
    let mut flow = Vec::with_capacity(count * 3);
    let mut lengths = Vec::with_capacity(count);
    let mut density = Vec::with_capacity(count);
    for (p, n) in d
        .positions
        .as_chunks::<3>()
        .0
        .iter()
        .zip(d.normals.as_chunks::<3>().0)
    {
        let p = Vec3::from_slice(p);
        let n = Vec3::from_slice(n)
            .try_normalize()
            .ok_or("invalid coat normal")?;
        if !valid(p) {
            return Err("invalid coat position".into());
        }
        let mut direction = d.comb.normalize_or_zero();
        let mut length = 1.;
        let mut coverage = d.density;
        for s in &d.strokes {
            let axis = s.end - s.start;
            let along = axis.normalize_or_zero();
            let distance = (p - s.start).dot(along).clamp(0., axis.length());
            let r = (p - s.start - along * distance).length();
            if r >= s.radius {
                continue;
            }
            let w = 1. - smoothstep(0., s.radius, r);
            if along != Vec3::ZERO {
                direction = direction.lerp(along, w);
            }
            length = length * (1. - w) + s.length * w;
            coverage = coverage * (1. - w) + s.density * w;
        }
        flow.extend((direction - n * direction.dot(n)).to_array());
        lengths.push(length);
        density.push(coverage);
    }
    Ok(CoatMaps {
        flow,
        lengths,
        density,
    })
}
