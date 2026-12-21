//! Surface history is a separate field: a recipe can age the same rock
//! repeatedly without changing its drainage or its original collision grid.
use og_api::wire::{self, WeatherDesc, WeatherResult};
use og_core::math::{exp, smoothstep};
use og_worldgen::{Field, Lattice, Region, analyse};

pub fn og_procgen_weather(desc: Option<&[u8]>) -> Result<WeatherResult, String> {
    let d: WeatherDesc = wire::decode(desc, "desc")?;
    let n = d.heights.len();
    let cols = d.columns as usize;
    if !(2..=4097).contains(&cols)
        || !n.is_multiple_of(cols)
        || !(2..=4097).contains(&(n / cols))
        || n > 4_194_304
        || d.heights.iter().any(|h| h.abs() > 1e6 || !h.is_finite())
        || ![d.spacing.x, d.spacing.y]
            .iter()
            .all(|s| (0.001..=1e5).contains(s))
        || ![d.rain, d.age, d.frost]
            .iter()
            .all(|s| (0. ..=1.).contains(s))
        || !(0. ..=10.).contains(&d.snow)
        || !d.snow_line.is_finite()
        || !d.sun.is_finite()
        || !(1e-8..=1e8).contains(&d.sun.length_squared())
    {
        return Err("invalid weather grid, spacing, sunlight, precipitation or age".into());
    }
    let lattice = Lattice {
        spacing: [d.spacing.x.into(), d.spacing.y.into()],
    };
    let field = Field {
        region: Region {
            start: [0, 0],
            size: [d.columns, (n / cols) as u32],
            halo: 0,
        },
        data: d.heights,
    };
    let water = og_worldgen::terrain::runoff(&lattice, &field);
    let sun = analyse::exposure(&lattice, &field, d.sun.to_array());
    let up = analyse::exposure(&lattice, &field, [0., 1., 0.]);
    let curvature = analyse::curvature(&lattice, &field);
    let mut control = Vec::with_capacity(n * 4);
    let mut moisture = Vec::with_capacity(n);
    let mut heights = field.data;
    for (i, h) in heights.iter_mut().enumerate() {
        let light = sun.data[i].max(0.);
        let hollow = (-curvature.data[i] * 0.25).clamp(-1., 1.);
        let retained = 1. - exp(-d.rain * water[i].sqrt() * (1. - 0.65 * light));
        let damp = (retained * (1. + 0.34 * hollow)).clamp(0., 1.);
        moisture.push(damp);
        let frost = d.frost * damp * (1. - 0.5 * light);
        let worn = d.age * (0.28 * light + 0.46 * (-hollow).max(0.) + frost).min(1.);
        let moss = d.age * damp * (1. - 0.8 * light);
        let snow = d.snow
            * smoothstep(d.snow_line - 1., d.snow_line + 1., *h)
            * smoothstep(0.48, 0.94, up.data[i])
            * (1. - 0.42 * light)
            * (1. + 0.4 * hollow);
        *h += snow;
        let white = (255. * smoothstep(0., 0.055, snow)).round() as u8;
        let green = (f32::from(255 - white) * moss).round() as u8;
        let exposed = (f32::from(255 - white - green) * worn).round() as u8;
        control.extend([255 - white - green - exposed, exposed, green, white]);
    }
    Ok(WeatherResult {
        heights,
        moisture,
        control,
    })
}
