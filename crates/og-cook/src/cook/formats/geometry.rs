//! Structured geometry calls the existing rendering and modelling kernels.
//! Model operands are supplied by the import graph, never reopened from disk.
use crate::cook::source_schemas::{desc::Desc, reflected::Reflected, world::geometry as input};
use glam::{DQuat, DVec2, DVec3, Vec3};
use og_api::wire;
use og_core::form::Form;
use og_shape::generators::{self as shape, Mesh, Mirror, Placement};

pub(crate) type Models<'a> = dyn Fn(&str, Option<&str>) -> Result<Mesh, String> + 'a;

pub(crate) fn placement<M>(value: Option<&Reflected<M>>) -> Result<Placement, String> {
    let Some(value) = value else {
        return Ok(Placement::default());
    };
    let fields = value.fields();
    let vector = |key, default: DVec3| {
        fields.get(key).map_or(default, |v| {
            let v = v.as_array().expect("checked reflected vector");
            DVec3::new(
                v[0].as_f64().unwrap(),
                v[1].as_f64().unwrap(),
                v[2].as_f64().unwrap(),
            )
        })
    };
    let quaternion = match fields.get("quaternion") {
        None => DQuat::IDENTITY,
        Some(v) => {
            let q = v.as_array().expect("checked reflected quaternion");
            let q = DQuat::from_xyzw(
                q[0].as_f64().unwrap(),
                q[1].as_f64().unwrap(),
                q[2].as_f64().unwrap(),
                q[3].as_f64().unwrap(),
            );
            if q.length_squared() < 1e-12 {
                return Err("transform.quaternion is not a rotation (zero length)".into());
            }
            q.normalize()
        }
    };
    Ok(Placement {
        position: vector("position", DVec3::ZERO),
        quaternion,
        scale: vector("scale", DVec3::ONE),
    })
}

/// A part's mirror as og-shape reads it.
pub(crate) fn mirror(value: Option<&Desc<wire::MirrorAxis>>) -> Mirror {
    let axis = value.map_or(wire::MirrorAxis::None, |m| m.0);
    Mirror {
        x: axis == wire::MirrorAxis::X,
        y: axis == wire::MirrorAxis::Y,
        z: axis == wire::MirrorAxis::Z,
    }
}

fn placed(
    value: &input::PlacedGeometry,
    models: &Models<'_>,
    made: (f64, Form),
) -> Result<Mesh, String> {
    shape::merge(&[shape::Part {
        mesh: &build_at(&value.geometry, models, made)?,
        placement: placement(value.transform.as_ref())?,
        mirror: mirror(value.mirror.as_ref()),
    }])
}

fn path(value: &Desc<wire::CurveDesc>) -> Result<og_timeline::Path, String> {
    let c = &value.0;
    og_timeline::Path::new(og_timeline::PathDesc {
        points: c.points.clone(),
        kind: match c.kind {
            wire::PathKind::CatmullRom => og_timeline::PathKind::CatmullRom,
            wire::PathKind::Bezier => og_timeline::PathKind::Bezier,
            wire::PathKind::Linear => og_timeline::PathKind::Linear,
        },
        closed: c.closed,
        tension: c.tension,
    })
}

fn sample(path: &og_timeline::Path, t: f64) -> (DVec3, DVec3) {
    let s = path.sample(t as f32);
    (s.position.as_dvec3(), s.tangent.as_dvec3())
}

fn contour(commands: &[input::Path2Command]) -> shape::Path2 {
    use input::Path2Command::*;
    let mut p = shape::Path2::new();
    for command in commands {
        match command {
            MoveTo([x, y]) => {
                p.move_to(*x, *y);
            }
            LineTo([x, y]) => {
                p.line_to(*x, *y);
            }
            QuadraticCurveTo([cx, cy, x, y]) => {
                p.quadratic_curve_to(*cx, *cy, *x, *y);
            }
            BezierCurveTo([ax, ay, bx, by, x, y]) => {
                p.bezier_curve_to(DVec2::new(*ax, *ay), DVec2::new(*bx, *by), *x, *y);
            }
            SplineThru(points) | Points(points) => {
                let points: Vec<_> = points.iter().copied().map(DVec2::from_array).collect();
                if matches!(command, Points(_)) {
                    p.set_from_points(&points);
                } else {
                    p.spline_thru(&points);
                }
            }
            Arc(a) | AbsArc(a) => {
                let [x, y] = a.center;
                if matches!(command, Arc(_)) {
                    p.arc(x, y, a.radius, a.start, a.end, a.clockwise);
                } else {
                    p.absarc(x, y, a.radius, a.start, a.end, a.clockwise);
                }
            }
            Ellipse(a) | AbsEllipse(a) => {
                let c = DVec2::from_array(a.center);
                let r = DVec2::from_array(a.radii);
                if matches!(command, Ellipse(_)) {
                    p.ellipse(c, r, a.start, a.end, a.clockwise, a.rotation);
                } else {
                    p.absellipse(c, r, a.start, a.end, a.clockwise, a.rotation);
                }
            }
            ClosePath => {
                p.close_path();
            }
        }
    }
    p
}

fn shapes(
    values: Option<&[input::Shape]>,
    divisions: u32,
    default: &[[f64; 2]],
) -> Vec<shape::ShapePoints> {
    match values {
        None | Some([]) => vec![shape::ShapePoints {
            points: default.iter().copied().map(DVec2::from_array).collect(),
            holes: Vec::new(),
        }],
        Some(values) => values
            .iter()
            .map(|s| {
                shape::Shape {
                    path: contour(&s.commands),
                    holes: s.holes.iter().map(|c| contour(c)).collect(),
                }
                .extract_points(divisions)
            })
            .collect(),
    }
}

fn from_render(m: og_render_data::MeshData) -> Mesh {
    Mesh {
        positions: m.vertices.iter().map(|v| v.position).collect(),
        normals: m.vertices.iter().map(|v| v.normal).collect(),
        uvs: m.vertices.iter().map(|v| v.uv).collect(),
        colors: if m.vertices.iter().any(|v| v.color != [1.0; 4]) {
            m.vertices.iter().map(|v| v.color).collect()
        } else {
            Vec::new()
        },
        tangents: if m.vertices.iter().any(|v| v.tangent[3] != 0.0) {
            m.vertices.iter().map(|v| v.tangent).collect()
        } else {
            Vec::new()
        },
        indices: m.indices,
    }
}

/// A cooked vertex holds its colour in 0..1 and would cut the rest off,
/// turning its hue.
fn storable(colors: &[f32]) -> Result<(), String> {
    let out = |c: &&f32| !(0.0..=1.0).contains(*c);
    let Some(first) = colors.iter().position(|c| out(&c)) else {
        return Ok(());
    };
    let most = colors.iter().copied().fold(0.0, f32::max);
    let brighter = if most > 1.0 {
        format!(
            "; for brighter, divide them all by {most} and multiply the material's `color` by it"
        )
    } else {
        String::new()
    };
    Err(format!(
        "colors[{first}] is {}: a cooked model's vertex colours lie in 0..1, and {} of these {} do not{brighter}",
        colors[first],
        colors.iter().filter(out).count(),
        colors.len(),
    ))
}

pub(crate) fn build(
    value: &input::Geometry,
    models: &Models<'_>,
    form: Form,
) -> Result<Mesh, String> {
    build_at(value, models, (1.0, form))
}

/// Rebuild authored geometry at a face-budget factor in the look's form,
/// keeping the same floors as the model cook. Terrain uses the unscaled entry above.
pub(crate) fn build_at(
    value: &input::Geometry,
    models: &Models<'_>,
    (detail, form): (f64, Form),
) -> Result<Mesh, String> {
    use input::Geometry::*;
    use og_render_data::geometry::primitives as primitive;
    let scaled = |n: u32, floor: u32| {
        if detail >= 1.0 {
            n
        } else {
            ((f64::from(n) * detail).round() as u32).clamp(floor.min(n), n)
        }
    };
    let subdivisions = |n: u32| scaled(n + 1, 1) - 1;
    // og.render's own limit on a segment count.
    let segments = |n: u32, floor: u32| scaled(n.min(1 << 16), floor);
    // physics, dynamic and joins are run-time flags only: collision is owned by the
    // consuming model or terrain pipeline.
    macro_rules! repeat { ($($kind:ident),+ $(,)?) => { match value {
        ModelGeometry(d) => d.uv_repeat,
        SdfGeometry(d) => d.uv_repeat,
        BufferGeometry(_) => None,
        $($kind(d) => Some(d.0.uv_repeat.to_array())),+
    } }; }
    let repeat = repeat!(
        BoxGeometry,
        PlaneGeometry,
        SphereGeometry,
        CylinderGeometry,
        ConeGeometry,
        CapsuleGeometry,
        TorusGeometry,
        RingGeometry,
        CircleGeometry,
        TubeGeometry,
        ShapeGeometry,
        ExtrudeGeometry,
        LatheGeometry,
        PolyhedronGeometry,
        RockGeometry,
        IcosahedronGeometry,
        DodecahedronGeometry,
        OctahedronGeometry,
        TetrahedronGeometry,
        SweepGeometry,
        CsgGeometry,
        MergeGeometries
    );
    let mut mesh = match value {
        ModelGeometry(d) => models(&d.source.id, d.node.as_deref())?,
        SdfGeometry(d) => super::sdf::mesh(d, detail)?,
        BufferGeometry(Desc(d, ())) => {
            storable(d.colors.as_deref().unwrap_or_default())?;
            from_render(og_render_data::geometry::buffer_geometry(
                &og_render_data::geometry::BufferAttributes {
                    positions: &d.positions,
                    normals: d.normals.as_deref(),
                    uvs: d.uvs.as_deref(),
                    colors: d.colors.as_deref(),
                    tangents: d.tangents.as_deref(),
                    indices: d.indices.as_deref(),
                    crease: d.crease,
                },
            )?)
        }
        BoxGeometry(Desc(d, ())) => {
            let size = Vec3::new(d.width, d.height, d.depth);
            let mut mesh = og_render_data::shapes::cuboid(size);
            og_render_data::shapes::tile_cuboid(&mut mesh, size, d.tile);
            from_render(mesh)
        }
        PlaneGeometry(Desc(d, ())) => {
            from_render(og_render_data::shapes::plane_xy(d.width, d.height))
        }
        SphereGeometry(Desc(d, ())) => {
            let mut mesh = og_render_data::shapes::sphere(
                segments(d.width_segments, 5),
                segments(d.height_segments, 3),
            );
            for vertex in &mut mesh.vertices {
                for c in &mut vertex.position {
                    *c *= d.radius * 2.0;
                }
            }
            from_render(mesh)
        }
        CylinderGeometry(Desc(d, ())) => from_render(primitive::cylinder(&primitive::Cylinder {
            radius_top: d.radius_top,
            radius_bottom: d.radius_bottom,
            height: d.height,
            radial_segments: segments(d.radial_segments, 5),
            height_segments: segments(d.height_segments, 1),
            open_ended: d.open_ended,
            theta_start: d.theta_start,
            theta_length: d.theta_length,
        })),
        ConeGeometry(Desc(d, ())) => from_render(primitive::cone(
            d.radius,
            d.height,
            segments(d.radial_segments, 5),
            segments(d.height_segments, 1),
            d.open_ended,
        )),
        CapsuleGeometry(Desc(d, ())) => from_render(primitive::capsule(
            d.radius,
            d.height,
            segments(d.cap_segments, 1),
            segments(d.radial_segments, 5),
            segments(d.height_segments, 1),
        )),
        TorusGeometry(Desc(d, ())) => from_render(primitive::torus(
            d.radius,
            d.tube,
            segments(d.radial_segments, 3),
            segments(d.tubular_segments, 6),
            d.arc,
        )),
        RingGeometry(Desc(d, ())) => from_render(primitive::ring(
            d.inner_radius,
            d.outer_radius,
            segments(d.theta_segments, 5),
            segments(d.phi_segments, 1),
            d.theta_start,
            d.theta_length,
        )),
        CircleGeometry(Desc(d, ())) => from_render(primitive::circle(
            d.radius,
            segments(d.segments, 5),
            d.theta_start,
            d.theta_length,
        )),
        TubeGeometry(Desc(d, cook)) => {
            let t = segments(d.tubular_segments, 6);
            let n = segments(d.radial_segments, 5);
            from_render(match &cook.path {
                None => {
                    if d.points.len() < 2 {
                        return Err(format!(
                            "a tube needs at least two points or a path, got {} point(s)",
                            d.points.len()
                        ));
                    }
                    primitive::tube(&d.points, t, d.radius, n, d.closed)
                }
                Some(curve) => {
                    let p = path(curve)?;
                    primitive::tube_along(
                        |t| {
                            let s = p.sample(t);
                            (s.position, s.tangent)
                        },
                        t,
                        d.radius,
                        n,
                        p.desc().closed,
                    )
                }
            })
        }
        ShapeGeometry(Desc(d, cook)) => shape::shape_geometry(&shapes(
            cook.shapes.as_deref(),
            segments(d.curve_segments, 2),
            &[[0.0, 0.5], [-0.5, -0.5], [0.5, -0.5]],
        )),
        ExtrudeGeometry(Desc(d, cook)) => {
            let shapes = shapes(
                cook.shapes.as_deref(),
                segments(d.curve_segments, 2),
                &[[0.5, 0.5], [-0.5, 0.5], [-0.5, -0.5], [0.5, -0.5]],
            );
            let thickness = f64::from(d.bevel_thickness);
            let options = shape::Extrude {
                depth: f64::from(d.depth),
                steps: segments(d.steps, 1),
                bevel_enabled: d.bevel_enabled,
                bevel_thickness: thickness,
                bevel_size: d.bevel_size.map_or(thickness - 0.1, f64::from),
                bevel_offset: f64::from(d.bevel_offset),
                bevel_segments: segments(d.bevel_segments, 1),
            };
            match &cook.extrude_path {
                None => shape::extrude(&shapes, &options, None),
                Some(curve) => {
                    let p = path(curve)?;
                    shape::extrude(
                        &shapes,
                        &options,
                        Some(&shape::extrude::ExtrudePath {
                            sample: &|t| sample(&p, t),
                            closed: p.desc().closed,
                        }),
                    )
                }
            }
        }
        LatheGeometry(Desc(d, ())) => {
            // No points: three.js's default profile.
            let points = if d.points.is_empty() {
                shape::Lathe::default().points
            } else if d.points.len() < 2 {
                return Err(format!(
                    "a lathe needs at least two points, got {}",
                    d.points.len()
                ));
            } else {
                d.points.iter().map(|p| p.as_dvec2()).collect()
            };
            shape::lathe(&shape::Lathe {
                points,
                segments: segments(d.segments, 5),
                phi_start: f64::from(d.phi_start),
                phi_length: f64::from(d.phi_length),
            })
        }
        PolyhedronGeometry(Desc(d, ())) => {
            if d.indices.is_empty() {
                return Err("a polyhedron needs at least one face (indices)".into());
            }
            shape::polyhedron(&shape::Polyhedron {
                vertices: d.vertices.iter().map(|&v| f64::from(v)).collect(),
                indices: d.indices.clone(),
                radius: f64::from(d.radius),
                detail: subdivisions(d.detail.min(64)),
            })?
        }
        RockGeometry(Desc(d, ())) => shape::rock(&og_generation::rock(d, form))?,
        IcosahedronGeometry(Desc(d, ())) => {
            shape::icosahedron(f64::from(d.radius), subdivisions(d.detail.min(64)))
        }
        DodecahedronGeometry(Desc(d, ())) => {
            shape::dodecahedron(f64::from(d.radius), subdivisions(d.detail.min(64)))
        }
        OctahedronGeometry(Desc(d, ())) => {
            shape::octahedron(f64::from(d.radius), subdivisions(d.detail.min(64)))
        }
        TetrahedronGeometry(Desc(d, ())) => {
            shape::tetrahedron(f64::from(d.radius), subdivisions(d.detail.min(64)))
        }
        SweepGeometry(Desc(d, cook)) => {
            let p = path(&cook.path)?;
            let keys = |v: &[wire::SweepKey]| {
                v.iter()
                    .map(|k| shape::Key {
                        t: f64::from(k.t),
                        value: f64::from(k.value),
                    })
                    .collect()
            };
            shape::sweep(
                &shape::Sweep {
                    section: contour(&cook.section).get_points(segments(d.curve_segments, 2)),
                    steps: segments(d.steps, 6),
                    scale: keys(&d.scale),
                    twist: keys(&d.twist),
                    caps: d.caps,
                },
                &shape::extrude::ExtrudePath {
                    sample: &|t| sample(&p, t),
                    closed: p.desc().closed,
                },
            )?
        }
        CsgGeometry(Desc(d, cook)) => {
            let op = match d.op {
                wire::CsgOp::Union => og_shape::boolean::CsgOp::Union,
                wire::CsgOp::Subtract => og_shape::boolean::CsgOp::Subtract,
                wire::CsgOp::Intersect => og_shape::boolean::CsgOp::Intersect,
            };
            og_shape::boolean::csg(
                &placed(&cook.a, models, (detail, form))?,
                Placement::default(),
                &placed(&cook.b, models, (detail, form))?,
                Placement::default(),
                op,
            )?
        }
        MergeGeometries(Desc(_, cook)) => {
            let meshes = cook
                .parts
                .iter()
                .map(|v| placed(v, models, (detail, form)))
                .collect::<Result<Vec<_>, _>>()?;
            shape::merge(
                &meshes
                    .iter()
                    .map(|mesh| shape::Part {
                        mesh,
                        placement: Placement::default(),
                        mirror: Mirror::default(),
                    })
                    .collect::<Vec<_>>(),
            )?
        }
    };
    if let Some([u, v]) = repeat {
        for uv in &mut mesh.uvs {
            uv[0] *= u;
            uv[1] *= v;
        }
    }
    if mesh.indices.is_empty() || mesh.positions.iter().flatten().any(|x| !x.is_finite()) {
        return Err("geometry must contain triangles and finite positions".into());
    }
    Ok(mesh)
}
