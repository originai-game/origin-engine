//! Clothes put on a body: each garment becomes a mesh of the body's own model,
//! on its skeleton. A garment without weights takes them from the body it lies
//! on ([`og_shape::mesh::worn`]); one made on another person's skeleton is
//! first laid along this one's bones.
use super::{GltfSource, plain};
use glam::{DMat3, DMat4, DQuat, DVec3};
use og_shape::mesh::{Solid, Weights, worn};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A file to put on, by the name its mesh takes.
pub struct Piece<'a> {
    pub name: String,
    pub bytes: Vec<u8>,
    pub read: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
}

/// The bones that follow one another, which say how a limb lies.
const CHAINS: [&[&str]; 5] = [
    &["hips", "spine", "chest", "upperChest", "neck", "head"],
    &[
        "leftShoulder",
        "leftUpperArm",
        "leftLowerArm",
        "leftHand",
        "leftMiddleProximal",
    ],
    &[
        "rightShoulder",
        "rightUpperArm",
        "rightLowerArm",
        "rightHand",
        "rightMiddleProximal",
    ],
    &["leftUpperLeg", "leftLowerLeg", "leftFoot", "leftToes"],
    &["rightUpperLeg", "rightLowerLeg", "rightFoot", "rightToes"],
];
/// The bones cloth hanging from the hips lies on.
const UNDER: [[&str; 2]; 9] = [
    ["hips", "spine"],
    ["hips", "leftUpperLeg"],
    ["hips", "rightUpperLeg"],
    ["leftUpperLeg", "leftLowerLeg"],
    ["rightUpperLeg", "rightLowerLeg"],
    ["leftLowerLeg", "leftFoot"],
    ["rightLowerLeg", "rightFoot"],
    ["leftFoot", "leftToes"],
    ["rightFoot", "rightToes"],
];
/// Joints this near each other (m) need no laying along.
const SAME: f64 = 0.005;

/// A mesh's vertices as a node places them at rest, in model space.
pub(super) struct Placed {
    pub node: usize,
    pub primitive: usize,
    pub points: Vec<DVec3>,
    /// What took each vertex there.
    by: Vec<DMat4>,
    pub triangles: Vec<[u32; 3]>,
    /// Per vertex, in the joints of its node's skin.
    pub weights: Vec<Weights>,
}

/// Each joint's rest transform times its inverse bind matrix.
fn palette(src: &GltfSource, worlds: &[DMat4], skin: &gltf::Skin<'_>) -> Vec<DMat4> {
    let reader = skin.reader(|b| Some(&src.buffers[b.index()].0));
    let mut binds = reader.read_inverse_bind_matrices().into_iter().flatten();
    skin.joints()
        .map(|j| {
            let bind = binds.next().map_or(DMat4::IDENTITY, |m| {
                glam::Mat4::from_cols_array_2d(&m).as_dmat4()
            });
            worlds[j.index()] * bind
        })
        .collect()
}

/// Every triangle primitive placed at rest; `lay` moves what follows a bone.
pub(super) fn placed(
    src: &GltfSource,
    of: &dyn Fn(&gltf::Node<'_>) -> bool,
    lay: &BTreeMap<usize, DMat4>,
) -> Result<Vec<Placed>, String> {
    let worlds = super::person::worlds(src);
    let coarse = super::lod_nodes(&src.doc);
    let mut out = Vec::new();
    for node in src.doc.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        if !of(&node) || coarse.contains(&node.index()) {
            continue;
        }
        let skin = node.skin();
        let palette: Option<Vec<DMat4>> = skin.as_ref().map(|s| {
            let own = palette(src, &worlds, s);
            let laid = |(j, m): (gltf::Node<'_>, DMat4)| {
                lay.get(&j.index()).copied().unwrap_or(DMat4::IDENTITY) * m
            };
            s.joints().zip(own).map(laid).collect()
        });
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(|b| Some(&src.buffers[b.index()].0));
            let at: Vec<DVec3> = reader
                .read_positions()
                .ok_or("a primitive has no POSITION")?
                .map(|p| DVec3::from(p.map(f64::from)))
                .collect();
            let weights: Vec<Weights> = match (reader.read_joints(0), reader.read_weights(0)) {
                (Some(j), Some(w)) if palette.is_some() => j
                    .into_u16()
                    .zip(w.into_f32())
                    .map(|(j, w)| {
                        Weights::from_raw((0..4).map(|k| (u32::from(j[k]), f64::from(w[k]))))
                    })
                    .collect(),
                _ => vec![Weights::default(); at.len()],
            };
            let joints = palette.as_ref().map_or(0, Vec::len);
            if weights.len() != at.len()
                || weights
                    .iter()
                    .any(|w| w.pairs().any(|p| p.0 as usize >= joints))
            {
                return Err("its joints and weights do not match its vertices and skin".into());
            }
            let by: Vec<DMat4> = weights
                .iter()
                .map(|w| match &palette {
                    Some(m) if w.weights[0] > 0.0 => blend(m, w),
                    _ => worlds[node.index()],
                })
                .collect();
            let points: Vec<DVec3> = at
                .iter()
                .zip(&by)
                .map(|(p, m)| m.transform_point3(*p))
                .collect();
            if let Some(v) = points.iter().position(|p| !p.is_finite()) {
                return Err(format!("vertex {v} of mesh {} is not finite", mesh.index()));
            }
            let corners: Vec<u32> = reader.read_indices().map_or_else(
                || (0..points.len() as u32).collect(),
                |i| i.into_u32().collect(),
            );
            if corners.iter().any(|&i| i as usize >= points.len()) {
                return Err(format!("mesh {} has an index out of range", mesh.index()));
            }
            out.push(Placed {
                node: node.index(),
                primitive: prim.index(),
                points,
                by,
                triangles: corners.as_chunks::<3>().0.to_vec(),
                weights,
            });
        }
    }
    Ok(out)
}

fn blend(palette: &[DMat4], w: &Weights) -> DMat4 {
    w.pairs()
        .fold(DMat4::ZERO, |sum, (j, w)| sum + palette[j as usize] * w)
}

/// One surface of several primitives, copies of a vertex along a seam joined.
pub(super) struct Surface {
    solid: Solid,
    /// The first vertex of each point: its primitive and index.
    first: Vec<(usize, usize)>,
    /// Per primitive and vertex, its point.
    pub point: Vec<Vec<u32>>,
}

pub(super) fn weld(all: &[Placed], by: DMat4) -> Surface {
    let (low, high) = bounds(all, by);
    let grain = (high - low).max_element().max(1e-6) * 1e-5;
    let mut met: BTreeMap<[i64; 3], u32> = BTreeMap::new();
    let mut s = Surface {
        solid: Solid::default(),
        first: Vec::new(),
        point: Vec::new(),
    };
    for (n, piece) in all.iter().enumerate() {
        let mut point = Vec::with_capacity(piece.points.len());
        for (v, p) in piece.points.iter().enumerate() {
            let p = by.transform_point3(*p);
            let key = ((p - low) / grain).to_array().map(|v| v.round() as i64);
            point.push(*met.entry(key).or_insert_with(|| {
                s.solid.positions.push(p);
                s.first.push((n, v));
                s.first.len() as u32 - 1
            }));
        }
        let joined = piece.triangles.iter().map(|t| t.map(|i| point[i as usize]));
        s.solid.triangles.extend(joined);
        s.point.push(point);
    }
    s
}

pub(super) fn bounds(all: &[Placed], by: DMat4) -> (DVec3, DVec3) {
    let none = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    all.iter().flat_map(|p| &p.points).fold(none, |(a, b), p| {
        let p = by.transform_point3(*p);
        (a.min(p), b.max(p))
    })
}

/// Where each named joint of a model stands at rest.
fn stands(src: &GltfSource) -> BTreeMap<String, (usize, DVec3)> {
    let worlds = super::person::worlds(src);
    src.doc
        .skins()
        .flat_map(|s| {
            s.joints()
                .map(|j| (j.index(), j.name().map(str::to_owned)))
                .collect::<Vec<_>>()
        })
        .filter_map(|(i, name)| Some((name?, (i, worlds[i].w_axis.truncate()))))
        .collect()
}

/// What lays a garment made on another person along this body, per joint of
/// the garment; empty when their joints stand in the same places or the two
/// share no limb.
fn lay(body: &BTreeMap<String, (usize, DVec3)>, src: &GltfSource) -> BTreeMap<usize, DMat4> {
    let own = stands(src);
    let mut out: BTreeMap<usize, DMat4> = BTreeMap::new();
    let mut apart = false;
    // A bigger person is wider too, by how much longer the trunk is.
    let trunk =
        |at: &BTreeMap<String, (usize, DVec3)>| Some(at.get("head")?.1.distance(at.get("hips")?.1));
    let wider = match (trunk(body), trunk(&own)) {
        (Some(is), Some(was)) if is > 0.0 && was > 0.0 => is / was,
        _ => 1.0,
    };
    for chain in CHAINS {
        let both: Vec<(usize, DVec3, DVec3)> = chain
            .iter()
            .filter_map(|n| Some((own.get(*n)?.0, own.get(*n)?.1, body.get(*n)?.1)))
            .collect();
        let mut turn = DMat3::IDENTITY * wider;
        for (k, &(node, from, to)) in both.iter().enumerate() {
            apart |= from.distance(to) > SAME;
            if let Some(&(_, a, b)) = both.get(k + 1)
                && let (Some(was), Some(is)) =
                    ((a - from).try_normalize(), (b - to).try_normalize())
            {
                // Turned onto the bone and drawn out to its length.
                let longer = b.distance(to) / a.distance(from) - wider;
                let along = DMat3::from_cols(was * was.x, was * was.y, was * was.z);
                turn = DMat3::from_quat(DQuat::from_rotation_arc(was, is))
                    * (DMat3::IDENTITY * wider + along * longer);
            } else {
                turn = turned(turn) * wider;
            }
            out.insert(
                node,
                DMat4::from_translation(to)
                    * DMat4::from_mat3(turn)
                    * DMat4::from_translation(-from),
            );
        }
    }
    if !apart {
        return BTreeMap::new();
    }
    // Any other bone goes with the one it hangs from.
    fn walk(n: &gltf::Node<'_>, above: DMat4, out: &mut BTreeMap<usize, DMat4>) {
        let own = *out.entry(n.index()).or_insert(above);
        for c in n.children() {
            walk(&c, own, out);
        }
    }
    let mut child = vec![false; src.doc.nodes().len()];
    for c in src.doc.nodes().flat_map(|n| n.children()) {
        child[c.index()] = true;
    }
    let hips = own.get("hips").and_then(|h| out.get(&h.0)).copied();
    for n in src.doc.nodes().filter(|n| !child[n.index()]) {
        walk(&n, hips.unwrap_or(DMat4::IDENTITY), &mut out);
    }
    out
}

/// The rotation in a turn that also draws out.
fn turned(m: DMat3) -> DMat3 {
    let x = m.x_axis.normalize_or(DVec3::X);
    let y = (m.y_axis - x * x.dot(m.y_axis)).normalize_or(x.any_orthonormal_vector());
    DMat3::from_cols(x, y, x.cross(y))
}

/// Puts the garments on the body, each as a new mesh of its model.
pub(super) fn dress(
    src: &GltfSource,
    out: &mut plain::Out,
    garments: &[(String, GltfSource)],
    keep_body: bool,
) -> Result<Vec<String>, String> {
    // The skin most of the body has.
    let mut sizes: BTreeMap<Vec<usize>, (usize, usize)> = BTreeMap::new();
    for node in src.doc.nodes() {
        if let (Some(mesh), Some(skin)) = (node.mesh(), node.skin()) {
            let count = mesh
                .primitives()
                .filter_map(|p| p.get(&gltf::Semantic::Positions));
            let joints = skin.joints().map(|j| j.index()).collect();
            sizes.entry(joints).or_insert((skin.index(), 0)).1 +=
                count.map(|a| a.count()).sum::<usize>();
        }
    }
    let Some((joints, &(skin, _))) = sizes.iter().max_by_key(|(_, s)| s.1) else {
        return Err("wear: the body has no skeleton to dress: give it one with `skeleton: {}`, or export it with its skin weights".into());
    };
    let skin = src.doc.skins().nth(skin).expect("a node's skin");
    let on = |n: &gltf::Node<'_>| {
        n.skin()
            .is_some_and(|s| s.joints().map(|j| j.index()).eq(joints.iter().copied()))
    };
    let pieces = placed(src, &on, &BTreeMap::new()).map_err(|e| format!("wear: the body: {e}"))?;
    let body = weld(&pieces, DMat4::IDENTITY);
    let weights: Vec<Weights> = body
        .first
        .iter()
        .map(|&(n, v)| pieces[n].weights[v])
        .collect();
    let binds = palette(src, &super::person::worlds(src), &skin);
    let stand = stands(src);
    let slots: BTreeMap<String, u32> = (skin.joints().enumerate())
        .filter_map(|(k, j)| Some((j.name()?.to_string(), k as u32)))
        .collect();
    // A garment made on the body as its file has it goes where the import's
    // front, up, pivot and height took the body.
    let moved = (src.doc.nodes())
        .filter(|n| n.name().is_some_and(|n| n.starts_with("og:")))
        .map(|n| super::person::worlds(src)[n.index()])
        .next();

    let mut shifts = Vec::new();
    for (name, g) in garments {
        shifts.push(append(out, g).map_err(|e| format!("wear: {name}: {e}"))?);
    }
    let scene = src.doc.default_scene().map_or(0, |s| s.index());
    let mut notes = Vec::new();
    // All the clothes, as they lie on the body.
    let mut cloth = Solid::default();
    let mut cloth_weights: Vec<Weights> = Vec::new();
    for ((name, g), shift) in garments.iter().zip(shifts) {
        let fail = |e: String| format!("wear: {name}: {e}");
        let laid = lay(&stand, g);
        let all = placed(g, &|_| true, &laid).map_err(fail)?;
        if all.iter().all(|p| p.triangles.is_empty()) {
            return Err(fail("the file draws no triangles".into()));
        }
        // Weights painted for these very bones are kept.
        let painted = |p: &Placed| -> Option<Vec<Weights>> {
            let skin = g.doc.nodes().nth(p.node)?.skin()?;
            let to: Vec<Option<u32>> = skin
                .joints()
                .map(|j| j.name().and_then(|n| slots.get(n)).copied())
                .collect();
            p.weights
                .iter()
                .map(|w| {
                    let all: Option<Vec<(u32, f64)>> =
                        w.pairs().map(|(j, w)| Some((to[j as usize]?, w))).collect();
                    all.filter(|a| !a.is_empty()).map(Weights::from_raw)
                })
                .collect()
        };
        let kept: Option<Vec<Vec<Weights>>> = all.iter().map(painted).collect();
        let (by, mut rows) = if let Some(rows) = kept {
            notes.push(format!(
                "wear: {name}: its weights name the body's own bones and are kept"
            ));
            (DMat4::IDENTITY, rows)
        } else {
            let ways = [Some(DMat4::IDENTITY), moved.filter(|_| laid.is_empty())];
            let mut best: Option<(usize, DMat4, Surface, worn::Worn)> = None;
            for by in ways.into_iter().flatten() {
                let cloth = weld(&all, by);
                let made = worn::wear(
                    &body.solid,
                    &weights,
                    &cloth.solid.positions,
                    &cloth.solid.triangles,
                );
                if let Some(made) = made {
                    let sure = made.sure.iter().filter(|s| **s).count();
                    if best.as_ref().is_none_or(|b| sure > b.0) {
                        best = Some((sure, by, cloth, made));
                    }
                }
            }
            let Some((sure, by, cloth, made)) = best else {
                let text = |(a, b): (DVec3, DVec3)| {
                    format!(
                        "x {:.2} to {:.2}, y {:.2} to {:.2}, z {:.2} to {:.2}",
                        a.x, b.x, a.y, b.y, a.z, b.z
                    )
                };
                return Err(fail(format!(
                    "it lies nowhere on the body. In metres it spans {}; the body {}. Export it from the scene where it is on the body, in the body's rest pose, or place it with front, up, pivot and height on its own import",
                    text(bounds(&all, DMat4::IDENTITY)),
                    text(bounds(&pieces, DMat4::IDENTITY)),
                )));
            };
            let count = made.sure.len();
            let share = 100.0 * sure as f64 / count as f64;
            let hung = match made.hung {
                0 => String::new(),
                n => format!("; {n} loose pieces follow the cloth they lie on"),
            };
            notes.push(format!("wear: {name}: {share:.0}% of {count} points lie on the body and have its weights, the rest are filled in between{hung}"));
            if share < 5.0 {
                notes.push(format!("warning: wear: {name}: hardly any of it lies on the body, so what it follows is a guess: check that it is in the body's rest pose and size"));
            }
            let rows = (cloth.point.iter())
                .map(|p| p.iter().map(|&i| made.weights[i as usize]).collect())
                .collect();
            (by, rows)
        };
        if !laid.is_empty() {
            notes.push(format!(
                "wear: {name}: made on another skeleton, laid along this one's bones"
            ));
        }

        let own = weld(&all, by);
        let plates: Vec<Vec<bool>> = (all.iter())
            .map(|p| super::cloth::plates(g, &super::cloth::primitive(g, p), p.points.len()))
            .collect::<Result<_, _>>()
            .map_err(fail)?;
        super::cloth::rigid(&all, &own, &plates, &mut rows);
        let arms: Vec<u32> = (slots.iter())
            .filter(|(n, _)| ["Arm", "Hand", "Shoulder"].iter().any(|p| n.contains(p)))
            .map(|(_, slot)| *slot)
            .collect();
        let sleeve = |w: &Weights| w.pairs().any(|(j, w)| w > 0.25 && arms.contains(&j));
        let may: Vec<bool> = (own.first.iter())
            .map(|&(n, v)| !sleeve(&rows[n][v]) && !plates[n][v])
            .collect();
        let hang = ["left", "right"]
            .map(|side| {
                (["UpperLeg", "LowerLeg", "Foot"].iter())
                    .map(|n| Some(stand.get(&format!("{side}{n}"))?.1))
                    .collect::<Option<worn::Leg>>()
            })
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .and_then(|legs| <[worn::Leg; 2]>::try_from(legs).ok())
            .and_then(|legs| worn::hangs(&body.solid, &own.solid, &may, &legs))
            .map(|hang| {
                let high = (own.solid.positions.iter()).fold(f64::MIN, |m, p| m.max(p.y));
                let on: Vec<Value> = (UNDER.iter())
                    .filter_map(|ends| {
                        let bone = *slots.get(ends[0])?;
                        let at = [stand.get(ends[0])?.1, stand.get(ends[1])?.1];
                        let thick = worn::flesh(&body.solid, &weights, bone, at, &own.solid, &hang);
                        Some(json!([ends[0], ends[1], thick[0], thick[1]]))
                    })
                    .collect();
                json!({"pinTop": high - hang.top, "pinFade": hang.free, "hem": hang.hem, "on": on})
            });

        let from = cloth.positions.len() as u32;
        cloth.positions.extend(own.solid.positions);
        cloth
            .triangles
            .extend(own.solid.triangles.iter().map(|t| t.map(|i| i + from)));
        cloth_weights.extend(own.first.iter().map(|&(n, v)| rows[n][v]));

        let mut meshes: BTreeMap<usize, Vec<Value>> = BTreeMap::new();
        for (p, rows) in all.iter().zip(&rows) {
            let to: Vec<DMat4> = (p.by.iter().zip(rows))
                .map(|(m, w)| blend(&binds, w).inverse() * by * *m)
                .collect();
            let mesh = g
                .doc
                .nodes()
                .nth(p.node)
                .and_then(|n| n.mesh())
                .expect("a placed mesh");
            let own = &g.json["meshes"][mesh.index()]["primitives"][p.primitive];
            let made = primitive(g, out, own, &to, rows, &shift).map_err(fail)?;
            meshes.entry(p.node).or_default().push(made);
        }
        let several = meshes.len() > 1;
        for (node, primitives) in meshes {
            let own = g.doc.nodes().nth(node).expect("a placed node");
            let name = match own.name().filter(|_| several) {
                Some(part) => format!("{name}.{part}"),
                None => name.clone(),
            };
            let mut mesh = json!({"name": name, "primitives": primitives});
            let source = &g.json["meshes"][own.mesh().expect("a placed mesh").index()];
            for key in ["weights", "extras"] {
                if let Some(v) = source.get(key) {
                    mesh[key] = v.clone();
                }
            }
            if let Some(hang) = &hang {
                if !mesh["extras"].is_object() {
                    mesh["extras"] = json!({});
                }
                mesh["extras"]["ogHang"] = hang.clone();
            }
            let list = out.list("meshes");
            list.push(mesh);
            let at = list.len() - 1;
            let list = out.list("nodes");
            list.push(json!({"name": name, "mesh": at, "skin": skin.index()}));
            let node = list.len() - 1;
            out.json["scenes"][scene]["nodes"]
                .as_array_mut()
                .ok_or("wear: the body has no scene")?
                .push(json!(node));
            notes.push(match &hang {
                Some(h) => format!(
                    "wear: {name} is mesh {at}; it hangs from {:.2} m below its top, and world.instantiate makes that cloth (og.Garment on the entity has its settings; remove it to leave the skeleton's)",
                    h["pinTop"].as_f64().unwrap_or_default()
                ),
                None => format!("wear: {name} is mesh {at} (og.Garment `mesh: {at}` makes it cloth)"),
            });
        }
    }
    if !keep_body {
        let under = worn::drawn_in(&body.solid, &weights, &cloth, &cloth_weights);
        draw_in(src, out, &pieces, &body, &under.moves)?;
        hold_in(src, out, &pieces, &body, &under)?;
        let moves = under.moves;
        let most = moves.iter().map(|m| m.length()).fold(0.0, f64::max);
        if most > 0.0 {
            let count = moves.iter().filter(|m| **m != DVec3::ZERO).count();
            notes.push(format!("wear: {count} of the body's {} points lie close under the clothes and are drawn in by up to {:.0} mm, so as not to come through them (`keepBody: true` leaves them)", moves.len(), most * 1000.0));
        }
    }
    Ok(notes)
}

/// The mesh a piece is of; none when two nodes draw it, so it lies in two places.
fn drawn_once(src: &GltfSource, piece: &Placed) -> Option<usize> {
    let mesh = |node: usize| src.json["nodes"][node]["mesh"].as_u64();
    let own = mesh(piece.node);
    let drawn = (0..src.doc.nodes().len()).filter(|&n| mesh(n) == own);
    (drawn.count() == 1).then_some(own? as usize)
}

/// Writes the body's vertices where the clothes over them put them.
fn draw_in(
    src: &GltfSource,
    out: &mut plain::Out,
    pieces: &[Placed],
    body: &Surface,
    moves: &[DVec3],
) -> Result<(), String> {
    // Primitives that share their vertices go on sharing them.
    let mut made: BTreeMap<u64, usize> = BTreeMap::new();
    for (piece, points) in pieces.iter().zip(&body.point) {
        let Some(mesh) = drawn_once(src, piece) else {
            continue;
        };
        if points.iter().all(|&i| moves[i as usize] == DVec3::ZERO) {
            continue;
        }
        let id = src.json["meshes"][mesh]["primitives"][piece.primitive]["attributes"]["POSITION"]
            .as_u64()
            .ok_or("wear: the body: a bad POSITION")?;
        let new = match made.get(&id) {
            Some(new) => *new,
            None => {
                let (mut values, n) = plain::read_accessor(&src.json, &src.buffers, id as usize)?;
                for ((v, m), &i) in values.chunks_exact_mut(n).zip(&piece.by).zip(points) {
                    let by = m.inverse().transform_vector3(moves[i as usize]).as_vec3();
                    for (v, by) in v.iter_mut().zip(by.to_array()) {
                        *v += by;
                    }
                }
                let new = out.accessor(&json!({"type": "VEC3"}), &values, n, 5126, true, None);
                made.insert(id, new);
                new
            }
        };
        out.json["meshes"][mesh]["primitives"][piece.primitive]["attributes"]["POSITION"] =
            json!(new);
    }
    Ok(())
}

/// Keeps what the body's expressions and shapes push out under its clothes:
/// all of them at once bring the skin up to the cloth and not through it.
fn hold_in(
    src: &GltfSource,
    out: &mut plain::Out,
    pieces: &[Placed],
    body: &Surface,
    under: &worn::Under,
) -> Result<(), String> {
    for (piece, points) in pieces.iter().zip(&body.point) {
        let Some(mesh) = drawn_once(src, piece) else {
            continue;
        };
        let targets = &src.json["meshes"][mesh]["primitives"][piece.primitive]["targets"];
        // Each that moves points, with how far.
        let mut moved: Vec<(usize, Vec<f32>)> = Vec::new();
        for (k, target) in targets.as_array().into_iter().flatten().enumerate() {
            if let Some(id) = target["POSITION"].as_u64() {
                moved.push((
                    k,
                    plain::read_accessor(&src.json, &src.buffers, id as usize)?.0,
                ));
            }
        }
        let mut changed = vec![false; moved.len()];
        for (v, (&i, by)) in points.iter().zip(&piece.by).enumerate() {
            let Some((way, room)) = under.room[i as usize] else {
                continue;
            };
            let at = |values: &[f32]| {
                DVec3::from_slice(&[0, 1, 2].map(|c| f64::from(values[v * 3 + c])))
            };
            let outward: Vec<f64> = (moved.iter())
                .map(|(_, values)| by.transform_vector3(at(values)).dot(way).max(0.0))
                .collect();
            let all: f64 = outward.iter().sum();
            if all <= room {
                continue;
            }
            let back = by.inverse().transform_vector3(way) * (1.0 - room / all);
            for (((_, values), far), changed) in moved.iter_mut().zip(outward).zip(&mut changed) {
                if far > 0.0 {
                    let to = (at(values) - back * far).as_vec3().to_array();
                    values[v * 3..v * 3 + 3].copy_from_slice(&to);
                    *changed = true;
                }
            }
        }
        for ((k, values), _) in moved.iter().zip(changed).filter(|m| m.1) {
            let new = out.accessor(&json!({"type": "VEC3"}), values, 3, 5126, true, None);
            out.json["meshes"][mesh]["primitives"][piece.primitive]["targets"][*k]["POSITION"] =
                json!(new);
        }
    }
    Ok(())
}

/// A garment's primitive among the body's, its vertices where the new weights
/// leave them in place.
fn primitive(
    g: &GltfSource,
    out: &mut plain::Out,
    own: &Value,
    to: &[DMat4],
    rows: &[Weights],
    shift: &Shift,
) -> Result<Value, String> {
    let mut p = own.clone();
    let mut place = |attrs: &mut Value, delta: bool| -> Result<(), String> {
        let attrs = attrs.as_object_mut().ok_or("a bad primitive")?;
        attrs.retain(|k, _| !k.starts_with("JOINTS_") && !k.starts_with("WEIGHTS_"));
        for (name, id) in attrs {
            let at = id.as_u64().ok_or("a bad attribute")? as usize;
            if !matches!(name.as_str(), "POSITION" | "NORMAL" | "TANGENT") {
                *id = json!(at + shift.accessors);
                continue;
            }
            let (mut values, n) = plain::read_accessor(&g.json, &g.buffers, at)?;
            if values.len() != n * to.len() {
                return Err(format!("{name} does not match POSITION"));
            }
            for (v, m) in values.chunks_exact_mut(n).zip(to) {
                let a = DVec3::new(v[0].into(), v[1].into(), v[2].into());
                let b = match name.as_str() {
                    "POSITION" if delta => m.transform_vector3(a),
                    "POSITION" => m.transform_point3(a),
                    "NORMAL" => DMat3::from_mat4(*m).inverse().transpose() * a,
                    _ => m.transform_vector3(a),
                };
                let b = if name == "POSITION" || delta {
                    b
                } else {
                    b.normalize_or(a)
                };
                v[..3].copy_from_slice(&b.as_vec3().to_array());
            }
            let like = json!({"type": g.json["accessors"][at]["type"]});
            *id = json!(out.accessor(&like, &values, n, 5126, name == "POSITION", None));
        }
        Ok(())
    };
    place(&mut p["attributes"], false)?;
    for target in (p.get_mut("targets").and_then(Value::as_array_mut))
        .into_iter()
        .flatten()
    {
        place(target, true)?;
    }
    for (key, by) in [("indices", shift.accessors), ("material", shift.materials)] {
        if let Some(i) = p[key].as_u64() {
            p[key] = json!(i as usize + by);
        }
    }
    if let Some(all) = p.get_mut("extensions").and_then(Value::as_object_mut) {
        // Both are tables of the file the garment came from.
        all.remove("KHR_materials_variants");
        all.remove(super::skeleton::PARTS);
    }
    let joints: Vec<[u16; 4]> = rows.iter().map(|w| w.bones.map(|b| b as u16)).collect();
    let weights: Vec<f32> = rows
        .iter()
        .flat_map(|w| w.weights.map(|w| w as f32))
        .collect();
    let view = out.view(bytemuck::cast_slice(&joints));
    let accessors = out.list("accessors");
    accessors
        .push(json!({"bufferView":view,"componentType":5123,"type":"VEC4","count":joints.len()}));
    p["attributes"]["JOINTS_0"] = json!(accessors.len() - 1);
    p["attributes"]["WEIGHTS_0"] =
        json!(out.accessor(&json!({"type":"VEC4"}), &weights, 4, 5126, false, None));
    Ok(p)
}

/// Where a garment's lists begin among the body's.
struct Shift {
    accessors: usize,
    materials: usize,
}

/// Takes in a garment's buffers, images and materials. Before any view is
/// written: what is made goes in the buffer after them all.
fn append(out: &mut plain::Out, g: &GltfSource) -> Result<Shift, String> {
    fn shift(v: &mut Value, by: usize) {
        if let Some(i) = v.as_u64() {
            *v = json!(i as usize + by);
        }
    }
    fn textures(v: &mut Value, by: usize) {
        for (key, v) in v.as_object_mut().into_iter().flatten() {
            if key.ends_with("Texture") && v["index"].is_u64() {
                shift(&mut v["index"], by);
            }
            textures(v, by);
        }
    }
    let mut json = g.json.clone();
    let buffers = out.buffers.len();
    let mut at = BTreeMap::new();
    for key in [
        "bufferViews",
        "accessors",
        "images",
        "samplers",
        "textures",
        "materials",
    ] {
        at.insert(key, out.list(key).len());
    }
    for b in &g.buffers {
        out.list("buffers").push(json!({"byteLength": b.0.len()}));
        out.buffers.push(b.0.clone());
    }
    for key in at.keys().copied().collect::<Vec<_>>() {
        let mut items = match json[key].take() {
            Value::Array(items) => items,
            _ => continue,
        };
        for (i, v) in items.iter_mut().enumerate() {
            match key {
                "bufferViews" => shift(&mut v["buffer"], buffers),
                "accessors" => {
                    shift(&mut v["bufferView"], at["bufferViews"]);
                    for part in ["indices", "values"] {
                        if v["sparse"][part].is_object() {
                            shift(&mut v["sparse"][part]["bufferView"], at["bufferViews"]);
                        }
                    }
                }
                "images" if v["bufferView"].is_u64() => {
                    shift(&mut v["bufferView"], at["bufferViews"])
                }
                "images" if !v["uri"].as_str().is_some_and(|u| u.starts_with("data:")) => {
                    // A file beside the garment comes into the model.
                    let data: &[u8] = &g.images[i];
                    let mime = image::guess_format(data).map_err(|e| format!("image {i}: {e}"))?;
                    out.list("buffers").push(json!({"byteLength": data.len()}));
                    out.buffers.push(data.to_vec());
                    let buffer = out.buffers.len() - 1;
                    *v = json!({"mimeType": mime.to_mime_type(), "og:buffer": buffer, "byteLength": data.len()});
                }
                "textures" => {
                    shift(&mut v["source"], at["images"]);
                    shift(&mut v["sampler"], at["samplers"]);
                }
                "materials" => textures(v, at["textures"]),
                _ => {}
            }
        }
        out.list(key).extend(items);
    }
    for i in at["images"]..out.list("images").len() {
        let image = &out.json["images"][i];
        if let Some(buffer) = image["og:buffer"].as_u64() {
            let (length, mime) = (image["byteLength"].clone(), image["mimeType"].clone());
            let views = out.list("bufferViews");
            views.push(json!({"buffer": buffer, "byteLength": length}));
            let view = views.len() - 1;
            out.json["images"][i] = json!({"bufferView": view, "mimeType": mime});
        }
    }
    // Lists that stay empty are not valid glTF.
    for key in at.keys() {
        if out.json[*key].as_array().is_some_and(Vec::is_empty) {
            out.json.as_object_mut().expect("a glTF").remove(*key);
        }
    }
    for name in g.json["extensionsUsed"].as_array().into_iter().flatten() {
        let used = out.list("extensionsUsed");
        if !used.contains(name) {
            used.push(name.clone());
        }
    }
    Ok(Shift {
        accessors: at["accessors"],
        materials: at["materials"],
    })
}

/// The body's file with the garments on it.
pub(crate) fn dressed(
    src: &GltfSource,
    garments: &[(String, GltfSource)],
    keep_body: bool,
) -> Result<(Vec<u8>, Vec<String>), String> {
    let mut json = src.json.clone();
    let mut buffers: Vec<_> = src.buffers.iter().map(|b| b.0.clone()).collect();
    let mut out = plain::Out {
        json: &mut json,
        buffers: &mut buffers,
        extra: Vec::new(),
    };
    let notes = dress(src, &mut out, garments, keep_body)?;
    super::asset::embed_images(src, &mut out)?;
    out.extra_buffer();
    Ok((super::asset::pack(json, buffers)?, notes))
}
