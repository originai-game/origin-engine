//! `og.groom`: coats of hair. The engine keeps each coat's guides beside
//! its geometry and hands the scene its strands after every change.

use super::*;
use crate::world::assets::numbers::{self, Place};
use og_core::capsule::Capsule;
use og_render::{Groom, GroomForces, GroomStyle, Scalp};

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
        tip_colors: optional(&d.tip_colors, "tipColors")?,
        tip_start: d.tip_start,
        density: d.density.unwrap_or_default(),
        roots: optional(&d.roots, "roots")?,
        edges: optional(&d.edges, "edges")?,
        stiffness: d.stiffness,
        drag: d.drag,
        separation: d.separation,
        hang: d.hang,
    })
}

/// Grows the hair of the models a renderer draws for the first time. It is
/// combed as it hangs already, and nothing steps it.
pub(crate) fn grow_coats(rs: &mut RenderState) {
    if rs.geo.ungrown.is_empty() || rs.backend.is_none() {
        return;
    }
    let RenderState {
        geo, scene, notes, ..
    } = rs;
    let drawn: Vec<_> = (scene.objects.instances.iter())
        .filter_map(|i| geo.ungrown.remove_entry(&i.mesh))
        .collect();
    for (mesh, c) in drawn {
        let scalp = Scalp {
            positions: c.positions,
            indices: c.indices,
            colors: Vec::new(),
        };
        let grown = style_of(wire::GroomDesc::default()).and_then(|usual| {
            let style = GroomStyle {
                seed: c.seed,
                guides: c.roots.len() as u32,
                strands: c.strands,
                segments: c.segments,
                length: c.length,
                width: c.width,
                clump: c.clump,
                density: c.density,
                roots: c.roots,
                edges: c.edges,
                ..usual
            };
            Groom::new(&scalp, &style)
        });
        match grown {
            Ok(mut groom) => {
                groom.rest_on(c.capsules);
                scene.set_strands(mesh, &groom);
            }
            Err(e) => notes.push(format!("a model's hair is not drawn: {e}")),
        }
    }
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
    let mesh = mesh_of_desc(&surface)?;
    let style = assets::Assets::made_name("groom", &[desc.unwrap_or_default()]);
    let number = match place_geometry(world, &mesh, &style)? {
        Place::Held(i) => return Ok(assets::handle(i)),
        Place::New(number) => number,
    };
    let handle = add_geometry(world, mesh, false, number)?;
    let eng = engine(world)?;
    let mut rs = eng.render.borrow_mut();
    let index = index_of(handle as f64).expect("just made");
    let mesh = rs.geometries[index];
    rs.scene.set_strands(mesh, &groom);
    rs.geo.grooms.insert(index, groom);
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
    let groom = geo.grooms.get_mut(&index).expect("a coat");
    change(groom)?;
    scene.set_strands(mesh, groom);
    numbers::changed(&eng, index);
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
    let surface = d
        .positions
        .as_deref()
        .map(|p| points(p, "positions"))
        .transpose()?;
    let frame = d
        .entity
        .map(|e| crate::og_transform_matrix_world(world, e as f64))
        .transpose()?;
    // An entity's coat is in the world's air; one in the space of its scalp
    // has only the wind it is given.
    let mut air = match frame {
        Some(_) => engine(world)?.modules.air.particle_air().as_ref().clone(),
        None => og_env::air::Air::default(),
    };
    air.wind += d.wind.unwrap_or(Vec3::ZERO);
    let forces = GroomForces {
        frame: frame.map(|m| m.as_dmat4()),
        gravity: d.gravity.unwrap_or(Vec3::new(0.0, -9.81, 0.0)),
        air,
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
        .guides()
        .iter()
        .flat_map(|p| p.to_array())
        .collect())
}
