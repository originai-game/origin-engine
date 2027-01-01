//! Buffer geometry, primitives and procedural modelling calls.

use super::*;
use crate::world::assets::numbers::{self, Place};

mod sprite_stack;

pub fn og_render_sprite_stack_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    let d = wire::decode(desc, "desc")?;
    make(world, sprite_stack::mesh(d)?, false, false)
}

// ── geometry ────────────────────────────────────────────────────────────────

/// Adds a made geometry: drawn, and (`physics`) a Collider.mesh.
fn make(
    world: u32,
    mesh: og_render::MeshData,
    physics: bool,
    dynamic: bool,
) -> Result<u64, String> {
    let physics = physics && !mesh.indices.is_empty();
    let style = format!("made physics {physics} dynamic {dynamic}");
    let number = match place_geometry(world, &mesh, &style)? {
        Place::Held(i) => return Ok(assets::handle(i)),
        Place::New(number) => number,
    };
    let handle = add_geometry(world, mesh, physics, number)?;
    let eng = engine(world)?;
    let mut rs = eng.render.borrow_mut();
    let index = index_of(handle as f64).expect("just made");
    if dynamic {
        rs.geo.dynamic.insert(index);
    }
    if physics {
        rs.geo.physics.insert(index);
    }
    Ok(handle)
}

/// A large ground is a hundred megabytes in each form it passes through
/// (`desc`, its arrays, the mesh): each is freed once the next is made.
pub fn og_render_buffer_geometry(
    world: u32,
    desc: Option<impl std::ops::Deref<Target = [u8]>>,
) -> Result<u64, String> {
    let d: wire::BufferGeometryDesc = crate::host::wire::decode(desc.as_deref(), "desc")?;
    drop(desc);
    let mesh = mesh_of_desc(&d)?;
    let (physics, dynamic, joins) = (d.physics, d.dynamic, d.joins);
    drop(d);
    let handle = make(world, mesh, physics, dynamic)?;
    if joins {
        join(world, handle)?;
    }
    Ok(handle)
}

/// Marks a geometry as rock: it runs into other rock where the two touch
/// (`crate::present::seam`).
fn join(world: u32, handle: u64) -> Result<(), String> {
    let eng = engine(world)?;
    let mut rs = eng.render.borrow_mut();
    let mesh = index_of(handle as f64).and_then(|i| rs.geometries.get(i).copied());
    if let Some(mesh) = mesh {
        rs.scene.join_mesh(mesh);
    }
    Ok(())
}

/// `og.render.destroyGeometry`: frees a geometry made at run time: the
/// renderer's mesh and buffers, its raycast BVH and its physics mesh.
pub fn og_render_destroy_geometry(world: u32, geometry: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let h = geometry as u64;
    let made = eng
        .assets
        .borrow()
        .made
        .get(&h)
        .is_some_and(|names| names.iter().any(|(c, _)| *c == "Geometry"));
    let index = index_of(geometry)
        .filter(|&i| {
            let rs = eng.render.borrow();
            made && rs.geometries.get(i).is_some_and(|m| rs.scene.contains_mesh(*m))
        })
        .ok_or_else(|| {
            format!(
                "{geometry} is not a geometry made at run time (or it was destroyed); a loaded model's go with its bundle (og.load.release)"
            )
        })?;
    refuse(&eng, index)?;
    if !numbers::later(
        &eng,
        "og.render.destroyGeometry",
        numbers::Kind::Geometry,
        index,
    )? {
        free(&eng, index);
    }
    Ok(())
}

/// Refuses while a record names geometry `index`.
pub(crate) fn refuse(eng: &Engine, index: usize) -> Result<(), String> {
    crate::world::assets::refuse_named(
        eng,
        "og.render.destroyGeometry",
        "geometry",
        &["Geometry"],
        &[assets::handle(index)],
    )
}

/// Frees geometry `index`, one made at run time.
pub(crate) fn free(eng: &Engine, index: usize) {
    let h = assets::handle(index);
    {
        let mut rs = eng.render.borrow_mut();
        let mesh = rs.geometries[index];
        super::forget_mesh(&mut rs, mesh);
        rs.scene.remove_mesh(mesh);
        rs.geo.dynamic.remove(&index);
        rs.geo.physics.remove(&index);
        rs.geo.grooms.remove(&index);
        rs.convex_planes.remove(&h);
        rs.trimesh_bvhs.remove(&h);
    }
    let mut st = eng.state.borrow_mut();
    st.physics_meshes.remove(&h);
    if let Some(physics) = &st.physics {
        physics.remove_mesh(h);
    }
}

pub fn og_render_update_geometry(
    world: u32,
    geometry: f64,
    desc: Option<impl std::ops::Deref<Target = [u8]>>,
) -> Result<(), String> {
    let eng = engine(world)?;
    let d: wire::BufferGeometryDesc = crate::host::wire::decode(desc.as_deref(), "desc")?;
    drop(desc);
    let index = index_of(geometry).ok_or_else(|| format!("{geometry} is not a geometry"))?;
    let mesh_data = mesh_of_desc(&d)?;
    drop(d);
    {
        let rs = eng.render.try_borrow_inputs().expect("render state");
        let meshes = TickMeshes {
            scene: rs.submitted_frame().map_or(&rs.scene, |f| f.scene),
            next: &rs.deferred_meshes,
        };
        let mesh = (rs.geometries.get(index))
            .and_then(|m| meshes.mesh(*m))
            .ok_or_else(|| format!("geometry {geometry} is not alive"))?;
        if !rs.geo.dynamic.contains(&index) {
            return Err(format!(
                "geometry {geometry} is static: make it with og.render.bufferGeometry({{ dynamic: true }}) to update it"
            ));
        }
        numbers::rewriting(&eng, index, || numbers::Was::Geometry(mesh.clone()));
    }
    rewrite(&eng, index, mesh_data)?;
    numbers::changed(&eng, index);
    Ok(())
}

/// Gives geometry `index`, a dynamic one, another mesh: drawn, and its
/// physics mesh. A frame being drawn keeps the one it has, and the next one
/// takes this (`RenderState::deferred_meshes`).
pub(crate) fn rewrite(
    eng: &Engine,
    index: usize,
    mesh_data: og_render::MeshData,
) -> Result<(), String> {
    let physics = {
        let mut rs = eng.render.try_borrow_inputs().expect("render state");
        let handle = rs.geometries[index];
        let physics = rs.geo.physics.contains(&index) && !mesh_data.indices.is_empty();
        let for_physics = physics.then(|| super::modules::mesh_of(&mesh_data));
        if rs.submitted_frame().is_some() {
            rs.deferred_meshes
                .insert(handle.index(), (handle, mesh_data));
        } else {
            rs.scene.set_mesh(handle, mesh_data);
        }
        // Several meshes that waited for one frame share a revision.
        rs.geo.bvh.remove(&handle.index());
        rs.geo.bounds.remove(&handle.index());
        for_physics
    };
    if let Some(m) = physics {
        super::modules::set_mesh(eng, assets::handle(index), m)?;
    }
    Ok(())
}

pub fn og_render_set_geometry_foliage(
    world: u32,
    geometry: f64,
    desc: &[u8],
) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let d: Option<wire::GeometryFoliageDesc> = crate::host::wire::decode(Some(desc), "desc")?;
        let index = index_of(geometry).ok_or_else(|| format!("{geometry} is not a geometry"))?;
        let mut rs = eng.render.borrow_mut();
        let handle = *rs
            .geometries
            .get(index)
            .ok_or_else(|| format!("geometry {geometry} is not alive"))?;
        let vertices = rs
            .scene
            .mesh(handle)
            .ok_or_else(|| format!("geometry {geometry} is not alive"))?
            .vertices
            .len();
        let foliage = d.map(|d| foliage_of(d, vertices)).transpose()?;
        if !rs.scene.set_mesh_foliage(handle, foliage) {
            return Err(format!(
                "geometry {geometry} takes no foliage: it is skinned, morphed or a simulation's surface"
            ));
        }
        numbers::changed(&eng, index);
        Ok(())
    })()
}

/// og-render's foliage for a geometry of `vertices` vertices from `d`
/// (og.render.setGeometryFoliage), with the full plant's fitted crown.
fn foliage_of(
    d: wire::GeometryFoliageDesc,
    vertices: usize,
) -> Result<og_render::meshlet::MeshFoliage, String> {
    for (k, a) in [("pivots", &d.pivots), ("anchors", &d.anchors)] {
        if a.len() != vertices * 4 {
            return Err(format!(
                "{k} has {} numbers for {vertices} vertices (4 a vertex)",
                a.len()
            ));
        }
    }
    let row = |a: &[f32], i: usize| [a[4 * i], a[4 * i + 1], a[4 * i + 2], a[4 * i + 3]];
    let crown = d.crown.as_ref();
    let colour = |c: &wire::Color| [c.r, c.g, c.b];
    let f = og_render::meshlet::MeshFoliage {
        vertices: (0..vertices)
            .map(|i| og_render::foliage::FoliageVertex {
                branch: row(&d.pivots, i),
                leaf: row(&d.anchors, i),
            })
            .collect(),
        top: d.top,
        canopy_center: crown.map_or(glam::Vec3::ZERO, |c| c.centre),
        leaves: d.leaves,
        // Wood sheds nothing: a season shrinks every vertex it is given to.
        season: if d.leaves {
            og_render::foliage::LeafSeason {
                season: d.season.season,
                autumn_color: colour(&d.season.autumn_color),
                autumn_color2: colour(&d.season.autumn_color2),
                shift: d.season.season_shift,
                bloom: d.season.bloom,
                after_flowers: d.season.after_flowers,
                litter: match d.season.bloom > 0.0 {
                    true => og_render::foliage::LeafLitter::PETAL,
                    false => og_render::foliage::LeafLitter::PLAIN,
                },
            }
        } else {
            og_render::foliage::LeafSeason::EVERGREEN
        },
        crown: crown.map_or(glam::Vec3::ZERO, |c| c.half_extent),
        extinction: crown.map_or(0.0, |c| c.extinction),
        crown_reach: match crown {
            None => Default::default(),
            Some(c) => og_render::crown::CrownReach(
                c.reach
                    .as_slice()
                    .try_into()
                    .map_err(|_| "crown.reach needs six radii")?,
            ),
        },
        albedo: crown.map_or(glam::Vec3::ZERO, |c| colour(&c.albedo).into()),
        coverage: crown.map_or(1.0, |c| c.coverage),
        moss: d
            .moss
            .as_ref()
            .map_or(glam::Vec3::ZERO, |c| colour(c).into()),
        level_scales: Vec::new(),
    };
    f.validate(vertices)?;
    Ok(f)
}

pub fn og_render_geometry_info(
    world: u32,
    geometry: f64,
) -> Result<crate::host::wire::GeometryInfo, String> {
    (|| {
        let eng = engine(world)?;
        let index = index_of(geometry).ok_or_else(|| format!("{geometry} is not a geometry"))?;
        let rs = eng.render.borrow();
        let mesh = rs
            .geometries
            .get(index)
            .and_then(|h| rs.scene.mesh(*h))
            .ok_or_else(|| format!("geometry {geometry} is not alive"))?;
        let i = geo::info(mesh);
        Ok(wire::GeometryInfo {
            vertices: i.vertices,
            triangles: i.triangles,
            min: i.min,
            max: i.max,
            bed: i.bed,
            girth: i.girth,
            dynamic: rs.geo.dynamic.contains(&index),
        })
    })()
}

/// `v` (field `k`), refused unless finite and at least 0.
pub(super) fn size(v: f32, k: &str) -> Result<f32, String> {
    if !(v.is_finite() && v >= 0.0) {
        return Err(format!("{k} must be finite and at least 0, got {v}"));
    }
    Ok(v)
}

/// `v` (field `k`), refused unless finite.
fn angle(v: f32, k: &str) -> Result<f32, String> {
    if !v.is_finite() {
        return Err(format!("{k} must be finite, got {v}"));
    }
    Ok(v)
}

/// A segment count, at least `min` and at most 65536.
fn segments(n: u32, min: u32) -> u32 {
    n.min(1 << 16).max(min)
}

/// A three.js primitive's desc: its `uvRepeat`.
trait Primitive {
    fn uv_repeat(&self) -> Vec2;
}

macro_rules! primitive_desc {
    ($($t:ident),*) => {$(
        impl Primitive for wire::$t {
            fn uv_repeat(&self) -> Vec2 {
                self.uv_repeat
            }
        }
    )*};
}

primitive_desc!(
    CylinderGeometryDesc,
    ConeGeometryDesc,
    CapsuleGeometryDesc,
    TorusGeometryDesc,
    RingGeometryDesc,
    CircleGeometryDesc,
    TubeGeometryDesc
);

/// A three.js primitive, made with its desc's `uvRepeat`.
fn primitive<D: wire::FromWire + Default + Primitive>(
    world: u32,
    desc: Option<&[u8]>,
    build: impl FnOnce(D) -> Result<og_render::MeshData, String>,
) -> Result<u64, String> {
    (|| {
        let d: D = wire::decode(desc, "desc")?;
        let repeat = d.uv_repeat();
        let mut mesh = build(d)?;
        uv_repeat(repeat, &mut mesh)?;
        make(world, mesh, true, false)
    })()
}

pub fn og_render_cylinder_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    primitive(world, desc, |d: wire::CylinderGeometryDesc| {
        Ok(geo::primitives::cylinder(&geo::primitives::Cylinder {
            radius_top: size(d.radius_top, "radiusTop")?,
            radius_bottom: size(d.radius_bottom, "radiusBottom")?,
            height: size(d.height, "height")?,
            radial_segments: segments(d.radial_segments, 3),
            height_segments: segments(d.height_segments, 1),
            open_ended: d.open_ended,
            theta_start: angle(d.theta_start, "thetaStart")?,
            theta_length: angle(d.theta_length, "thetaLength")?,
        }))
    })
}

pub fn og_render_cone_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    primitive(world, desc, |d: wire::ConeGeometryDesc| {
        Ok(geo::primitives::cone(
            size(d.radius, "radius")?,
            size(d.height, "height")?,
            segments(d.radial_segments, 3),
            segments(d.height_segments, 1),
            d.open_ended,
        ))
    })
}

pub fn og_render_capsule_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    primitive(world, desc, |d: wire::CapsuleGeometryDesc| {
        Ok(geo::primitives::capsule(
            size(d.radius, "radius")?,
            size(d.height, "height")?,
            segments(d.cap_segments, 1),
            segments(d.radial_segments, 3),
            segments(d.height_segments, 1),
        ))
    })
}

pub fn og_render_torus_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    primitive(world, desc, |d: wire::TorusGeometryDesc| {
        Ok(geo::primitives::torus(
            size(d.radius, "radius")?,
            size(d.tube, "tube")?,
            segments(d.radial_segments, 2),
            segments(d.tubular_segments, 3),
            angle(d.arc, "arc")?,
        ))
    })
}

pub fn og_render_ring_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    primitive(world, desc, |d: wire::RingGeometryDesc| {
        Ok(geo::primitives::ring(
            size(d.inner_radius, "innerRadius")?,
            size(d.outer_radius, "outerRadius")?,
            segments(d.theta_segments, 3),
            segments(d.phi_segments, 1),
            angle(d.theta_start, "thetaStart")?,
            angle(d.theta_length, "thetaLength")?,
        ))
    })
}

pub fn og_render_circle_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    primitive(world, desc, |d: wire::CircleGeometryDesc| {
        Ok(geo::primitives::circle(
            size(d.radius, "radius")?,
            segments(d.segments, 3),
            angle(d.theta_start, "thetaStart")?,
            angle(d.theta_length, "thetaLength")?,
        ))
    })
}

pub fn og_render_tube_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    primitive(world, desc, |d: wire::TubeGeometryDesc| {
        if d.path != 0 {
            let h = d.path;
            let p = super::timeline::path_of(world, h).ok_or_else(|| {
                format!("desc.path {h} is not a live path (og.path.create or og.path.find)")
            })?;
            return Ok(geo::primitives::tube_along(
                |u| {
                    let s = p.sample(u);
                    (s.position, s.tangent)
                },
                segments(d.tubular_segments, 1),
                size(d.radius, "radius")?,
                segments(d.radial_segments, 3),
                p.desc().closed,
            ));
        }
        let points = finite_points(d.points, "points")?;
        if points.len() < 2 {
            return Err(format!(
                "a tube needs at least two points, got {}",
                points.len()
            ));
        }
        Ok(geo::primitives::tube(
            &points,
            segments(d.tubular_segments, 1),
            size(d.radius, "radius")?,
            segments(d.radial_segments, 3),
            d.closed,
        ))
    })
}

// ── procedural modelling (og-shape) ─────────────────────────────────────────

/// An og-shape mesh as the renderer holds one; missing tangents are
/// generated by the renderer where a normal map needs them.
pub(crate) fn mesh_data(m: og_shape::generators::Mesh) -> og_render::MeshData {
    let vertices = (0..m.positions.len())
        .map(|i| og_render::Vertex {
            position: m.positions[i],
            normal: m.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]),
            uv: m.uvs.get(i).copied().unwrap_or([0.0; 2]),
            color: m.colors.get(i).copied().unwrap_or([1.0; 4]),
            tangent: m.tangents.get(i).copied().unwrap_or([0.0; 4]),
        })
        .collect();
    og_render::MeshData {
        vertices,
        indices: m.indices,
    }
}

/// A live geometry's mesh, as og-shape reads one (colours only when some
/// vertex is not white).
fn geom_of(world: u32, geometry: f64, what: &str) -> Result<og_shape::generators::Mesh, String> {
    let eng = engine(world)?;
    let index = index_of(geometry).ok_or_else(|| format!("{what} {geometry} is not a geometry"))?;
    let rs = eng.render.borrow();
    let mesh = rs
        .geometries
        .get(index)
        .and_then(|h| rs.scene.mesh(*h))
        .ok_or_else(|| format!("{what} {geometry} is not alive"))?;
    let v = &mesh.vertices;
    let colored = v.iter().any(|x| x.color != [1.0; 4]);
    Ok(og_shape::generators::Mesh {
        positions: v.iter().map(|x| x.position).collect(),
        normals: v.iter().map(|x| x.normal).collect(),
        uvs: v.iter().map(|x| x.uv).collect(),
        colors: if colored {
            v.iter().map(|x| x.color).collect()
        } else {
            Vec::new()
        },
        tangents: v.iter().map(|x| x.tangent).collect(),
        indices: mesh.indices.clone(),
    })
}

/// A procedural geometry's desc: the fields every one carries.
trait Made {
    /// `uvRepeat`, `physics`, `dynamic`.
    fn made(&self) -> (Vec2, bool, bool);
}

macro_rules! made {
    ($($t:ident),*) => {$(
        impl Made for wire::$t {
            fn made(&self) -> (Vec2, bool, bool) {
                (self.uv_repeat, self.physics, self.dynamic)
            }
        }
    )*};
}

made!(
    ShapeGeometryDesc,
    ExtrudeGeometryDesc,
    LatheGeometryDesc,
    PolyhedronGeometryDesc,
    RockGeometryDesc,
    SolidGeometryDesc,
    SweepGeometryDesc,
    CsgGeometryDesc,
    MergeGeometriesDesc
);

/// A procedural geometry: built from its desc, refused when it holds no
/// triangle, made with the desc's `uvRepeat`, `physics` and `dynamic`.
fn generated<D: wire::FromWire + Default + Made>(
    world: u32,
    desc: Option<&[u8]>,
    build: impl FnOnce(&D) -> Result<og_shape::generators::Mesh, String>,
) -> Result<u64, String> {
    (|| {
        let d: D = wire::decode(desc, "desc")?;
        let mesh = build(&d)?;
        if mesh.indices.is_empty() {
            return Err("the geometry made holds no triangle".into());
        }
        if mesh.positions.iter().flatten().any(|x| !x.is_finite()) {
            return Err("the geometry made holds a position that is not finite".into());
        }
        let mut data = mesh_data(mesh);
        let (repeat, physics, dynamic) = d.made();
        if !repeat.is_finite() {
            return Err(format!("uvRepeat must be finite, got {repeat}"));
        }
        og_render::shapes::repeat_uv(&mut data, repeat);
        make(world, data, physics, dynamic)
    })()
}

/// Points as og-shape reads them, refused when one is not finite.
fn dvec2s(points: &[Vec2], what: &str) -> Result<Vec<DVec2>, String> {
    if let Some(i) = points.iter().position(|p| !p.is_finite()) {
        return Err(format!("{what}[{i}] is not a finite point"));
    }
    Ok(points.iter().map(|p| p.as_dvec2()).collect())
}

/// A ShapePoints as og-shape reads one.
fn shape_points(
    s: &wire::ShapePoints,
    what: &str,
) -> Result<og_shape::generators::ShapePoints, String> {
    Ok(og_shape::generators::ShapePoints {
        points: dvec2s(&s.shape, &format!("{what}.shape"))?,
        holes: s
            .holes
            .iter()
            .enumerate()
            .map(|(i, h)| dvec2s(h, &format!("{what}.holes[{i}]")))
            .collect::<Result<_, _>>()?,
    })
}

/// The refusal of an og.Shape or og.Path2 that crossed as a handle: the
/// TypeScript runtime flattens them to points (geom.ts).
fn unflattened(what: &str) -> String {
    format!("{what}: an og.Shape or og.Path2 crosses as its points (ShapePoints); got a number")
}

/// ShapeGeometryDesc.shapes and ExtrudeGeometryDesc.shapes as they read.
type Shapes =
    wire::OneOf<u32, wire::OneOf<Vec<u32>, wire::OneOf<Vec<Vec2>, Vec<wire::ShapePoints>>>>;

/// `shapes` (`desc.shapes`): the outline's points or a list of ShapePoints,
/// as the TypeScript runtime sends an og.Shape, a list of them or points;
/// absent, `default`.
fn shapes_of(
    shapes: &Option<Shapes>,
    default: &[[f64; 2]],
) -> Result<Vec<og_shape::generators::ShapePoints>, String> {
    use wire::OneOf::{A, B};
    match shapes {
        None => Ok(vec![og_shape::generators::ShapePoints {
            points: default.iter().map(|p| DVec2::new(p[0], p[1])).collect(),
            holes: Vec::new(),
        }]),
        Some(A(_)) => Err(unflattened("desc.shapes")),
        Some(B(A(list))) if list.is_empty() => Ok(Vec::new()),
        Some(B(A(_))) => Err(unflattened("desc.shapes")),
        Some(B(B(A(points)))) => Ok(vec![og_shape::generators::ShapePoints {
            points: dvec2s(points, "desc.shapes")?,
            holes: Vec::new(),
        }]),
        Some(B(B(B(list)))) => list
            .iter()
            .enumerate()
            .map(|(i, s)| shape_points(s, &format!("desc.shapes[{i}]")))
            .collect(),
    }
}

/// A live og.path as og-shape samples one: its point and unit tangent at a
/// fraction of its length.
fn path_sampler(world: u32, h: u64, what: &str) -> Result<Option<Arc<og_timeline::Path>>, String> {
    if h == 0 {
        return Ok(None);
    }
    super::timeline::path_of(world, h)
        .map(Some)
        .ok_or_else(|| format!("{what} {h} is not a live path (og.path.create or og.path.find)"))
}

fn sample_path(p: &og_timeline::Path, t: f64) -> (DVec3, DVec3) {
    let s = p.sample(t as f32);
    (s.position.as_dvec3(), s.tangent.as_dvec3())
}

fn fsize(v: f32, k: &str) -> Result<f64, String> {
    Ok(f64::from(size(v, k)?))
}

fn fnum(v: f64, k: &str) -> Result<f64, String> {
    if !v.is_finite() {
        return Err(format!("{k} must be finite, got {v}"));
    }
    Ok(v)
}

pub fn og_render_shape_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    generated(world, desc, |d: &wire::ShapeGeometryDesc| {
        let shapes = shapes_of(&d.shapes, &[[0.0, 0.5], [-0.5, -0.5], [0.5, -0.5]])?;
        Ok(og_shape::generators::shape_geometry(&shapes))
    })
}

pub fn og_render_extrude_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    generated(world, desc, |d: &wire::ExtrudeGeometryDesc| {
        let shapes = shapes_of(
            &d.shapes,
            &[[0.5, 0.5], [-0.5, 0.5], [-0.5, -0.5], [0.5, -0.5]],
        )?;
        let thickness = fsize(d.bevel_thickness, "bevelThickness")?;
        let o = og_shape::generators::Extrude {
            depth: fsize(d.depth, "depth")?,
            steps: segments(d.steps, 1),
            bevel_enabled: d.bevel_enabled,
            bevel_thickness: thickness,
            bevel_size: fnum(d.bevel_size.map_or(thickness - 0.1, f64::from), "bevelSize")?,
            bevel_offset: fnum(f64::from(d.bevel_offset), "bevelOffset")?,
            bevel_segments: segments(d.bevel_segments, 1),
        };
        let path = path_sampler(world, d.extrude_path, "desc.extrudePath")?;
        let sample = |t: f64| sample_path(path.as_deref().expect("a path"), t);
        let along = path
            .as_ref()
            .map(|p| og_shape::generators::extrude::ExtrudePath {
                sample: &sample,
                closed: p.desc().closed,
            });
        Ok(og_shape::generators::extrude(&shapes, &o, along.as_ref()))
    })
}

pub fn og_render_lathe_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    let given = matches!(wire::decode::<wire::WireValue>(desc, "desc")?,
        wire::WireValue::Object(fields) if fields.get("points").is_some_and(|v| !matches!(v, wire::WireValue::Null)));
    generated(world, desc, |d: &wire::LatheGeometryDesc| {
        let mut l = og_shape::generators::Lathe::default();
        // Unset or null, three.js's default profile (the IDL's doc); an
        // empty list is refused below.
        if given {
            l.points = d.points.iter().map(|p| p.as_dvec2()).collect();
            if l.points.iter().any(|p| !p.is_finite()) {
                return Err("points holds a point that is not finite".into());
            }
        }
        if l.points.len() < 2 {
            return Err(format!(
                "a lathe needs at least two points, got {}",
                l.points.len()
            ));
        }
        l.segments = segments(d.segments, 1);
        l.phi_start = fnum(f64::from(d.phi_start), "phiStart")?;
        l.phi_length = fnum(f64::from(d.phi_length), "phiLength")?;
        Ok(og_shape::generators::lathe(&l))
    })
}

pub fn og_render_polyhedron_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    generated(world, desc, |d: &wire::PolyhedronGeometryDesc| {
        if d.vertices.iter().any(|v| !v.is_finite()) {
            return Err("vertices holds something that is not a finite number".into());
        }
        if d.indices.is_empty() {
            return Err("a polyhedron needs at least one face (indices)".into());
        }
        og_shape::generators::polyhedron(&og_shape::generators::Polyhedron {
            vertices: d.vertices.iter().map(|&v| f64::from(v)).collect(),
            indices: d.indices.clone(),
            radius: fsize(d.radius, "radius")?,
            detail: d.detail.min(64),
        })
    })
}

pub fn og_render_rock_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    let handle = generated(world, desc, |d: &wire::RockGeometryDesc| {
        og_shape::generators::rock(&og_generation::rock(d, og_core::form::Form::LIFE))
    })?;
    join(world, handle)?;
    Ok(handle)
}

fn solid(
    world: u32,
    desc: Option<&[u8]>,
    make: fn(f64, u32) -> og_shape::generators::Mesh,
) -> Result<u64, String> {
    generated(world, desc, |d: &wire::SolidGeometryDesc| {
        Ok(make(fsize(d.radius, "radius")?, d.detail.min(64)))
    })
}

pub fn og_render_icosahedron_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    solid(world, desc, og_shape::generators::icosahedron)
}

pub fn og_render_dodecahedron_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    solid(world, desc, og_shape::generators::dodecahedron)
}

pub fn og_render_octahedron_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    solid(world, desc, og_shape::generators::octahedron)
}

pub fn og_render_tetrahedron_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    solid(world, desc, og_shape::generators::tetrahedron)
}

fn keys(list: &[wire::SweepKey]) -> Vec<og_shape::generators::Key> {
    list.iter()
        .map(|x| og_shape::generators::Key {
            t: f64::from(x.t),
            value: f64::from(x.value),
        })
        .collect()
}

pub fn og_render_sweep_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    generated(world, desc, |d: &wire::SweepGeometryDesc| {
        use wire::OneOf::{A, B};
        let path = path_sampler(world, d.path, "desc.path")?
            .ok_or("a sweep needs a path (og.path.create or og.path.find)")?;
        // Its points, or a ShapePoints whose holes are not swept.
        let section = match &d.section {
            None => Vec::new(),
            Some(A(_)) => return Err(unflattened("desc.section")),
            Some(B(A(points))) => dvec2s(points, "desc.section")?,
            Some(B(B(s))) => dvec2s(&s.shape, "desc.section.shape")?,
        };
        let s = og_shape::generators::Sweep {
            section,
            steps: segments(d.steps, 1),
            scale: keys(&d.scale),
            twist: keys(&d.twist),
            caps: d.caps,
        };
        let sample = |t: f64| sample_path(&path, t);
        og_shape::generators::sweep(
            &s,
            &og_shape::generators::extrude::ExtrudePath {
                sample: &sample,
                closed: path.desc().closed,
            },
        )
    })
}

/// A GeometryPart: its geometry's mesh and where it goes.
fn part_of(
    world: u32,
    v: &wire::GeometryPart,
    what: &str,
) -> Result<
    (
        og_shape::generators::Mesh,
        og_shape::generators::Placement,
        og_shape::generators::Mirror,
    ),
    String,
> {
    let mesh = geom_of(world, v.geometry as f64, &format!("{what}.geometry"))?;
    let (p, scale) = (v.position, v.scale);
    if !p.is_finite() || !scale.is_finite() {
        return Err(format!("{what}'s position and scale must be finite"));
    }
    let q = unit(v.quaternion);
    let mirror = v.mirror;
    Ok((
        mesh,
        og_shape::generators::Placement {
            position: p.as_dvec3(),
            quaternion: q.as_dquat(),
            scale: scale.as_dvec3(),
        },
        og_shape::generators::Mirror {
            x: mirror == wire::MirrorAxis::X,
            y: mirror == wire::MirrorAxis::Y,
            z: mirror == wire::MirrorAxis::Z,
        },
    ))
}

/// A part placed and mirrored, as one mesh.
fn placed(
    part: &(
        og_shape::generators::Mesh,
        og_shape::generators::Placement,
        og_shape::generators::Mirror,
    ),
    what: &str,
) -> Result<og_shape::generators::Mesh, String> {
    og_shape::generators::merge(&[og_shape::generators::Part {
        mesh: &part.0,
        placement: part.1,
        mirror: part.2,
    }])
    .map_err(|e| e.replacen("part 0", what, 1))
}

pub fn og_render_csg_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    generated(world, desc, |d: &wire::CsgGeometryDesc| {
        let op = match d.op {
            wire::CsgOp::Union => og_shape::boolean::CsgOp::Union,
            wire::CsgOp::Subtract => og_shape::boolean::CsgOp::Subtract,
            wire::CsgOp::Intersect => og_shape::boolean::CsgOp::Intersect,
        };
        let a = placed(&part_of(world, &d.a, "desc.a")?, "desc.a")?;
        let b = placed(&part_of(world, &d.b, "desc.b")?, "desc.b")?;
        let none = og_shape::generators::Placement::default();
        og_shape::boolean::csg(&a, none, &b, none, op)
    })
}

pub fn og_render_merge_geometries(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    generated(world, desc, |d: &wire::MergeGeometriesDesc| {
        let list = &d.parts;
        if list.is_empty() {
            return Err("mergeGeometries needs at least one part".into());
        }
        let parts = list
            .iter()
            .enumerate()
            .map(|(i, p)| part_of(world, p, &format!("desc.parts[{i}]")))
            .collect::<Result<Vec<_>, _>>()?;
        let refs: Vec<og_shape::generators::Part> = parts
            .iter()
            .map(|(mesh, placement, mirror)| og_shape::generators::Part {
                mesh,
                placement: *placement,
                mirror: *mirror,
            })
            .collect();
        og_shape::generators::merge(&refs)
            .map_err(|e| e.replacen("part ", "desc.parts[", 1).replacen(':', "]:", 1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_leaves_shed_with_the_year() {
        let given = |leaves| {
            let d = wire::GeometryFoliageDesc {
                pivots: vec![0.0; 4],
                anchors: vec![0.0; 4],
                leaves,
                season: wire::LeafSeason {
                    season: 1.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            foliage_of(d, 1).expect("foliage").season.season
        };
        assert_eq!([given(true), given(false)], [1.0, 0.0]);
    }
}
