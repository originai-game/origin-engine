//! `og.groom`: coats of hair. The engine keeps each coat's guides beside
//! its geometry and hands the scene its strands after every change.

use super::*;
use crate::world::assets::numbers::{self, Place};
use og_core::capsule::Capsule;
use og_render::{Groom, GroomForces, GroomStyle, Scalp};

/// A coat, and the skin its scalp follows.
pub(crate) struct Coat {
    pub groom: Groom,
    /// The scalp as created.
    scalp: Vec<Vec3>,
    held: Option<Held>,
    /// The last og.render.snap it went along with, a tick.
    snapped: Option<u64>,
    /// Whether its author was told of roots on a piece of the scalp by itself.
    told: bool,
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

/// Where each vertex of a skin is.
type At<'a> = &'a dyn Fn(usize) -> Vec3;

/// A triangle's first edge, the way across it and its normal.
fn frame([a, b, c]: [Vec3; 3]) -> glam::Mat3 {
    let x = (b - a).normalize_or(Vec3::X);
    let z = x.cross(c - a).normalize_or(x.any_orthonormal_vector());
    glam::Mat3::from_cols(x, z.cross(x), z)
}

impl HeldPoint {
    fn all(scalp: &[Vec3], triangles: &[[u32; 3]], at: At) -> Vec<Self> {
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

    fn at(&self, at: At) -> Vec3 {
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
    let posed = |at_rest, place, take: &mut dyn FnMut(&[[u32; 3]], At)| {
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
        let hold = &mut |t: &[[u32; 3]], at: At| {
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

/// Whether the coat at `index`, stepped to `now` on `entity` or on its skin, got
/// there by no motion: the pose of a skeleton it is under was cut, or
/// what it is on or under was snapped (og.render.snap) or went further than
/// RenderSettings.snapDistance.
fn cut(world: u32, index: usize, entity: u64, now: Option<Mat4>) -> Result<bool, String> {
    let eng = engine(world)?;
    let mut under = vec![og_ecs::Entity::from_bits(entity)];
    let mut climb = |parent: &dyn Fn(og_ecs::Entity) -> Option<og_ecs::Entity>| {
        while let Some(e) = parent(under[under.len() - 1]) {
            under.push(e);
        }
    };
    match running(world) {
        // SAFETY: the frame is published while its system runs.
        Some(f) => climb(&|e| unsafe { f.ctx() }.parent_of(e)),
        None => {
            let w = eng.world_ref()?;
            climb(&|e| w.parent_of(e));
        }
    }
    let mut rs = eng.render.borrow_mut();
    let RenderState {
        geo, fx, interp, ..
    } = &mut *rs;
    let coat = geo.grooms.get_mut(&index).expect("a coat");
    let last = coat.groom.frame().zip(now);
    let far = last.is_some_and(|(last, now)| {
        let went = (now.as_dmat4().w_axis - last.w_axis).truncate().as_vec3();
        interp.jumps(went)
    });
    // Each snap once: a coat stepped before its entity was moved sees it a tick on.
    let snap = under
        .iter()
        .filter_map(|e| interp.snap_of(e.to_bits()))
        .max();
    let snapped = snap > coat.snapped;
    coat.snapped = snap.max(coat.snapped);
    let anim = fx.anim.as_ref();
    Ok(far || snapped || anim.is_some_and(|a| under.iter().any(|e| a.cut(*e))))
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
        tip_colors: optional(&d.tip_colors, "tipColors")?,
        tip_start: d.tip_start,
        density: d.density.unwrap_or_default(),
        roots: optional(&d.roots, "roots")?,
        edges: optional(&d.edges, "edges")?,
        stiffness: d.stiffness,
        drag: d.drag,
        separation: d.separation,
        hang: d.hang,
        tied: d.tied,
    })
}

/// The most strands of a model's hair one stands for, level by level.
const THINNED: [u32; 3] = [4, 16, 64];
/// The fewest a head of hair is drawn with.
const FEWEST: u32 = 200;

/// A model's coat drawn with fewer strands, each as wide as those it stands
/// for: a crowd's heads would take most of a frame hair by hair, though none
/// of it shows.
pub(crate) struct Thinned {
    /// The sphere round the coat, in its node's space.
    center: Vec3,
    radius: f32,
    /// The mesh of each level, the whole coat's first, and how far off it is:
    /// twice as much as its strands are wide, or a fringe shows them.
    pub levels: Vec<MeshHandle>,
    errors: Vec<f32>,
}

impl GeoState {
    /// The mesh to draw coat `mesh` with at `transform`, in a view `height`
    /// tall: the one of fewest strands no wider than half a pixel.
    pub(crate) fn coat_shown(
        &self,
        scene: &og_render::RenderScene,
        height: f32,
        mesh: MeshHandle,
        transform: &Mat4,
    ) -> MeshHandle {
        let Some(t) = self.thinned.get(&mesh) else {
            return mesh;
        };
        let scale = transform.x_axis.truncate().length();
        let center = transform.transform_point3(t.center);
        let camera = &scene.frame.camera;
        let per_unit = og_render::lod::pixels_per_unit(camera, center, t.radius * scale, height);
        let bias = scene.objects.lod_bias;
        t.levels[og_render::lod::select(&t.errors, per_unit * scale, bias, None)]
    }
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
            Ok((Groom::new(&scalp, &style)?, style))
        });
        match grown {
            Ok((mut groom, style)) => {
                groom.rest_on(c.capsules);
                scene.set_strands(mesh, &groom);
                let points = groom.guides().iter().chain(groom.surface());
                let (lo, hi) = points.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
                    (lo.min(*p), hi.max(*p))
                });
                let mut thinned = Thinned {
                    center: (lo + hi) * 0.5,
                    radius: (hi - lo).length() * 0.5,
                    levels: vec![mesh],
                    errors: vec![0.0],
                };
                for every in THINNED.into_iter().filter(|n| style.strands / n >= FEWEST) {
                    let level = scene.add_mesh(og_render::MeshData::default());
                    let width = scene.set_thinned_strands(level, &groom, every);
                    thinned.levels.push(level);
                    thinned.errors.push(2.0 * width);
                }
                geo.thinned.insert(mesh, thinned);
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
    let coat = Coat {
        scalp: groom.surface().to_vec(),
        groom,
        held: None,
        snapped: None,
        told: false,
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

/// Says once which roots of a coat that moves are on a piece of its scalp the
/// rest is not joined to: its hair lies only on skin it can follow from its root.
#[cfg(not(feature = "publish"))]
fn tell_apart(world: u32, geometry: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let mut rs = eng.render.borrow_mut();
    let index = coat_index(&rs, geometry)?;
    let coat = rs.geo.grooms.get_mut(&index).expect("a coat");
    if std::mem::replace(&mut coat.told, true) {
        return Ok(());
    }
    if let Some(a) = coat.groom.apart() {
        rs.notes.push(format!(
            "og.groom.step: {} guides of coat {geometry} pass through the scalp: they grow from a piece of it that no triangle joins to the larger piece they reach, such as guide {} in triangle {}, {:.0} mm from it. Hair lies only on skin joined to its root's. Join the pieces with a band of triangles from edge to edge, on copies of the edges' vertices with density 0: vertices in the same place count as one.",
            a.guides, a.guide, a.triangle, a.gap * 1000.0,
        ));
    }
    Ok(())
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
    if let Some(on) = d.entity.or(d.skin.as_ref().map(|s| s.entity)) {
        let index = coat_index(&engine(world)?.render.borrow(), geometry)?;
        if cut(world, index, on, frame)? {
            let eng = engine(world)?;
            let mut rs = eng.render.borrow_mut();
            rs.geo.grooms.get_mut(&index).expect("a coat").groom.cut();
        }
    }
    #[cfg(not(feature = "publish"))]
    tell_apart(world, geometry)?;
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
        .groom
        .guides()
        .iter()
        .flat_map(|p| p.to_array())
        .collect())
}
