use og_api::wire::{self, WeatheringDesc, WeatheringResult};
use og_core::glam::{Vec2, Vec3};
use og_worldgen::weathering::{Shelter, Surface, VERTICES, VIEWS, Weathering, weather};

/// The mesh's triangles, if they name vertices it has and those are places.
pub(crate) fn mesh(
    what: &str,
    positions: &[f32],
    indices: &[u32],
) -> Result<(Vec<Vec3>, Vec<[u32; 3]>), String> {
    let (at, rest) = positions.as_chunks::<3>();
    let (triangles, odd) = indices.as_chunks::<3>();
    if at.is_empty() || triangles.is_empty() || !rest.is_empty() || !odd.is_empty() {
        return Err(format!(
            "{what} needs positions of x y z and indices of whole triangles"
        ));
    }
    if at.len() > VERTICES || indices.iter().any(|&i| i as usize >= at.len()) {
        return Err(format!(
            "{what}: indices name vertices from 0 to {}, at most {VERTICES}",
            at.len() - 1
        ));
    }
    if positions.iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
        return Err(format!(
            "{what}.positions must be finite and within 1000 km"
        ));
    }
    Ok((at.iter().map(|&p| p.into()).collect(), triangles.to_vec()))
}

pub fn og_procgen_weathering(desc: Option<&[u8]>) -> Result<WeatheringResult, String> {
    let d: WeatheringDesc = wire::decode(desc, "desc")?;
    let (positions, triangles) = mesh("desc", &d.positions, &d.indices)?;
    let count = positions.len();
    let numbers = [
        ("step", d.step, 0.0, 1e6),
        ("years", d.years, 0.0, 1e4),
        ("latitude", d.latitude, -90.0, 90.0),
        ("azimuth", d.azimuth, -1e4, 1e4),
        ("rain", d.rain, 0.0, 1.0),
        ("slant.x", d.slant.x, -20.0, 20.0),
        ("slant.y", d.slant.y, -20.0, 20.0),
        ("ground", d.ground, -1e6, 1e6),
        ("splash", d.splash, 0.0, 1e6),
        ("fadeYears", d.fade_years, 0.0, 1e9),
        ("rustYears", d.rust_years, 0.0, 1e9),
        ("stainYears", d.stain_years, 0.0, 1e9),
        ("mossYears", d.moss_years, 0.0, 1e9),
        ("mossCover", d.moss_cover, 0.0, 1.0),
        ("patch", d.patch, 1e-3, 1e6),
        ("patchiness", d.patchiness, 0.0, 1.0),
    ];
    for (name, value, low, high) in numbers {
        if !(low..=high).contains(&value) {
            return Err(format!(
                "desc.{name} is {value}; it goes from {low} to {high}"
            ));
        }
    }
    let normals: Vec<Vec3> = match &d.normals {
        Some(n) if n.len() == 3 * count => (n.as_chunks::<3>().0.iter())
            .map(|&n| Vec3::from(n).try_normalize())
            .collect::<Option<_>>()
            .ok_or("desc.normals holds one of no direction")?,
        Some(_) => return Err("desc.normals must hold x y z per vertex".into()),
        None => {
            let mut sum = vec![Vec3::ZERO; count];
            for t in &triangles {
                let [a, b, c] = t.map(|v| positions[v as usize]);
                for &v in t {
                    sum[v as usize] += (b - a).cross(c - a);
                }
            }
            sum.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
        }
    };
    let uvs: Vec<Vec2> = match &d.uvs {
        Some(uv) if uv.len() == 2 * count => {
            uv.as_chunks::<2>().0.iter().map(|&v| v.into()).collect()
        }
        Some(_) => return Err("desc.uvs must hold u v per vertex".into()),
        None => vec![Vec2::ZERO; count],
    };
    let bared = match d.bared.len() {
        0 => vec![d.years; count],
        n if n == count && d.bared.iter().all(|v| *v >= 0.0) => d.bared,
        _ => return Err("desc.bared must hold a number of years, 0 or more, per vertex".into()),
    };
    let mut shelters = Vec::with_capacity(d.shelters.len());
    for (i, s) in d.shelters.iter().enumerate() {
        let what = format!("desc.shelters[{i}]");
        let (at, triangles) = mesh(&what, &s.positions, &s.indices)?;
        if s.gone.is_nan() || s.gone < 0.0 {
            return Err(format!("{what}.gone must be 0 or more years"));
        }
        shelters.push(Shelter {
            corners: (triangles.iter())
                .map(|t| t.map(|v| at[v as usize]))
                .collect(),
            gone: s.gone,
        });
    }
    let mut times: Vec<f32> = shelters.iter().map(|s| s.gone).collect();
    times.retain(|gone| *gone > 0.0);
    times.sort_by(f32::total_cmp);
    times.dedup();
    if times.len() > 8 {
        return Err("desc.shelters went at more than eight different times".into());
    }
    let mut surface = Surface {
        positions,
        normals,
        uvs,
        triangles,
        bared,
        springs: Vec::new(),
    };
    if d.step > 0.0 {
        surface = surface.split(d.step).ok_or_else(|| {
            let step = d.step;
            format!("desc.step {step} splits the mesh past {VERTICES} vertices")
        })?;
    }
    let out = weather(
        &surface,
        &shelters,
        &Weathering {
            seed: d.seed,
            years: d.years,
            latitude: d.latitude,
            azimuth: d.azimuth,
            rain: d.rain,
            slant: d.slant,
            ground: d.ground,
            splash: d.splash,
            fade: d.fade_years,
            rust: d.rust_years,
            stain: d.stain_years,
            moss: d.moss_years,
            moss_cover: d.moss_cover,
            patch: d.patch,
            patchiness: d.patchiness,
        },
    )
    .map_err(|n| {
        format!("desc has {n} places to look out from, past {VIEWS}: age it in parts, the others as shelters")
    })?;
    let tints = [
        (&out.fade, d.tints.fade),
        (&out.rust, d.tints.rust),
        (&out.stain, d.tints.stain),
        (&out.moss, d.tints.moss),
    ];
    let mut colors = Vec::with_capacity(3 * surface.positions.len());
    for v in 0..surface.positions.len() {
        // What comes later lies over what came before.
        let color = tints.iter().fold(Vec3::ONE, |under, (done, tint)| {
            under.lerp(Vec3::new(tint.r, tint.g, tint.b), done[v])
        });
        colors.extend(color.to_array());
    }
    let flat = |v: &[Vec3]| v.iter().flat_map(|v| v.to_array()).collect();
    Ok(WeatheringResult {
        positions: flat(&surface.positions),
        normals: flat(&surface.normals),
        uvs: surface.uvs.iter().flat_map(|v| v.to_array()).collect(),
        indices: surface.triangles.into_iter().flatten().collect(),
        colors,
        sun: out.sun,
        rain: out.rain,
        runoff: out.runoff,
        damp: out.damp,
        fade: out.fade,
        rust: out.rust,
        stain: out.stain,
        moss: out.moss,
    })
}
