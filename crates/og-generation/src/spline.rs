use og_api::wire;
use og_core::glam::Vec2;

/// og.procgen's CorridorSection as og-worldgen's (a district's streets
/// and a scatter's road meshes read the same).
pub fn corridor_section(s: &wire::CorridorSection) -> og_worldgen::corridor::Section {
    use og_worldgen::corridor::{Beside, On, Part, Section, Under};
    Section {
        parts: s
            .parts
            .iter()
            .map(|p| Part {
                name: p.name.clone(),
                width: p.width,
                top: [p.top.x, p.top.y],
                layer: p.layer,
                on: match p.on {
                    wire::CorridorOn::All => On::All,
                    wire::CorridorOn::Ground => On::Ground,
                    wire::CorridorOn::Bridge => On::Bridge,
                },
                beside: match p.beside {
                    wire::CorridorBeside::Any => Beside::Any,
                    wire::CorridorBeside::Cut => Beside::Cut,
                    wire::CorridorBeside::Fill => Beside::Fill,
                },
            })
            .collect(),
        clearance: s.clearance,
        under: match s.under {
            wire::CorridorUnder::Level => Under::Level,
            wire::CorridorUnder::Shaped => Under::Shaped,
        },
        cut: s.cut_slope,
        fill: s.fill_slope,
        reach: s.reach,
        round: s.round,
        lower: s.lower,
        raise: s.raise,
    }
}

/// og-worldgen's corridor section on the wire.
pub(super) fn corridor_wire(s: &og_worldgen::corridor::Section) -> wire::CorridorSection {
    use og_worldgen::corridor::{Beside, On, Under};
    wire::CorridorSection {
        parts: s
            .parts
            .iter()
            .map(|p| wire::CorridorPart {
                name: p.name.clone(),
                width: p.width,
                top: Vec2::new(p.top[0], p.top[1]),
                layer: p.layer,
                on: match p.on {
                    On::All => wire::CorridorOn::All,
                    On::Ground => wire::CorridorOn::Ground,
                    On::Bridge => wire::CorridorOn::Bridge,
                },
                beside: match p.beside {
                    Beside::Any => wire::CorridorBeside::Any,
                    Beside::Cut => wire::CorridorBeside::Cut,
                    Beside::Fill => wire::CorridorBeside::Fill,
                },
            })
            .collect(),
        clearance: s.clearance,
        under: match s.under {
            Under::Level => wire::CorridorUnder::Level,
            Under::Shaped => wire::CorridorUnder::Shaped,
        },
        cut_slope: s.cut,
        fill_slope: s.fill,
        reach: s.reach,
        round: s.round,
        lower: s.lower,
        raise: s.raise,
    }
}

/// og.procgen's CorridorVaryDesc as og-worldgen's.
pub fn corridor_vary(v: &wire::CorridorVaryDesc) -> og_worldgen::vary::Vary {
    og_worldgen::vary::Vary {
        seed: v.seed,
        wavelength: v.wavelength,
        width: v.width,
        height: v.height,
        wander: v.wander,
        ragged: v.ragged,
        bend: v.bend,
        climb: v.climb,
        mud: v.mud,
        mud_layer: v.mud_layer,
        rock: v.rock,
        rock_layer: v.rock_layer,
        holes: v.holes,
        hole_length: v.hole_length,
        hole_depth: v.hole_depth,
    }
}

/// og-worldgen's variation on the wire.
pub(super) fn vary_wire(v: &og_worldgen::vary::Vary) -> wire::CorridorVaryDesc {
    wire::CorridorVaryDesc {
        seed: v.seed,
        wavelength: v.wavelength,
        width: v.width,
        height: v.height,
        wander: v.wander,
        ragged: v.ragged,
        bend: v.bend,
        climb: v.climb,
        mud: v.mud,
        mud_layer: v.mud_layer,
        rock: v.rock,
        rock_layer: v.rock_layer,
        holes: v.holes,
        hole_length: v.hole_length,
        hole_depth: v.hole_depth,
    }
}

/// A spline's ground: its lattice and heights.
type SplineGround = (og_worldgen::Lattice, og_worldgen::Field<f32>);

/// A SplineDesc off the wire: the line over its ground, and the ground.
fn spline(
    d: &wire::SplineDesc,
) -> Result<(og_worldgen::spline::Line, Option<SplineGround>), String> {
    use og_timeline::{Path, PathDesc, PathKind};
    use og_worldgen::ground::Ground;
    use og_worldgen::spline::{Height, Line, Profile};
    use og_worldgen::{Field, Lattice, Region};
    let path = Path::new(PathDesc {
        points: d.curve.points.clone(),
        closed: d.curve.closed,
        kind: match d.curve.kind {
            wire::PathKind::CatmullRom => PathKind::CatmullRom,
            wire::PathKind::Bezier => PathKind::Bezier,
            wire::PathKind::Linear => PathKind::Linear,
        },
        tension: d.curve.tension,
    })?;
    let ground = match &d.ground {
        None => None,
        Some(g) => {
            let index = |v, name| crate::place::index(v, &format!("ground.{name}"));
            if !(g.spacing_x.is_finite()
                && g.spacing_x > 0.0
                && g.spacing_z.is_finite()
                && g.spacing_z > 0.0)
            {
                return Err("ground.spacingX and spacingZ must be finite and above 0".into());
            }
            if !(2..=8193).contains(&g.columns) || !(2..=8193).contains(&g.rows) {
                return Err(format!(
                    "ground is {} × {} samples: each side must be 2 to 8193",
                    g.columns, g.rows
                ));
            }
            let region = Region {
                start: [index(g.start_x, "startX")?, index(g.start_z, "startZ")?],
                size: [g.columns, g.rows],
                halo: 0,
            };
            if g.heights.len() != region.len() || g.heights.iter().any(|h| !h.is_finite()) {
                return Err(format!(
                    "ground.heights holds {} values; columns × rows is {} finite metres",
                    g.heights.len(),
                    region.len()
                ));
            }
            Some((
                Lattice {
                    spacing: [g.spacing_x, g.spacing_z],
                },
                Field {
                    region,
                    data: g.heights.clone(),
                },
            ))
        }
    };
    let profile = Profile {
        height: match d.profile.height {
            wire::SplineHeight::Spline => Height::Spline,
            wire::SplineHeight::Ground => Height::Ground,
        },
        smooth: d.profile.smooth,
        grade: d.profile.grade,
        lift: d.profile.lift,
        camber: d.profile.camber,
    };
    let spans = ranges(&d.spans, "spans")?;
    let line = Line::new(
        &path,
        &profile,
        ground
            .as_ref()
            .map(|(lattice, height)| Ground::new(lattice, height)),
        f64::from(d.step),
        &spans,
    )?;
    Ok((line, ground))
}

fn ranges(v: &[Vec2], name: &str) -> Result<Vec<[f64; 2]>, String> {
    v.iter()
        .map(|r| {
            (r.is_finite())
                .then_some([f64::from(r.x), f64::from(r.y)])
                .ok_or_else(|| format!("{name} must be finite"))
        })
        .collect()
}

pub fn og_procgen_spline_conform(
    desc: Option<&[u8]>,
    section: Option<&[u8]>,
) -> Result<wire::SplineConformResult, String> {
    let d: wire::SplineDesc = wire::decode(desc, "desc")?;
    let s: wire::CorridorSection = wire::decode(section, "section")?;
    let (line, ground) = spline(&d)?;
    let (lattice, mut heights) = ground.ok_or("a conform needs the desc's ground")?;
    let mut weight = og_worldgen::Field {
        region: heights.region,
        data: vec![0.0f32; heights.data.len()],
    };
    og_worldgen::corridor::conform(
        &lattice,
        &mut heights,
        Some(&mut weight),
        None,
        &line,
        &corridor_section(&s),
        &ranges(&d.spans, "spans")?,
    )?;
    Ok(wire::SplineConformResult {
        heights: heights.data,
        weight: weight.data,
    })
}

/// og.procgen.splineAlong's desc as og-worldgen's (the cook's road copies
/// read the same).
pub fn spline_along(a: &wire::SplineAlongDesc) -> Result<og_worldgen::spline::Along, String> {
    use og_worldgen::spline::{Along, Facing};
    Ok(Along {
        kind: u16::try_from(a.kind).map_err(|_| format!("kind {} is past 65535", a.kind))?,
        tags: a.tags,
        seed: a.seed,
        spacing: a.spacing,
        from: a.from,
        to: a.to,
        offsets: a.offsets.clone(),
        jitter: a.jitter,
        lateral: a.lateral_jitter,
        chance: a.chance,
        facing: match a.facing {
            wire::SplineFacing::Along => Facing::Along,
            wire::SplineFacing::Outward => Facing::Outward,
            wire::SplineFacing::Inward => Facing::Inward,
            wire::SplineFacing::Random => Facing::Random,
        },
        lean: a.lean,
        scale: [a.min_scale, a.max_scale],
        stretch: a.stretch,
        on_ground: a.on_ground,
        skip: ranges(&a.skip, "skip")?,
    })
}

pub fn og_procgen_spline_along(
    desc: Option<&[u8]>,
    along: Option<&[u8]>,
) -> Result<wire::PlaceResult, String> {
    use og_worldgen::ground::Ground;
    use og_worldgen::spline;
    let d: wire::SplineDesc = wire::decode(desc, "desc")?;
    let a: wire::SplineAlongDesc = wire::decode(along, "along")?;
    let (line, ground) = spline(&d)?;
    let laid = spline::along(
        &line,
        &spline_along(&a)?,
        ground
            .as_ref()
            .map(|(lattice, height)| Ground::new(lattice, height)),
        &|_, _| true,
    )?;
    let origin = ground
        .as_ref()
        .map_or([0.0, 0.0], |(lattice, h)| lattice.position(h.region.start));
    let set = spline::pack(&laid, [origin[0], 0.0, origin[1]]);
    Ok(wire::PlaceResult {
        count: set.instances.len() as u32,
        instances: set.encode()[28..].to_vec(),
        reach: 0.0,
    })
}

pub fn og_procgen_spline_ribbon(
    desc: Option<&[u8]>,
    ribbon: Option<&[u8]>,
) -> Result<wire::SplineMesh, String> {
    use og_worldgen::ground::Ground;
    use og_worldgen::spline::{self, Ribbon};
    let d: wire::SplineDesc = wire::decode(desc, "desc")?;
    let r: wire::SplineRibbonDesc = wire::decode(ribbon, "ribbon")?;
    let (line, ground) = spline(&d)?;
    let mesh = spline::ribbon(
        &line,
        &Ribbon {
            profile: r.profile.iter().map(|p| [p.x, p.y]).collect(),
            u: r.u.clone(),
            u_scale: r.u_scale,
            v_scale: r.v_scale,
            from: f64::from(r.from),
            to: f64::from(r.to),
            drape: r.drape,
            grounded: Vec::new(),
            lift: r.lift,
            follow: ranges(&r.follow, "follow")?,
            widths: ranges(&r.widths, "widths")?,
            v: ranges(&r.v, "v")?,
        },
        ground
            .as_ref()
            .map(|(lattice, height)| Ground::new(lattice, height)),
    )?;
    Ok(wire::SplineMesh {
        positions: mesh.positions,
        normals: mesh.normals,
        uvs: mesh.uvs,
        indices: mesh.indices,
    })
}
