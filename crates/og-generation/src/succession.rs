use crate::edit::edit_shape;
use crate::place::{index, pack};
use og_api::wire::{self, SuccessionDesc, SuccessionLeaves, SuccessionResult};
use og_worldgen::place::{Band, Ground, density};
use og_worldgen::succession::{Disturbance, Form, Leaves, Species, Stand, grow, reach};
use og_worldgen::{Field, Lattice, Region};

pub fn og_procgen_succession(desc: Option<&[u8]>) -> Result<SuccessionResult, String> {
    let d: SuccessionDesc = wire::decode(desc, "desc")?;
    let region = Region {
        start: [index(d.start_x, "startX")?, index(d.start_z, "startZ")?],
        size: [d.columns, d.rows],
        halo: d.halo.min(4096),
    };
    let lattice = Lattice {
        spacing: [d.spacing_x, d.spacing_z],
    };
    if !lattice.spacing.iter().all(|s| s.is_finite() && *s > 0.0) || d.columns < 2 || d.rows < 2 {
        return Err("spacingX and spacingZ must be above 0, columns and rows at least 2".into());
    }
    let samples = region.len();
    if !d.heights.is_empty() && d.heights.len() != samples
        || !d.fields.len().is_multiple_of(samples)
    {
        return Err(format!(
            "heights and each field hold {samples} samples, the region and its halo"
        ));
    }
    let field = |data: &[f32]| Field {
        region,
        data: data.to_vec(),
    };
    let height = (!d.heights.is_empty()).then(|| field(&d.heights));
    let given: Vec<Field<f32>> = d.fields.chunks_exact(samples).map(field).collect();
    let (mut species, disturbances, run) = succession(&d, [0.0, 0.0])?;
    let mut habitats = Vec::new();
    for (i, s) in d.species.iter().enumerate() {
        let of = |name: &str| format!("species[{i}].{name}");
        let mut terms = Vec::with_capacity(s.habitat.len());
        for b in &s.habitat {
            let Some(on) = given.get(b.field as usize) else {
                return Err(format!(
                    "{}: field {} is not among the {} given",
                    of("habitat"),
                    b.field,
                    given.len()
                ));
            };
            let band = Band {
                min: b.min,
                max: b.max,
                fade: b.fade,
            };
            terms.push((on, band));
        }
        if !terms.is_empty() {
            species[i].habitat = Some(habitats.len());
            habitats.push(density(region, &terms)?);
        }
    }
    let refs: Vec<&Field<f32>> = habitats.iter().collect();
    let ground = Ground {
        lattice,
        region,
        height: height.as_ref(),
        fields: &refs,
    };
    let plants = grow(&ground, &species, &disturbances, &run)?;
    let placed: Vec<_> = plants.iter().map(|p| p.placed).collect();
    let packed = pack(
        &placed,
        [d.start_x * d.spacing_x, 0.0, d.start_z * d.spacing_z],
        reach(&species, &run),
    );
    Ok(SuccessionResult {
        instances: packed.instances,
        count: packed.count,
        reach: packed.reach,
        species: plants.iter().map(|p| p.species).collect(),
        ages: plants.iter().map(|p| p.age).collect(),
        sizes: plants.iter().map(|p| p.size).collect(),
        light: plants.iter().map(|p| p.light).collect(),
        dead: plants.iter().map(|p| p.dead.unwrap_or(-1.0)).collect(),
    })
}

/// What grows, what befalls it and how long, as `d` says, its places moved
/// by `offset`; every species' habitat is left to whoever has its fields.
pub fn succession(
    d: &SuccessionDesc,
    offset: [f64; 2],
) -> Result<(Vec<Species>, Vec<Disturbance>, Stand), String> {
    let within = |name: &str, value: f32, low: f32, high: f32| {
        if (low..=high).contains(&value) {
            Ok(value)
        } else {
            Err(format!("{name} is {value}; it goes from {low} to {high}"))
        }
    };
    let kind = |name: String, kind: u32| {
        u16::try_from(kind).map_err(|_| format!("{name}: kind {kind} is past 65535"))
    };
    let mut species = Vec::with_capacity(d.species.len());
    for (i, s) in d.species.iter().enumerate() {
        let of = |name: &str| format!("species[{i}].{name}");
        if s.forms.is_empty() || !s.forms.is_sorted_by(|a, b| a.from < b.from) {
            return Err(format!("{} needs one or more, smallest first", of("forms")));
        }
        species.push(Species {
            forms: (s.forms.iter())
                .map(|f| {
                    Ok(Form {
                        from: f.from,
                        kind: kind(of("forms"), f.kind)?,
                        size: within(&of("forms size"), f.size, 0.01, 1.0)?,
                    })
                })
                .collect::<Result<_, String>>()?,
            snag: s.snag.map(|k| kind(of("snag"), k)).transpose()?,
            log: s.log.map(|k| kind(of("log"), k)).transpose()?,
            stump: s.stump.map(|k| kind(of("stump"), k)).transpose()?,
            tags: s.tags,
            habitat: None,
            crown: within(&of("crown"), s.crown, 0.05, 32.0)?,
            height: within(&of("height"), s.height, 0.01, 200.0)?,
            growth: within(&of("growth"), s.growth, 0.1, 1000.0)?,
            life: within(&of("life"), s.life, 0.5, 1e4)?,
            shade: within(&of("shade"), s.shade, 0.0, 1.0)?,
            seeds: within(&of("seeds"), s.seeds, 0.0, 1000.0)?,
            arrival: within(&of("arrival"), s.arrival, 0.0, 1.0)?,
            spread: within(&of("spread"), s.spread, 0.1, 64.0)?,
            scale: [
                within(&of("minScale"), s.min_scale, 0.0, 1e4)?,
                within(&of("maxScale"), s.max_scale, 0.0, 1e4)?,
            ],
            align: within(&of("align"), s.align, 0.0, 1.0)?,
            tilt: within(&of("tilt"), s.tilt, 0.0, 90.0)?.to_radians(),
            sink: within(&of("sink"), s.sink, 0.0, 1.0)?,
        });
    }
    let mut disturbances = Vec::with_capacity(d.disturbances.len());
    for (i, x) in d.disturbances.iter().enumerate() {
        let of = |name: &str| format!("disturbances[{i}].{name}");
        if let Some(k) = x.species.iter().find(|k| **k as usize >= species.len()) {
            return Err(format!("{}: there is no species {k}", of("species")));
        }
        disturbances.push(Disturbance {
            year: within(&of("year"), x.year, 0.0, 1e9)?,
            area: x.area.as_ref().map(|a| edit_shape(a, offset)),
            share: within(&of("share"), x.share, 0.0, 1.0)?,
            sizes: [
                within(&of("minSize"), x.min_size, 0.0, 1.0)?,
                within(&of("maxSize"), x.max_size, 0.0, 1.0)?,
            ],
            species: x.species.clone(),
            leaves: match x.leaves {
                SuccessionLeaves::Standing => Leaves::Standing,
                SuccessionLeaves::Fallen => Leaves::Fallen,
                SuccessionLeaves::Stumps => Leaves::Stumps,
                SuccessionLeaves::Nothing => Leaves::Nothing,
            },
            heading: x.azimuth.map(f32::to_radians),
        });
    }
    let run = Stand {
        seed: d.seed,
        years: within("years", d.years, 0.0, 2000.0)?,
        step: within("step", d.step, 0.1, 50.0)?,
        decay: within("decay", d.decay, 0.0, 1000.0)?,
    };
    if run.years / run.step > 1000.0 {
        return Err("years / step is past 1000 steps".into());
    }
    Ok((species, disturbances, run))
}
