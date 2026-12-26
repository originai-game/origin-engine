//! Bars follow the channel, not the terrain grid. A plunge pool clears its
//! centre and strands coarse material around the rim. Face cover samples
//! actual triangle area so a vertical bank can carry several wet ledges.
use crate::place::pack;
use og_api::wire::{self, BasinRiver, PlaceResult, RiparianDesc};
use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use og_core::math::{
    heightfield_triangle, quat_from_axis_angle, quat_from_rotation_arc, smoothstep,
};
use og_core::noise::{perlin2, perlin3};
use og_core::rng::Rng;
use og_worldgen::place::Placed;
use std::collections::BTreeSet;

pub fn og_procgen_riparian(desc: Option<&[u8]>) -> Result<PlaceResult, String> {
    let d = validated(desc)?;
    if d.blocks.is_some() {
        return Err("blocks need the bed that riverbed grades".into());
    }
    Ok(pack(&sites(&d, true)?, [0.; 3], 0.))
}

pub(super) fn validated(desc: Option<&[u8]>) -> Result<RiparianDesc, String> {
    let d: RiparianDesc = wire::decode(desc, "desc")?;
    if !(1..=32).contains(&d.gravel_variants) {
        return Err("gravelVariants must be 1..32".into());
    }
    if !(0.01..=1.).contains(&d.gravel_spacing) {
        return Err("gravelSpacing must be 0.01..1 m".into());
    }
    if !d.drying_azimuth.is_finite() {
        return Err("dryingAzimuth must be finite".into());
    }
    if !(0. ..=1.).contains(&d.moss_fringe) {
        return Err("mossFringe must be 0..1 m".into());
    }
    if !(0. ..=20000.).contains(&d.moss_shoots) {
        return Err("mossShoots must be 0..20000 a square metre".into());
    }
    if let Some(b) = &d.blocks {
        let share = |v: f32| (0. ..=1.).contains(&v);
        if !share(b.cover) || !share(b.wear) {
            return Err("blocks' cover and wear must be 0..1".into());
        }
        if !(0.1..=20.).contains(&b.width)
            || !(0.1..=4.).contains(&b.size)
            || !(0. ..=5.).contains(&b.splash)
        {
            return Err("blocks' width must be 0.1..20 m, size 0.1..4 m and splash 0..5 m".into());
        }
    }
    let n = d.columns as usize;
    let h = &d.heights;
    if !(2..=4097).contains(&n)
        || !h.len().is_multiple_of(n)
        || !(2..=4097).contains(&(h.len() / n))
        || h.len() > 4_194_304
        || !d.size.is_finite()
        || d.size.min_element() < 0.01
        || d.size.max_element() > 1e6
        || h.iter().any(|y| !y.is_finite() || y.abs() > 1e6)
        || d.seepage
            .as_ref()
            .is_some_and(|s| s.len() != h.len() || s.iter().any(|v| !(0. ..=1.).contains(v)))
    {
        return Err("invalid riparian bed or seepage".into());
    }
    if !d.rivers.iter().all(sound) {
        return Err("invalid riparian river".into());
    }
    if d.sea.is_some_and(|y| !y.is_finite())
        || d.lakes.iter().any(|lake| {
            !lake.level.is_finite()
                || !lake.positions.len().is_multiple_of(3)
                || !lake.indices.len().is_multiple_of(3)
                || lake.positions.iter().any(|v| !v.is_finite())
                || lake
                    .indices
                    .iter()
                    .any(|&i| i as usize >= lake.positions.len() / 3)
        })
    {
        return Err("invalid riparian lake or sea".into());
    }
    Ok(d)
}

/// Whether a river's stations and falls can be read as a channel.
pub(super) fn sound(river: &BasinRiver) -> bool {
    let (s, tail) = river.stations.as_chunks::<9>();
    s.len() >= 2
        && tail.is_empty()
        && s.iter().all(|p| {
            p.iter().all(|v| v.is_finite() && v.abs() <= 1e6)
                && p[3] > 0.
                && p[4] > 0.
                && p[5] >= 0.
                && p[8] >= 0.
        })
        && river.falls.iter().all(|&i| (i as usize) < s.len() - 1)
}

/// How deep the middle of a river boulder lies under the ground, as a share of
/// its thickness.
const BEDDED: f32 = 0.14;

pub(super) fn sampler(columns: u32, size: Vec2) -> impl Fn(Vec2, &[f32]) -> (f32, Vec3) {
    let n = columns as usize;
    move |p: Vec2, field: &[f32]| {
        let cells = Vec2::new((n - 1) as f32, (field.len() / n - 1) as f32);
        let step = size / cells;
        let q = (p / step).clamp(Vec2::ZERO, cells);
        let a = q.floor().min(cells - Vec2::ONE);
        let i = a.y as usize * n + a.x as usize;
        let (y, x, z) = heightfield_triangle(
            [field[i], field[i + 1], field[i + n], field[i + n + 1]],
            q.x - a.x,
            q.y - a.y,
        );
        (y, Vec3::new(-x / step.x, 1., -z / step.y).normalize())
    }
}

/// A river at the point of its course nearest to `at`: how far off that is,
/// half the river's width there, its level and its speed. A fall drops from its
/// lip to its foot as a thrown body does.
fn course(river: &BasinRiver, at: Vec2) -> Option<[f32; 4]> {
    let stations = river.stations.as_chunks::<9>().0;
    (stations.windows(2).zip(0..))
        .map(|(w, i)| {
            let (a, b) = (w[0], w[1]);
            let start = Vec2::new(a[0], a[2]);
            let delta = Vec2::new(b[0], b[2]) - start;
            let t = ((at - start).dot(delta) / delta.length_squared().max(1e-8)).clamp(0., 1.);
            let lerp = |k: usize| a[k] + t * (b[k] - a[k]);
            let distance = at.distance(start + t * delta);
            let down = if river.falls.contains(&i) { t * t } else { t };
            let level = a[1] + down * (b[1] - a[1]);
            [distance, 0.5 * lerp(3), level, lerp(5)]
        })
        .min_by(|a, b| a[0].total_cmp(&b[0]))
}

/// The level of the river nearest to `at`.
pub(super) fn level_beside(d: &RiparianDesc, at: Vec2) -> Option<f32> {
    (d.rivers.iter().filter_map(|r| course(r, at)))
        .min_by(|a, b| (a[0] - a[1]).total_cmp(&(b[0] - b[1])))
        .map(|c| c[2])
}

/// Is `p` under the sea, a lake or a river? A river's level is that of the
/// nearest point of the course, as `og_env::river::River` answers physics, and
/// what its flow climbs where rock stops it: its velocity head, `v² / 2g`.
fn submerged(d: &RiparianDesc, p: Vec3) -> bool {
    let sea = d.sea.is_some_and(|level| p.y < level);
    let lake = || {
        d.lakes.iter().any(|lake| {
            let corner = |i: u32| {
                let i = 3 * i as usize;
                Vec2::new(lake.positions[i], lake.positions[i + 2]) - p.xz()
            };
            p.y < lake.level
                && lake.indices.as_chunks::<3>().0.iter().any(|t| {
                    let [a, b, c] = t.map(corner);
                    let side = [a.perp_dot(b), b.perp_dot(c), c.perp_dot(a)];
                    side.iter().all(|&s| s >= 0.) || side.iter().all(|&s| s <= 0.)
                })
        })
    };
    let river = || {
        d.rivers.iter().any(|river| {
            course(river, p.xz()).is_some_and(|[distance, half, level, speed]| {
                distance <= half && p.y < level + speed * speed / 19.62
            })
        })
    };
    sea || lake() || river()
}

pub(super) fn sites(d: &RiparianDesc, cushions: bool) -> Result<Vec<Placed>, String> {
    let h = &d.heights;
    let sample = sampler(d.columns, d.size);
    let mut sites = Vec::new();
    let mut visits = 0u64;
    let mut reserve = |count: u64| {
        visits = visits.saturating_add(count);
        if visits > 16_777_216 {
            Err("too many riparian candidates")
        } else {
            Ok(())
        }
    };
    let mut put = |kind, p: Vec3, up: Vec3, scale: [f32; 3], angle: f32, tags| {
        if sites.len() == 65536 {
            return Err("more than 65536 riparian instances");
        }
        sites.push(Placed {
            kind,
            at: p.as_dvec3().to_array(),
            rotation: (quat_from_rotation_arc(Vec3::Y, up) * quat_from_axis_angle(Vec3::Y, angle))
                .to_array(),
            scale,
            tags,
        });
        Ok(())
    };
    let mut occupied = BTreeSet::new();
    for river in &d.rivers {
        let s = river.stations.as_chunks::<9>().0;
        let falls: BTreeSet<_> = river.falls.iter().map(|&i| i as usize).collect();
        // Visit plunge rims first, before the adjoining reach claims them.
        for i in falls
            .iter()
            .copied()
            .chain((0..s.len() - 1).filter(|i| !falls.contains(i)))
        {
            let (a, b) = (s[i], s[i + 1]);
            let end = Vec2::new(b[0], b[2]);
            let pool = falls.contains(&i);
            let start = if pool { end } else { Vec2::new(a[0], a[2]) };
            let delta = end - start;
            let boulders = d.blocks.as_ref().map_or(0.46, |b| 0.16 * b.size);
            for (kind, pitch) in [(1, boulders), (0, d.gravel_spacing)] {
                let blocks = d.blocks.as_ref().filter(|_| kind == 1);
                let belt = match blocks {
                    Some(b) => b.width,
                    None if pool => 2.3,
                    None => 1.1,
                };
                let reach = a[3].max(b[3]) * 0.5 + belt;
                let lo = ((start.min(end) - Vec2::splat(reach)).max(Vec2::ZERO) / pitch)
                    .floor()
                    .as_ivec2();
                let hi = ((start.max(end) + Vec2::splat(reach)).min(d.size) / pitch)
                    .ceil()
                    .as_ivec2();
                let span = (hi - lo).max(og_core::glam::IVec2::ZERO);
                if span.min_element() == 0 {
                    continue;
                }
                reserve(span.x as u64 * span.y as u64)?;
                for z in lo.y..hi.y {
                    for x in lo.x..hi.x {
                        let key = og_core::hash::hash_words([
                            d.seed.into(),
                            kind as u64,
                            x as u64,
                            z as u64,
                        ]);
                        let mut rng = Rng::new(og_core::hash::mix64(key) as u32);
                        let p = Vec2::new(
                            x as f32 + rng.range_f32(0., 1.),
                            z as f32 + rng.range_f32(0., 1.),
                        ) * pitch;
                        if p.cmpge(d.size).any() {
                            continue;
                        }
                        // An end cap must not claim the next segment's
                        // centreline as a low-velocity outer bank.
                        if !pool && i + 2 < s.len() && !falls.contains(&(i + 1)) {
                            let next = Vec2::new(s[i + 2][0], s[i + 2][2]) - end;
                            if (p - end).dot(delta.normalize_or_zero() + next.normalize_or_zero())
                                > 0.
                            {
                                continue;
                            }
                        }
                        let t = if pool {
                            1.
                        } else {
                            ((p - start).dot(delta) / delta.length_squared().max(1e-8))
                                .clamp(0., 1.)
                        };
                        let dist = p.distance(start + t * delta);
                        let lerp = |k: usize| a[k] + t * (b[k] - a[k]);
                        let radius = 0.5 * lerp(3);
                        let bank = dist - radius;
                        if bank > belt {
                            continue;
                        }
                        let (y, normal) = sample(p, h);
                        let depth = lerp(1) - y;
                        let highest = if pool { 1.4f32 } else { 0.88 };
                        let highest = blocks.map_or(highest, |b| highest.max(b.width));
                        let steepest = if kind == 1 { 0.26 } else { 0.46 };
                        // Loose blocks lie no steeper than some fifty degrees.
                        if normal.y < blocks.map_or(steepest, |_| 0.64)
                            || depth < -highest
                            || depth > 0.85
                        {
                            continue;
                        }
                        if !occupied.insert((kind, x, z)) {
                            continue;
                        }
                        let rim = if pool {
                            (1. - (bank - 0.55).abs() / 1.8).max(0.)
                        } else {
                            0.
                        };
                        if pool && dist < radius * 0.72 {
                            continue;
                        }
                        let speed = lerp(5) * (1. - 0.76 * (dist / radius).min(1.));
                        let shear = (speed * speed / 5.).min(1.);
                        let patch = perlin2(d.seed, p.x * 1.7, p.y * 1.7);
                        let toe =
                            (1. - bank.abs() / 0.72).max(0.) * (1. - depth.abs() / 0.85).max(0.);
                        let chance = if let Some(b) = blocks {
                            // The current keeps the middle of the channel clear.
                            let ashore = smoothstep(-0.35 * radius, 0., bank);
                            let near = 1. - smoothstep(0.3, 1., bank / b.width);
                            b.cover * ashore * near * (1. + 0.8 * patch)
                        } else if kind == 1 {
                            0.04 + 0.5 * rim + 0.21 * shear + 0.56 * toe
                        } else {
                            (0.64 + patch - 0.39 * bank.abs() + 0.55 * rim) * (1. - 0.88 * shear)
                        };
                        if rng.range_f32(0., 1.) >= chance {
                            continue;
                        }
                        let width = if let Some(b) = blocks {
                            let u = rng.range_f32(0., 1.);
                            b.size * (0.15 + 0.85 * u * u * u)
                        } else if kind == 1 {
                            rng.range_f32(0.24, 0.89) * (0.82 + rim * 0.44 + 0.38 * toe)
                        } else if !cushions {
                            // Fine fragments dominate by count. Fast reaches winnow
                            // the fines, leaving a coarser lag on the exposed bed.
                            let u = rng.range_f32(0., 1.);
                            let lag =
                                (0.78 + 0.65 * patch + 0.72 * shear + 0.17 * rim).clamp(0.46, 1.65);
                            (0.004 + 0.047 * u * u + 0.103 * u * u * u * u * u * u) * lag
                        } else {
                            rng.range_f32(0.026, 0.14) * (1. + shear * 0.95)
                        };
                        let thick = width
                            * if kind == 0 && !cushions {
                                rng.range_f32(0.19, 0.52)
                            } else {
                                rng.range_f32(0.38, 0.79)
                            };
                        // A boulder has settled past its widest, or a gap
                        // would show all round its foot; none lies where the
                        // ground under its rim falls away from it.
                        let stands = if kind == 1 { -BEDDED } else { 0.09 };
                        let at = Vec3::new(p.x, y, p.y) + normal * (thick * stands);
                        let hangs = |off: Vec2| {
                            let (x, z) = (off.x * width, off.y * width);
                            let rim = at.y - (x * normal.x + z * normal.z) / normal.y;
                            rim - sample((p + off * width).clamp(Vec2::ZERO, d.size), h).0
                                > 0.5 * thick
                        };
                        if kind == 1
                            && [Vec2::X, Vec2::Y]
                                .iter()
                                .any(|&v| hangs(v * 0.4) || hangs(v * -0.4))
                        {
                            continue;
                        }
                        let variant = (key % u64::from(d.gravel_variants)) as u16;
                        let wetness = if kind == 0 && !cushions {
                            let freeboard = 0.59 * normal.y * thick - depth;
                            (255. * (1. - smoothstep(0., 0.19, freeboard))).round() as u32
                        } else {
                            0
                        };
                        put(
                            if kind == 0 && variant != 0 {
                                variant + 3
                            } else {
                                kind
                            },
                            at,
                            // A block lies more level than the bank, bedded
                            // in it on the uphill side.
                            blocks.map_or(normal, |_| {
                                let lean = Vec3::new(
                                    rng.range_f32(-0.2, 0.2),
                                    0.,
                                    rng.range_f32(-0.2, 0.2),
                                );
                                (normal.lerp(Vec3::Y, 0.6) + lean).normalize()
                            }),
                            [width, thick, width * rng.range_f32(0.58, 0.98)],
                            rng.range_f32(0., std::f32::consts::TAU),
                            wetness,
                        )?;
                    }
                }
            }
        }
    }
    let mut rng = Rng::new(d.seed);
    for c in &d.cliffs {
        let (vertices, tail) = c.mesh.positions.as_chunks::<3>();
        let (tris, rest) = c.mesh.indices.as_chunks::<3>();
        if !tail.is_empty()
            || !rest.is_empty()
            || c.mesh
                .positions
                .iter()
                .any(|x| !x.is_finite() || x.abs() > 1e6)
            || c.mesh.indices.iter().any(|&i| i as usize >= vertices.len())
        {
            return Err("invalid riparian face".into());
        }
        let Some(wet) = &d.seepage else { continue };
        let rock = crate::riverbed::surface(&c.mesh);
        for tri in tris {
            let hollow = tri.map(|i| rock.hollows[rock.ids[i as usize]]);
            let [a, b, c] = tri.map(|i| Vec3::from(vertices[i as usize]));
            let cross = (b - a).cross(c - a);
            let Some(normal) = cross.try_normalize() else {
                continue;
            };
            if normal.y < -0.12 {
                continue;
            }
            let count = (cross.length() * 132. + rng.range_f32(0., 1.)) as u64;
            reserve(count)?;
            for _ in 0..count {
                let u = rng.range_f32(0., 1.).sqrt();
                let v = rng.range_f32(0., 1.);
                let p = a.lerp(b.lerp(c, v), u);
                if p.xz().min_element() < 0.
                    || p.xz().cmpgt(d.size).any()
                    || p.y + 0.045 < sample(p.xz(), h).0
                {
                    continue;
                }
                let seep = sample(p.xz(), wet).0;
                if seep <= 0. {
                    continue;
                }
                // Vertical drainage streaks intersect horizontal ledges.
                let streak = perlin3(d.seed, p.x * 2.4, p.y * 0.24, p.z * 2.4);
                let growth = seep
                    * (0.34
                        + 1.9 * streak
                        + normal.y * 0.5
                        + 0.38 * perlin3(d.seed ^ 91, p.x * 6., p.y * 8., p.z * 6.));
                if rng.range_f32(0., 1.) > growth {
                    continue;
                }
                // Ferns root where soil gathers: in the seams at the back of
                // a ledge, thinly on its open top, and in stands, as spores
                // take where one plant already keeps the rock damp.
                let seam = hollow[0] + u * (hollow[1] + v * (hollow[2] - hollow[1]) - hollow[0]);
                let soil = smoothstep(0.05, 0.4, seam) + 0.02 * smoothstep(0.6, 0.95, normal.y);
                let stand = smoothstep(-0.05, 0.3, perlin3(d.seed ^ 57, p.x * 0.8, p.y, p.z * 0.8));
                let chance = 0.18 * soil * (0.08 + 0.92 * stand);
                if normal.y > 0.42 && rng.range_f32(0., 1.) < chance {
                    let up = normal.lerp(Vec3::Y, 0.62).normalize();
                    let root = p - normal * 0.015;
                    // Draw first: a drowned site must not move the others.
                    let scale = [rng.range_f32(0.28, 0.78); 3];
                    let angle = rng.range_f32(0., std::f32::consts::TAU);
                    if !submerged(d, root) {
                        put(3, root, up, scale, angle, 0)?;
                    }
                } else if cushions {
                    let w = rng.range_f32(0.045, 0.21);
                    put(
                        2,
                        p,
                        normal,
                        [w, w * 0.14, w * 0.74],
                        rng.range_f32(0., std::f32::consts::TAU),
                        0,
                    )?;
                }
            }
        }
    }
    Ok(sites)
}
