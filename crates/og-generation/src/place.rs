use crate::edit::edit_shape;
use og_api::wire;

/// PlaceEdits as og-worldgen's, positions moved by `offset` metres (the
/// authored frame's origin in the lattice's world frame).
pub fn place_edits(
    edits: &[wire::PlaceEdit],
    offset: [f64; 2],
) -> Result<Vec<og_worldgen::place::Edit>, String> {
    use og_worldgen::place::{Edit, Pin};
    let kinds = |k: &[u32], i: usize| {
        k.iter()
            .map(|&k| u16::try_from(k).map_err(|_| format!("edits[{i}]: kind {k} is past 65535")))
            .collect::<Result<Vec<u16>, String>>()
    };
    edits
        .iter()
        .enumerate()
        .map(|(i, e)| {
            Ok(match e {
                wire::PlaceEdit::Exclude(a) => Edit::Exclude {
                    area: edit_shape(&a.area, offset),
                    kinds: kinds(&a.kinds, i)?,
                },
                wire::PlaceEdit::Include(a) => Edit::Include {
                    area: edit_shape(&a.area, offset),
                    kinds: kinds(&a.kinds, i)?,
                },
                wire::PlaceEdit::Pin(p) => Edit::Pin {
                    pins: p
                        .pins
                        .iter()
                        .map(|q| {
                            Ok(Pin {
                                at: [
                                    f64::from(q.position.x) + offset[0],
                                    f64::from(q.position.y),
                                    f64::from(q.position.z) + offset[1],
                                ],
                                quaternion: q.quaternion.to_array(),
                                scale: q.scale,
                                kind: u16::try_from(q.kind).map_err(|_| {
                                    format!("edits[{i}]: kind {} is past 65535", q.kind)
                                })?,
                                tags: q.tags,
                            })
                        })
                        .collect::<Result<_, String>>()?,
                    area: p.area.as_ref().map(|a| edit_shape(a, offset)),
                    clear: f64::from(p.clear),
                    kinds: kinds(&p.kinds, i)?,
                },
            })
        })
        .collect()
}

pub fn og_procgen_place(desc: Option<&[u8]>) -> Result<wire::PlaceResult, String> {
    let d: wire::PlaceDesc = wire::decode(desc, "desc")?;
    let (placed, reach) = place_sites(&d)?;
    Ok(pack(
        &placed,
        [d.start_x * d.spacing_x, 0., d.start_z * d.spacing_z],
        reach,
    ))
}

/// A lattice index given as a number.
pub(crate) fn index(v: f64, name: &str) -> Result<i64, String> {
    (v.is_finite() && v.fract() == 0.0 && v.abs() <= 9.0e15)
        .then_some(v as i64)
        .ok_or_else(|| format!("{name} must be a whole lattice index, got {v}"))
}

pub(crate) fn place_sites(
    d: &wire::PlaceDesc,
) -> Result<(Vec<og_worldgen::place::Placed>, f64), String> {
    use og_worldgen::place::{self, Band, Cluster, Exclusion, Ground, Layer};
    use og_worldgen::{Field, Lattice, Region};
    let region = Region {
        start: [index(d.start_x, "startX")?, index(d.start_z, "startZ")?],
        size: [d.columns, d.rows],
        halo: d.halo.min(4096),
    };
    let lattice = Lattice {
        spacing: [d.spacing_x, d.spacing_z],
    };
    let samples = region.len();
    if !d.heights.is_empty() && d.heights.len() != samples {
        return Err(format!(
            "heights holds {} samples; the region and its halo are {samples}",
            d.heights.len()
        ));
    }
    if !d.fields.len().is_multiple_of(samples) {
        return Err(format!(
            "fields holds {} values, not a whole number of {samples}-sample fields",
            d.fields.len()
        ));
    }
    let field = |data: &[f32]| Field {
        region,
        data: data.to_vec(),
    };
    let height = (!d.heights.is_empty()).then(|| field(&d.heights));
    let mut fields: Vec<Field<f32>> = d.fields.chunks_exact(samples).map(field).collect();
    let given = fields.len();
    let mut layers = Vec::with_capacity(d.layers.len());
    for (i, l) in d.layers.iter().enumerate() {
        let named = |f: u32| {
            ((f as usize) < given)
                .then_some(f as usize)
                .ok_or_else(|| format!("layer {i}: field {f} is not among the {given} fields"))
        };
        let density = if l.density.is_empty() {
            None
        } else {
            let terms = l
                .density
                .iter()
                .map(|b| {
                    Ok((
                        &fields[named(b.field)?],
                        Band {
                            min: b.min,
                            max: b.max,
                            fade: b.fade,
                        },
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            let made = place::density(region, &terms)?;
            fields.push(made);
            Some(fields.len() - 1)
        };
        let exclude = l
            .exclude
            .iter()
            .map(|e| {
                let points = || {
                    e.points
                        .iter()
                        .map(|p| [f64::from(p.x), f64::from(p.y)])
                        .collect()
                };
                Ok(match e.kind {
                    wire::PlaceExclusionKind::Mask => Exclusion::Mask {
                        field: named(e.field)?,
                        threshold: e.threshold,
                    },
                    wire::PlaceExclusionKind::Circle => {
                        let c = e
                            .points
                            .first()
                            .ok_or_else(|| format!("layer {i}: a circle needs its centre"))?;
                        Exclusion::Circle {
                            centre: [f64::from(c.x), f64::from(c.y)],
                            radius: f64::from(e.size),
                        }
                    }
                    wire::PlaceExclusionKind::Polygon => Exclusion::Polygon { points: points() },
                    wire::PlaceExclusionKind::Path => Exclusion::Path {
                        points: points(),
                        width: f64::from(e.size),
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        layers.push(Layer {
            kind: u16::try_from(l.kind)
                .map_err(|_| format!("layer {i}: kind {} is past 65535", l.kind))?,
            tags: l.tags,
            seed: l.seed,
            density,
            radius: [
                l.radius,
                if l.max_radius > 0.0 {
                    l.max_radius
                } else {
                    l.radius
                },
            ],
            radius_field: l.radius_field.map(named).transpose()?,
            scale_field: l.scale_field.map(named).transpose()?,
            rounds: l.rounds,
            priority: l.priority,
            footprint: l.footprint,
            cluster: (l.cluster_threshold > 0.0).then_some(Cluster {
                scale: l.cluster_scale,
                threshold: l.cluster_threshold,
            }),
            exclude,
            align: l.align,
            scale: [l.min_scale, l.max_scale],
            scale_skew: l.scale_skew,
            jitter: l.scale_jitter,
            tilt: l.tilt.to_radians(),
            sink: l.sink,
            girth: l.girth,
        });
    }
    let refs: Vec<&Field<f32>> = fields.iter().collect();
    let ground = Ground {
        lattice,
        region,
        height: height.as_ref(),
        fields: &refs,
    };
    let placed = place::edit(
        &ground,
        place::place(&ground, &layers)?,
        &place_edits(&d.edits, [0.0, 0.0])?,
    )?;
    Ok((placed, place::reach(&layers)))
}

pub(crate) fn pack(
    placed: &[og_worldgen::place::Placed],
    origin: [f64; 3],
    reach: f64,
) -> wire::PlaceResult {
    let set = og_worldgen::place::pack(placed, origin);
    wire::PlaceResult {
        count: set.instances.len() as u32,
        instances: set.encode()[28..].to_vec(),
        reach,
    }
}
