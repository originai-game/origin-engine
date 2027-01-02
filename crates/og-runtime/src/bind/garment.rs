//! og.Garment from the runtime's side (R9 cloth): the system that poses
//! each garment by its model's skin before og.physics steps it, and the
//! drawing of the simulated points as the garment primitives' own vertices.
//!
//! A garment is one glTF mesh of the entity's og.Model (`Garment.mesh`).
//! Its primitives' vertices, welded where they share a position (a seam),
//! are the rig's points ([`og_physics::GarmentRig`]), each skinned as its
//! first vertex is, and free as that vertex's colour's red. Every tick,
//! after og.anim and before og.physics, the system skins the points with
//! the tick's joint palette on the CPU and hands them, in the world, to
//! physics as the garment's targets ([`og_physics::GarmentPose`]). The
//! points physics leaves are drawn as the offsets from those targets on
//! top of the frame's own pose (so a frame between ticks keeps the pinned
//! edge on the body). Imported cloth replaces the skinned draw. Generated
//! wear adds motion before its corrective morphs and skin. Only cooked data and
//! the tick's pose feed the simulation; nothing drawn reads back into it.

use crate::engine::engine;
use crate::present::fx::{FxState, SkinnedModel};
use glam::{Mat4, Vec3};
use og_anim::cooked::{Hang, Wear};
use og_core::capsule::Capsule;
use og_core::cloth::Piece;
use og_ecs::{Entity, QueryDesc, SystemDesc, World};
use og_physics::{Garment, GarmentPose, GarmentRig, Parent, PhysicsSystem, Transform};
use og_render::{MeshHandle, RenderScene, SkinData};
use std::collections::BTreeMap;

mod fitted;
mod proxy;

/// What tells a model's welds apart: the model, the mesh, `proxySpacing`,
/// `pinTop` and `pinFade`.
type WeldKey = (u64, u32, u32, u32, u32);

fn weld_key(asset: u64, g: &Garment) -> WeldKey {
    (
        asset,
        g.mesh,
        g.proxy_spacing.to_bits(),
        g.pin_top.to_bits(),
        g.pin_fade.to_bits(),
    )
}

/// The garment `world.instantiate` puts on a person wearing cloth that hangs:
/// for looks, and held by its own length, the body and its pinned top.
pub(crate) fn hanging(hang: &Hang) -> serde_json::Value {
    serde_json::json!({
        "mesh": hang.mesh,
        "pinTop": hang.pin_top,
        "pinFade": hang.pin_fade,
        "maxDistance": 2,
        // Closer than a knee is round, so that none shows between its points.
        "proxySpacing": 0.05,
        "substeps": 4,
        "iterations": 4,
        "simulation": "visual",
        // A person is about fifty pixels tall there.
        "sleepDistance": 30,
    })
}

/// The name of the garment pose system.
pub(crate) const SYSTEM: &str = "og.garments";

/// One model mesh made into a garment: its rig and how its primitives'
/// vertices map onto the rig's points.
#[derive(Clone, Debug)]
pub(crate) struct Weld {
    /// The rig's key for og.physics (the model id and mesh, hashed).
    pub key: u64,
    wear: Wear,
    hang: Option<std::sync::Arc<Hang>>,
    /// Garment.mesh selects the first bound instance in scene order.
    node: usize,
    skin_index: u32,
    /// Skinned rest positions in model metres. The palette still needs the
    /// original accessor positions in rig.rest to pose each frame.
    bind_rest: Vec<Vec3>,
    pub rig: GarmentRig,
    /// The rig's, for the renderer.
    pieces: std::sync::Arc<Vec<Piece>>,
    /// The model primitives of the mesh, ascending.
    pub prims: Vec<usize>,
    /// Per primitive (as `prims`), each vertex's point.
    pub point_of: Vec<Vec<u32>>,
    /// Per point: its first vertex's joints and weights.
    pub skin: Vec<([u16; 4], [f32; 4])>,
    /// Those of cloth that hangs as the skeleton alone moves it: about the
    /// legs, where `skin` has it follow the hips.
    worn: Option<Vec<([u16; 4], [f32; 4])>>,
    /// Per point: its first vertex's normal at rest.
    pub normal: Vec<Vec3>,
    /// Per primitive, per vertex: 1 when its rest normal faces as its
    /// point's, -1 when it is the other side's (a two-sided garment's back).
    pub side: Vec<Vec<f32>>,
    /// Per primitive: its copy with no skin weights, made when first drawn.
    pub zero: Vec<Option<MeshHandle>>,
    pub draw: Vec<std::sync::Arc<og_render::GarmentTopology>>,
}

/// The garment state the system and the drawing share (in the render
/// state's effects, beside the skins it is made from).
#[derive(Clone, Debug, Default)]
pub(crate) struct Garments {
    /// Welds by model and what shapes them.
    pub welds: BTreeMap<WeldKey, Weld>,
    /// Each entity's garment (model asset, mesh, component, world capsules),
    /// as the last tick posed it.
    pub posed: BTreeMap<u64, (u64, u32, Garment, Vec<og_render::VisualCapsule>)>,
}

fn key_of(id: &str, mesh: u32) -> u64 {
    // FNV-1a: stable across hosts and runs.
    let mut h = og_core::hash::StableHasher::new();
    // Rebuild saved authoring-space constraints with quantized weld & manifold dedup.
    h.write(b"bind-rest:2");
    h.write(id.as_bytes());
    h.write_u32(mesh);
    h.finish()
}

/// Welds the glTF mesh of a loaded model `g` names: `None` when the model has no
/// primitive of it, or one of them is not skinned.
pub(crate) fn weld(
    scene: &RenderScene,
    info: &crate::present::fx::ModelInfo,
    skin: &SkinnedModel,
    g: &Garment,
) -> Option<Weld> {
    let mesh = g.mesh;
    let node = info.part_nodes.iter().copied().find(|&n| {
        skin.skeleton.nodes[n].mesh == mesh && skin.deformation.node_skins[n] != og_anim::NONE
    })?;
    // Authored LODs can change the cooked mesh indices. Recover the
    // complete primitive range from a stream with the original mesh id.
    let first = skin
        .deformation
        .streams
        .iter()
        .find(|s| s.mesh == mesh as usize)?;
    let cooked = *info.prim_mesh.get(first.primitive)?;
    let prims: Vec<usize> = (0..info.prim_mesh.len())
        .filter(|&p| info.prim_mesh[p] == cooked)
        .collect();
    let mut at = BTreeMap::new();
    let mut seen_tris: std::collections::BTreeSet<[u32; 3]> = std::collections::BTreeSet::new();
    let mut rig = GarmentRig::default();
    let mut w = Weld {
        key: key_of(&info.id, mesh),
        wear: first.wear,
        hang: first.hang.clone(),
        worn: None,
        node,
        skin_index: skin.deformation.node_skins[node],
        bind_rest: Vec::new(),
        rig: GarmentRig::default(),
        pieces: std::sync::Arc::default(),
        prims: prims.clone(),
        point_of: Vec::new(),
        skin: Vec::new(),
        normal: Vec::new(),
        side: Vec::new(),
        zero: vec![None; prims.len()],
        draw: Vec::new(),
    };
    for &p in &prims {
        let data = scene.mesh(*info.meshes.get(p)?)?;
        let stream = skin.deformation.streams.iter().find(|s| s.primitive == p)?;
        if stream.joints.len() != data.vertices.len() {
            return None;
        }
        let mut of = Vec::with_capacity(data.vertices.len());
        let mut side = Vec::with_capacity(data.vertices.len());
        for (v, vx) in data.vertices.iter().enumerate() {
            // Quantize to 1e-5 m so floating-point seam jitter and -0.0 weld cleanly.
            let position = vx.position.map(|x| (x * 1e5).round() as i64);
            // A turned hem shares motion with the panel but has a hard
            // normal seam. The fitted proxy binds both sides by position.
            let key = (
                position,
                (first.wear != Wear::Painted).then(|| vx.normal.map(f32::to_bits)),
            );
            let n = Vec3::from(vx.normal);
            // Red times alpha: alpha keeps the garment's colours (an
            // opaque material does not show it).
            let freedom = vx.color[0] * vx.color[3];
            let k = match at.entry(key) {
                std::collections::btree_map::Entry::Occupied(e) => {
                    let k = *e.get();
                    rig.freedom[k as usize] = rig.freedom[k as usize].min(freedom);
                    k
                }
                std::collections::btree_map::Entry::Vacant(e) => {
                    let k = rig.rest.len() as u32;
                    rig.rest.push(Vec3::from(vx.position));
                    rig.freedom.push(freedom);
                    w.skin.push((stream.joints[v], stream.weights[v]));
                    w.normal.push(n);
                    e.insert(k);
                    k
                }
            };
            if let Some(&piece) = stream.pieces.get(v) {
                let piece = Piece::of(piece).unwrap_or_default();
                rig.pieces.resize(rig.rest.len(), Piece::Cloth);
                let own = &mut rig.pieces[k as usize];
                // Where a band is sewn on, the point is the firmer's.
                *own = (*own).max(piece);
            }
            side.push(if n.dot(w.normal[k as usize]) < 0.0 {
                -1.0
            } else {
                1.0
            });
            of.push(k);
        }
        for t in data.indices.as_chunks::<3>().0 {
            let get = |i: u32| of.get(i as usize).copied();
            if let (Some(a), Some(b), Some(c)) = (get(t[0]), get(t[1]), get(t[2]))
                && a != b
                && b != c
                && c != a
            {
                // Deduplicate opposite-wound back-face triangles so two-sided
                // garments keep a single-sheet manifold for bending constraints.
                let mut canon = [a, b, c];
                canon.sort_unstable();
                if seen_tris.insert(canon) {
                    rig.triangles.push([a, b, c]);
                }
            }
        }
        w.point_of.push(of);
        w.side.push(side);
    }
    if !rig.pieces.is_empty() {
        rig.pieces.resize(rig.rest.len(), Piece::Cloth);
        // Armour stays where its bone has it.
        for (f, piece) in rig.freedom.iter_mut().zip(&rig.pieces) {
            if *piece == Piece::Plate {
                *f = 0.;
            }
        }
    }
    rig.fabric = first.fabric;
    rig.check().ok()?;
    w.rig = rig;
    let mut palette = Vec::new();
    skin.skeleton
        .palette(w.skin_index, &skin.skeleton.rest_pose(), &mut palette);
    w.bind_rest = pose(&w, &palette).0;
    if first.wear != Wear::Painted {
        w.rig.warp = warp(scene, info, &w)?;
    }
    if w.wear == Wear::Painted {
        w.worn = w.hang.is_some().then(|| w.skin.clone());
        loosen(&mut w, &skin.skeleton, g);
    }
    w.draw = w
        .point_of
        .iter()
        .zip(&w.side)
        .map(|(of, side)| {
            std::sync::Arc::new(og_render::GarmentTopology {
                proxy: None,
                rest: w.rig.rest.clone(),
                normals: w.normal.clone(),
                skin: w.skin.clone(),
                triangles: w.rig.triangles.clone(),
                vertices: of.iter().copied().zip(side.iter().copied()).collect(),
            })
        })
        .collect();
    Some(w)
}

/// Each point's way along the warp as it is bound: up the cloth as its uvs
/// unroll it, which a generated garment's are cut by.
fn warp(scene: &RenderScene, info: &crate::present::fx::ModelInfo, w: &Weld) -> Option<Vec<Vec3>> {
    let mut out = vec![Vec3::ZERO; w.bind_rest.len()];
    for (&p, of) in w.prims.iter().zip(&w.point_of) {
        let data = scene.mesh(*info.meshes.get(p)?)?;
        for t in data.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| {
                let k = of[i as usize] as usize;
                let uv = glam::Vec2::from(data.vertices[i as usize].uv);
                (k, w.bind_rest[k], uv)
            });
            let (e, f) = (b.1 - a.1, c.1 - a.1);
            let (s, t) = (b.2 - a.2, c.2 - a.2);
            let det = s.perp_dot(t);
            if det.abs() > 1e-12 {
                // The way that v falls, by as much as the triangle is large.
                let along = (e * t.x - f * s.x) / det;
                let way = along.normalize_or_zero() * e.cross(f).length();
                for k in [a.0, b.0, c.0] {
                    // A thread runs both ways: across a seam it may be
                    // unrolled the other way up.
                    let same = 1f32.copysign(out[k].dot(way));
                    out[k] += way * same;
                }
            }
        }
    }
    Some(out.into_iter().map(Vec3::normalize_or_zero).collect())
}

/// Frees the cloth by degrees below its pinned top. What hangs from the hips
/// then follows them, not each leg: targets that part with the legs would
/// tear it between them.
fn loosen(w: &mut Weld, skeleton: &og_anim::SkeletonAsset, g: &Garment) {
    let top = w.bind_rest.iter().fold(f32::MIN, |m, p| m.max(p.y)) - g.pin_top.max(0.);
    if g.pin_fade > 0. {
        for (f, p) in w.rig.freedom.iter_mut().zip(&w.bind_rest) {
            *f *= ((top - p.y) / g.pin_fade).clamp(0., 1.);
        }
    }
    if w.hang.is_none() {
        return;
    }
    let joints = &skeleton.skins[w.skin_index as usize].joints;
    let named = |joint: u16, names: &[&str]| {
        (joints.get(joint as usize)).is_some_and(|&n| {
            names
                .iter()
                .any(|p| skeleton.nodes[n as usize].name.contains(p))
        })
    };
    let Some(hips) = (0..joints.len() as u16).find(|&j| named(j, &["hips"])) else {
        return;
    };
    for (i, (ids, weights)) in w.skin.iter_mut().enumerate() {
        let of = |names: &[&str]| -> f32 {
            (ids.iter().zip(&*weights))
                .filter(|(j, _)| named(**j, names))
                .map(|(_, w)| *w)
                .sum()
        };
        if of(&["Arm", "Hand"]) > 0.25 {
            w.rig.freedom[i] = 0.;
        }
        let free = if w.bind_rest[i].y < top {
            w.rig.freedom[i].clamp(0., 1.)
        } else {
            0.
        };
        if free <= 0. {
            continue;
        }
        let mut taken = 0.;
        for (j, w) in ids.iter().zip(&mut *weights) {
            if *j != hips {
                taken += *w * free;
                *w *= 1. - free;
            }
        }
        // Into the hips' own place, or the least of the four's.
        let at = (0..4)
            .find(|&k| ids[k] == hips && weights[k] > 0.)
            .unwrap_or_else(|| {
                let least = (1..4).fold(0, |m, k| if weights[k] < weights[m] { k } else { m });
                taken += weights[least];
                (ids[least], weights[least]) = (hips, 0.);
                least
            });
        weights[at] += taken;
    }
}

/// The garment's points as `palette` poses them, in the model's space,
/// with their normals.
pub(crate) fn pose(w: &Weld, palette: &[Mat4]) -> (Vec<Vec3>, Vec<Vec3>) {
    let mut points = Vec::with_capacity(w.rig.rest.len());
    let mut normals = Vec::with_capacity(w.rig.rest.len());
    for ((r, (joints, weights)), n) in w.rig.rest.iter().zip(&w.skin).zip(&w.normal) {
        let m = og_render::skin_matrix(joints, weights, palette);
        points.push(m.transform_point3(*r));
        normals.push(m.transform_vector3(*n).normalize_or_zero());
    }
    (points, normals)
}

/// Where the skeleton alone has hanging cloth, in the world. It starts there,
/// around the legs: begun by the hips, a leg in stride would be outside it and
/// stay so. None for a garment whose targets are that already.
fn worn(w: &Weld, palette: &[Mat4], world: Mat4) -> Option<Vec<Vec3>> {
    let skin = w.worn.as_ref()?;
    let at = |(r, (joints, weights)): (&Vec3, &([u16; 4], [f32; 4]))| {
        let m = world * og_render::skin_matrix(joints, weights, palette);
        m.transform_point3(*r)
    };
    Some(w.rig.rest.iter().zip(skin).map(at).collect())
}

/// The system that poses every og.Garment by its model's skin each tick
/// (after og.anim, before og.physics). A garment whose model is not loaded
/// and posed yet, or whose mesh is not skinned, is given no pose: physics
/// keeps its points.
pub(crate) fn schedule(
    world: &mut World,
    engine_id: u32,
    physics: &PhysicsSystem,
) -> Result<(), String> {
    let physics = physics.clone();
    world
        .register::<Transform>()
        .and_then(|_| world.register::<Parent>())
        .map_err(|e| e.reason().to_string())?;
    let mut desc = SystemDesc::new(SYSTEM)
        .read::<Transform>()
        .read::<Parent>()
        .read::<og_anim::Skeleton>()
        .read::<Garment>();
    // og.Model is the game API's record, registered before the modules.
    if world.id_by_name("og.Model").is_ok() {
        desc.reads.push("og.Model".into());
    }
    world
        .add_system(desc, move |ctx| {
            let Ok(model_id) = ctx.id_by_name("og.Model") else {
                return Ok(());
            };
            let Ok(eng) = engine(engine_id) else {
                return Ok(());
            };
            let (anim, layout) = {
                let Ok(st) = eng.state.try_borrow() else {
                    return Ok(());
                };
                (st.anim.clone(), st.layouts.get("og.Model").cloned())
            };
            let (Some(anim), Some(layout)) = (anim, layout) else {
                return Ok(());
            };
            let q = QueryDesc::new().read::<Garment>().read::<Transform>();
            let mut garments = ctx.query_with(&q)?.peekable();
            if garments.peek().is_none() {
                if let Ok(mut rs) = eng.render.try_borrow_mut_detached() {
                    rs.fx.garments.posed.clear();
                }
                return Ok(());
            }
            let Ok(mut render) = eng.render.try_borrow_mut() else {
                return Ok(());
            };
            let rs = &mut *render;
            rs.fx.garments.posed.clear();
            for a in garments {
                for &e in a.entities() {
                    let g = ctx.get::<Garment>(e)?;
                    let Ok(bytes) = ctx.get_bytes(e, model_id) else {
                        continue;
                    };
                    let Ok(model) = layout.read::<crate::host::wire::record::Model>(&bytes) else {
                        continue;
                    };
                    let asset = model.asset;
                    let Some(mut out) = anim.output(e) else {
                        continue;
                    };
                    // Download timing may start a visual solve, never a physics rig.
                    let Some(model) = rs.fx.models.get(&asset) else { continue };
                    let Ok(assets) = eng.assets.try_borrow() else { continue };
                    let group = assets.group_of(&model.id);
                    if let Some(group) = &group {
                        if g.simulation != og_physics::SIMULATION_VISUAL {
                            rs.notes.push(format!(
                                "og.Garment on entity {}: {} is in streaming group \"{group}\"; use visual simulation or load the gameplay model at boot",
                                e.to_bits(), model.id
                            ));
                            continue;
                        }
                        if !assets.stream.resident(group) { continue; }
                    }
                    let streamed = group.is_some();
                    drop(assets);
                    let Some(w) = welded(&mut rs.fx, &rs.scene, asset, &g)? else {
                        continue;
                    };
                    let skeleton = ctx.get::<og_anim::Skeleton>(e)?;
                    let rig_asset = anim.skeleton(skeleton.asset).expect("posed skeleton");
                    super::anim::select_skin(&mut out, &rig_asset, w.skin_index);
                    if !streamed && physics.garment_rig_key(e) != Some(w.key) {
                        let mut rig = w.rig.clone();
                        // Vertex positions precede the bind palette's model
                        // transform; constraints must measure the skinned rest
                        // shape, not fight that transform on the first tick.
                        rig.rest.clone_from(&w.bind_rest);
                        physics.set_garment_rig(e, w.key, rig)?;
                    }
                    let t = ctx.get::<Transform>(e)?;
                    let (p, r, s) = og_core::math::world_pose(
                        e,
                        (t.position, t.quaternion, t.scale),
                        |c| {
                            ctx.get::<Parent>(c)
                                .ok()
                                .map(|p| Entity::from_bits(p.entity))
                        },
                        |p| {
                            ctx.get::<Transform>(p)
                                .ok()
                                .map(|t| (t.position, t.quaternion, t.scale))
                        },
                    );
                    let world = Mat4::from_scale_rotation_translation(s, r, p);
                    let mut capsules = Vec::new();
                    let scale = s.abs().max_element();
                    if let Some(hang) = w.hang.as_ref().filter(|_| g.body_radius <= 0.0) {
                        // A link between two points cuts across what is round
                        // under it: as much is added as it cuts.
                        let clear = |r: f32| (r * r + 0.25 * g.proxy_spacing * g.proxy_spacing).sqrt();
                        for (ends, thick) in &hang.on {
                            let [a, b] = ends.map(|n| {
                                let node = out.nodes[n as usize];
                                world.transform_point3(node.w_axis.truncate())
                            });
                            capsules.push(Capsule {
                                a,
                                b,
                                radius_a: clear(thick[0]) * scale,
                                radius_b: clear(thick[1]) * scale,
                            });
                        }
                    } else if g.body_radius > 0.0 {
                        let skeleton = &rig_asset;
                        if let Some(skin) = skeleton.skins.get(out.skin as usize)
                        {
                            let radius = g.body_radius * scale;
                            for &i in &skin.joints {
                                let mut parent = skeleton.nodes[i as usize].parent;
                                while parent != og_anim::NONE && !skin.joints.contains(&parent) {
                                    parent = skeleton.nodes[parent as usize].parent;
                                }
                                if parent == og_anim::NONE {
                                    continue;
                                }
                                let (Some(a), Some(b)) =
                                    (out.nodes.get(parent as usize), out.nodes.get(i as usize))
                                else {
                                    continue;
                                };
                                capsules.push(Capsule {
                                    a: world.transform_point3(a.w_axis.truncate()),
                                    b: world.transform_point3(b.w_axis.truncate()),
                                    radius_a: radius,
                                    radius_b: radius,
                                });
                            }
                        }
                    }
                    let visual_capsules: Vec<og_render::VisualCapsule> = capsules
                        .iter()
                        .map(|c| og_render::VisualCapsule {
                            a: c.a,
                            b: c.b,
                            radius_a: c.radius_a,
                            radius_b: c.radius_b,
                        })
                        .collect();
                    if !streamed {
                        let (points, normals) = pose(w, &out.palette);
                        physics.set_garment_pose(
                            e,
                            GarmentPose {
                                targets: points.iter().map(|x| world.transform_point3(*x)).collect(),
                                start: worn(w, &out.palette, world).unwrap_or_default(),
                                normals: normals.iter().map(|n| (r * *n).normalize_or_zero()).collect(),
                                scale: s.abs().max_element(),
                                capsules,
                            },
                        );
                    }
                    rs.fx
                        .garments
                        .posed
                        .insert(e.to_bits(), (asset, g.mesh, g, visual_capsules));
                }
            }
            Ok(())
        })
        .map(|_| ())
        .map_err(|e| e.reason().to_string())
}

/// The weld of a model's mesh, made once its model and skin are loaded.
fn welded<'a>(
    fx: &'a mut FxState,
    scene: &RenderScene,
    asset: u64,
    g: &Garment,
) -> og_core::Result<Option<&'a Weld>> {
    let key = weld_key(asset, g);
    if let std::collections::btree_map::Entry::Vacant(entry) = fx.garments.welds.entry(key) {
        let Some(info) = fx.models.get(&asset) else {
            return Ok(None);
        };
        let Some(skin) = fx.skins.get(&info.id) else {
            return Ok(None);
        };
        let Some(mut w) = weld(scene, info, skin, g) else {
            return Err(og_core::Error::new(
                og_core::ErrorKind::Invalid,
                format!(
                    "og.Garment mesh {} of {} needs a skinned cloth mesh; leave rigid accessories on the skeleton",
                    g.mesh, info.id
                ),
            ));
        };
        if w.wear == Wear::Rigid {
            return Err(og_core::Error::new(
                og_core::ErrorKind::Invalid,
                format!(
                    "og.Garment mesh {} of {} is not cloth; select a wear top or bottom, not shoes, head or body",
                    g.mesh, info.id
                ),
            ));
        }
        if w.wear != Wear::Painted {
            let legs = w.wear == Wear::Bottom;
            fitted::build(&mut w, &skin.skeleton, legs, g.proxy_spacing, g.pin_top);
            w.key ^= (u64::from(key.2) << 32) | u64::from(key.3) | (1 << 63);
        } else if g.proxy_spacing > 0. {
            proxy::build(&mut w, g.proxy_spacing, g.pin_top);
            w.key ^= (u64::from(key.2) << 32) | u64::from(key.3);
        }
        w.key ^= u64::from(key.4).rotate_left(16);
        w.rig.pins_baked = w.draw[0].proxy.is_some();
        w.pieces = std::sync::Arc::new(w.rig.pieces.clone());
        entry.insert(w);
    }
    Ok(fx.garments.welds.get(&key))
}

/// The drawing of `entity`'s garment, when it has one and physics has its
/// points: by node and primitive, the mesh to draw and its deformation.
#[allow(clippy::too_many_arguments)]
pub(crate) fn deformed(
    fx: &mut FxState,
    scene: &mut RenderScene,
    physics: Option<&PhysicsSystem>,
    entity: u64,
    asset: u64,
    world: Mat4,
    primary: u32,
    palettes: &[u32],
) -> BTreeMap<(usize, usize), (MeshHandle, og_render::DeformedVertices)> {
    let mut out = BTreeMap::new();
    let Some((posed, _, garment, capsules)) = fx.garments.posed.get(&entity).cloned() else {
        return out;
    };
    if posed != asset {
        return out;
    }
    let mut blend = 1.;
    if garment.simulation == og_physics::SIMULATION_VISUAL && garment.sleep_distance > 0. {
        let distance = scene
            .frame
            .camera
            .position
            .distance(world.w_axis.truncate());
        blend = (2. * (1. - distance / garment.sleep_distance)).clamp(0., 1.);
        if blend == 0. {
            return out;
        }
    }
    let Some(info) = fx.models.get(&asset) else {
        return out;
    };
    let Some(w) = fx.garments.welds.get_mut(&weld_key(asset, &garment)) else {
        return out;
    };
    let index = palettes
        .get(w.skin_index as usize)
        .copied()
        .unwrap_or(primary);
    let palette = &scene.objects.joint_palettes[index as usize].matrices;
    // SIMULATION_VISUAL: the renderer simulates it from this frame's
    // skinned pose, for looks only.
    let (points, targets, visual) = if garment.simulation == og_physics::SIMULATION_VISUAL {
        let (posed, normals) = pose(w, palette);
        let turn = world.inverse().transpose();
        let targets: std::sync::Arc<Vec<Vec3>> =
            std::sync::Arc::new(posed.iter().map(|p| world.transform_point3(*p)).collect());
        // The air where it is worn, in its gusts and the motors' pushes there,
        // as the tick's garments take it.
        let (min, max) = targets.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(min, max), p| (min.min(*p), max.max(*p)),
        );
        let body = visual_body(
            &garment,
            w,
            world,
            normals
                .iter()
                .map(|n| turn.transform_vector3(*n).normalize_or_zero())
                .collect(),
            capsules,
            physics
                .and_then(|p| p.gravity())
                .unwrap_or(Vec3::new(0.0, -9.81, 0.0)),
            physics.map_or(Vec3::ZERO, |p| p.air_at((min + max) * 0.5)),
            1.0 / scene.frame.tick_rate.max(1e-3),
        );
        let points = worn(w, palette, world).map_or_else(|| targets.clone(), std::sync::Arc::new);
        (points, targets, Some(std::sync::Arc::new(body)))
    } else {
        let Some(sim) = physics.and_then(|p| p.garment_points(Entity::from_bits(entity))) else {
            return out;
        };
        let n = w.rig.rest.len();
        if sim.points.len() != n || sim.targets.len() != n {
            return out;
        }
        (
            std::sync::Arc::new(sim.points),
            std::sync::Arc::new(sim.targets),
            None,
        )
    };
    let palette = std::sync::Arc::new(palette.to_vec());
    for (k, &p) in w.prims.iter().enumerate() {
        let zero = match w.zero[k] {
            Some(h) => h,
            None if w.wear != Wear::Painted => {
                let Some(h) = fx.skins[&info.id].meshes.as_ref().and_then(|m| m[p]) else {
                    continue;
                };
                h
            }
            None => {
                let Some(data) = info.meshes.get(p).and_then(|h| scene.mesh(*h)).cloned() else {
                    continue;
                };
                let v = data.vertices.len();
                let h = scene.add_skinned_mesh(
                    data,
                    SkinData {
                        joints: vec![[0; 4]; v],
                        weights: vec![[0.0; 4]; v],
                    },
                );
                w.zero[k] = Some(h);
                h
            }
        };
        let vertices = og_render::DeformedVertices {
            garment: Some(og_render::GarmentDeformation {
                blend,
                key: (entity, p),
                topology: w.draw[k].clone(),
                palette: palette.clone(),
                points: points.clone(),
                targets: targets.clone(),
                world,
                output_transform: Mat4::IDENTITY,
                visual: visual.clone(),
            }),
            ..Default::default()
        };
        out.insert((w.node, p), (zero, vertices));
    }
    out
}

/// A visual garment's solver settings: the component's, with each welded
/// point's reach as the tick's rule gives it (its freedom times
/// `maxDistance`, 0 within `pinTop` of the top at rest) and the skin's
/// normals in the world this frame (`normals`), which hold the backstop.
#[allow(clippy::too_many_arguments)]
fn visual_body(
    g: &Garment,
    w: &Weld,
    world: Mat4,
    normals: Vec<Vec3>,
    capsules: Vec<og_render::VisualCapsule>,
    gravity: Vec3,
    wind: Vec3,
    dt: f32,
) -> og_render::VisualBody {
    let scale = world.to_scale_rotation_translation().0.abs().max_element();
    let top = w.bind_rest.iter().fold(f32::MIN, |m, p| m.max(p.y));
    let pin = if w.rig.pins_baked {
        0.
    } else {
        g.pin_top.max(0.0)
    };
    let max = g.max_distance.max(0.0) * scale;
    let reach: Vec<f32> = w
        .bind_rest
        .iter()
        .zip(&w.rig.freedom)
        .map(|(p, f)| {
            if pin > 0.0 && p.y >= top - pin {
                0.0
            } else {
                f.clamp(0.0, 1.0) * max
            }
        })
        .collect();
    let pinned = (0..reach.len() as u32)
        .filter(|&i| reach[i as usize] <= 0.0)
        .collect();
    // Rest lengths at the drawn scale: the bind shape placed in the world.
    let rest = w
        .bind_rest
        .iter()
        .map(|p| world.transform_point3(*p))
        .collect();
    let fabric = g.cloth(w.rig.fabric);
    let (_, turn, _) = world.to_scale_rotation_translation();
    og_render::VisualBody {
        pinned,
        reach: reach.into(),
        // Hanging cloth goes where the legs push it, behind its skin too.
        backstop: if w.hang.is_some() && g.backstop_radius <= 0. {
            1e3
        } else {
            g.backstop.max(0.0) * scale
        },
        backstop_radius: g.backstop_radius.max(0.0) * scale,
        substeps: g.substeps.clamp(1, 16),
        keep: og_core::math::damping_keep(g.damping, dt / g.substeps.clamp(1, 16) as f32),
        gravity: gravity * g.gravity_scale,
        wind: g.wind + wind,
        gust: g.gust,
        drag: g.drag,
        lift: g.lift,
        density: fabric.density,
        radius: g.radius * scale,
        thickness: g.thickness * scale,
        friction: fabric.friction,
        fabric,
        garment: Some(og_render::VisualGarment {
            iterations: g.iterations,
            teleport_distance: g.teleport_distance * scale,
            rest: std::sync::Arc::new(rest),
            warp: std::sync::Arc::new(w.rig.warp.iter().map(|v| turn * *v).collect()),
            pieces: w.pieces.clone(),
            normals: std::sync::Arc::new(normals),
            capsules: std::sync::Arc::new(capsules),
        }),
        ..Default::default()
    }
}
