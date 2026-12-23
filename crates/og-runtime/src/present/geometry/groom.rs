//! `og.groom`: coats of hair. The engine keeps each coat's guides beside
//! its geometry and hands the scene its strands after every change.

use super::*;
use og_core::capsule::Capsule;
use og_render::{Groom, GroomForces, GroomStyle, Scalp};

/// A coat, and the skin its scalp follows.
pub(super) struct Coat {
    pub groom: Groom,
    /// The scalp as created.
    scalp: Vec<Vec3>,
    held: Option<Held>,
}

/// Where a scalp lies on a model's primitive.
struct Held {
    model: usize,
    primitive: u32,
    points: Vec<HeldPoint>,
}

/// A scalp vertex: the triangle nearest it at rest, the weights of its corners
/// and the way on to the vertex, in the triangle's frame.
struct HeldPoint {
    corners: [u32; 3],
    weights: Vec3,
    off: Vec3,
}

/// A triangle's first edge, the way across it and its normal.
fn frame([a, b, c]: [Vec3; 3]) -> glam::Mat3 {
    let x = (b - a).normalize_or(Vec3::X);
    let z = x.cross(c - a).normalize_or(x.any_orthonormal_vector());
    glam::Mat3::from_cols(x, z.cross(x), z)
}

impl HeldPoint {
    fn all(scalp: &[Vec3], triangles: &[[u32; 3]], at: &dyn Fn(usize) -> Vec3) -> Vec<Self> {
        let corners: Vec<_> = triangles
            .iter()
            .map(|t| t.map(|v| at(v as usize)))
            .collect();
        let (nodes, order) = og_core::bvh::build(&corners);
        let hold = |&p: &Vec3| {
            let (t, u, v) = og_core::bvh::nearest((&nodes, &order), &corners, p)?;
            let mut held = HeldPoint {
                corners: triangles[t as usize],
                weights: Vec3::new(1.0 - u - v, u, v),
                off: Vec3::ZERO,
            };
            held.off = frame(corners[t as usize]).transpose() * (p - held.at(at));
            Some(held)
        };
        scalp.iter().filter_map(hold).collect()
    }

    fn at(&self, at: &dyn Fn(usize) -> Vec3) -> Vec3 {
        let corners = self.corners.map(|v| at(v as usize));
        glam::Mat3::from_cols_array_2d(&corners.map(|c| c.to_array())) * self.weights
            + frame(corners) * self.off
    }
}

/// The scalp of the coat at `index` as `skin` is posed this tick, in the space
/// of `coat` (its entity in the world). `None` while there is no pose.
fn skinned(
    world: u32,
    index: usize,
    skin: &wire::GroomSkin,
    coat: Option<Mat4>,
) -> Result<Option<Vec<Vec3>>, String> {
    use crate::host::api::component_read_typed;
    let source = skin.entity as f64;
    let model: wire::record::Model = component_read_typed(world, source, "og.Model")?;
    let skeleton: wire::record::Skeleton = component_read_typed(world, source, "og.Skeleton")?;
    let Some(asset) = crate::world::assets::index_of(model.asset as f64) else {
        return Ok(None);
    };
    let place = match coat {
        Some(coat) => coat.inverse() * crate::og_transform_matrix_world(world, source)?,
        None => Mat4::IDENTITY,
    };
    let eng = engine(world)?;
    let entity = og_ecs::Entity::from_bits(skin.entity);
    let part = skin.primitive as usize;
    let posed = |at_rest, place, take: &mut dyn FnMut(&[[u32; 3]], &dyn Fn(usize) -> Vec3)| {
        let of = (asset, skeleton.asset);
        crate::bind::particles::posed(&eng, entity, of, (part, at_rest), place, |s, at| {
            take(&s.triangles, at)
        })
        .transpose()
    };
    let mut rs = eng.render.borrow_mut();
    let Coat { scalp, held, .. } = rs.geo.grooms.get_mut(&index).expect("a coat");
    let same = |h: &Held| (h.model, h.primitive) == (asset, skin.primitive);
    if !held.as_ref().is_some_and(same) {
        let mut points = Vec::new();
        let hold = &mut |t: &[[u32; 3]], at: &dyn Fn(usize) -> Vec3| {
            points = HeldPoint::all(scalp, t, at);
        };
        if posed(true, Mat4::IDENTITY, hold)?.is_none() {
            return Ok(None);
        }
        if points.len() != scalp.len() {
            return Err(format!("primitive {part} of the skin has no triangles"));
        }
        *held = Some(Held {
            model: asset,
            primitive: skin.primitive,
            points,
        });
    }
    let points = &held.as_ref().expect("held above").points;
    let mut surface = Vec::new();
    let drawn = posed(false, place, &mut |_, at| {
        surface = points.iter().map(|p| p.at(at)).collect();
    })?;
    Ok(drawn.map(|()| surface))
}

/// `values` as points, refused unless it holds whole ones.
fn points(values: &[f32], key: &str) -> Result<Vec<Vec3>, String> {
    let (points, rest) = values.as_chunks::<3>();
    if !rest.is_empty() {
        return Err(format!("{key} needs x y z per entry"));
    }
    Ok(points.iter().map(|&p| p.into()).collect())
}

fn optional(values: &Option<Vec<f32>>, key: &str) -> Result<Vec<Vec3>, String> {
    points(values.as_deref().unwrap_or_default(), key)
}

fn scalp_of(d: &wire::BufferGeometryDesc) -> Result<Scalp, String> {
    let positions = points(&d.positions, "positions")?;
    let colors = d.colors.as_deref().unwrap_or_default();
    let channels = colors.len() / positions.len().max(1);
    if !colors.is_empty()
        && (!matches!(channels, 3 | 4) || colors.len() != channels * positions.len())
    {
        return Err("colors needs r g b or r g b a per scalp vertex".into());
    }
    Ok(Scalp {
        indices: match &d.indices {
            Some(indices) => indices.clone(),
            None => (0..positions.len() as u32).collect(),
        },
        colors: colors
            .chunks_exact(channels.max(1))
            .map(|c| Vec3::new(c[0], c[1], c[2]))
            .collect(),
        positions,
    })
}

fn style_of(d: wire::GroomDesc) -> Result<GroomStyle, String> {
    Ok(GroomStyle {
        seed: d.seed,
        guides: d.guides,
        strands: d.strands,
        segments: d.segments,
        length: d.length,
        width: d.width,
        clump: d.clump,
        curl: d.curl,
        turns: d.turns,
        comb: d.comb.unwrap_or(Vec3::ZERO),
        flow: optional(&d.flow, "flow")?,
        lengths: d.lengths.unwrap_or_default(),
        density: d.density.unwrap_or_default(),
        roots: optional(&d.roots, "roots")?,
        edges: optional(&d.edges, "edges")?,
        stiffness: d.stiffness,
        drag: d.drag,
        separation: d.separation,
        tied: d.tied,
    })
}

pub fn og_groom_create(
    world: u32,
    scalp: Option<&[u8]>,
    desc: Option<&[u8]>,
) -> Result<u64, String> {
    let surface: wire::BufferGeometryDesc = wire::decode(scalp, "scalp")?;
    let groom = Groom::new(
        &scalp_of(&surface)?,
        &style_of(wire::decode(desc, "desc")?)?,
    )?;
    let handle = add_geometry(world, mesh_of_desc(&surface)?, false)?;
    let eng = engine(world)?;
    let mut rs = eng.render.borrow_mut();
    let index = rs.geometries.len() - 1;
    let mesh = rs.geometries[index];
    rs.scene.set_strands(mesh, &groom);
    let coat = Coat {
        scalp: groom.surface().to_vec(),
        groom,
        held: None,
    };
    rs.geo.grooms.insert(index, coat);
    Ok(handle)
}

/// Runs `change` on the coat `geometry` names and draws what it left.
fn with_groom(
    world: u32,
    geometry: f64,
    change: impl FnOnce(&mut Groom) -> Result<(), String>,
) -> Result<(), String> {
    let eng = engine(world)?;
    let mut rs = eng.render.borrow_mut();
    let index = coat_index(&rs, geometry)?;
    let mesh = rs.geometries[index];
    let RenderState { geo, scene, .. } = &mut *rs;
    let groom = &mut geo.grooms.get_mut(&index).expect("a coat").groom;
    change(groom)?;
    scene.set_strands(mesh, groom);
    Ok(())
}

fn coat_index(rs: &RenderState, geometry: f64) -> Result<usize, String> {
    index_of(geometry)
        .filter(|i| rs.geo.grooms.contains_key(i))
        .ok_or_else(|| {
            format!("{geometry} is not a coat og.groom.create made, or it was destroyed")
        })
}

pub fn og_groom_step(
    world: u32,
    geometry: f64,
    dt: f64,
    input: Option<&[u8]>,
) -> Result<(), String> {
    let d: wire::GroomStep = wire::decode(input, "input")?;
    let mut surface = d
        .positions
        .as_deref()
        .map(|p| points(p, "positions"))
        .transpose()?;
    let frame = d
        .entity
        .map(|e| crate::og_transform_matrix_world(world, e as f64))
        .transpose()?;
    if let Some(skin) = &d.skin {
        if surface.is_some() {
            return Err("give positions or skin, not both".into());
        }
        let index = coat_index(&engine(world)?.render.borrow(), geometry)?;
        surface = skinned(world, index, skin, frame)?;
    }
    let forces = GroomForces {
        frame: frame.map(|m| m.as_dmat4()),
        gravity: d.gravity.unwrap_or(Vec3::new(0.0, -9.81, 0.0)),
        wind: d.wind.unwrap_or(Vec3::ZERO),
        capsules: d
            .capsules
            .iter()
            .map(|c| Capsule {
                a: c.a,
                b: c.b,
                radius_a: c.radius,
                radius_b: c.radius,
            })
            .collect(),
    };
    with_groom(world, geometry, |g| {
        g.step(dt as f32, surface.as_deref(), forces)
    })
}

pub fn og_groom_reset(world: u32, geometry: f64, positions: Option<&[u8]>) -> Result<(), String> {
    let positions: Option<Vec<f32>> = wire::decode(positions, "positions")?;
    let surface = positions
        .as_deref()
        .map(|p| points(p, "positions"))
        .transpose()?;
    with_groom(world, geometry, |g| g.reset(surface.as_deref()))
}

pub fn og_groom_guides(world: u32, geometry: f64) -> Result<Vec<f32>, String> {
    let eng = engine(world)?;
    let rs = eng.render.borrow();
    let index = coat_index(&rs, geometry)?;
    Ok(rs.geo.grooms[&index]
        .groom
        .guides()
        .iter()
        .flat_map(|p| p.to_array())
        .collect())
}
