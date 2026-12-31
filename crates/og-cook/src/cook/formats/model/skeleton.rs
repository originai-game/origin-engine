//! `skeleton` of a model import: a mesh without bones gets a skeleton and skin
//! weights. The mesh is filled in as cells ([`solid`]), its joints are
//! measured on the limbs that shows ([`human`], [`quadruped`]), each vertex is given to a
//! limb ([`parts`]) and each limb is weighted along its own bones only
//! ([`weigh`]). What the rest of the cook then reads is an ordinary skinned
//! glTF ([`write`]).
use super::{GltfSource, plain};
use crate::cook::cache::{self, Store};
use crate::cook::source_schemas::world::import as input;
use crate::format::Area;
use glam::{DMat4, DVec3};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;

mod human;
mod parts;
mod quadruped;
mod solid;
mod weigh;
mod write;

use solid::Solid;
pub(super) use write::PARTS;

/// The label of what is no limb's; a limb's is its index and one.
const TRUNK: u8 = 0;

/// Where joints were found, and what kept others from being.
#[derive(Default)]
struct Found {
    joints: BTreeMap<String, DVec3>,
    /// Where a last bone ends, when its limb does not say.
    ends: BTreeMap<String, DVec3>,
    problems: Vec<Problem>,
    notes: Vec<String>,
}

impl Found {
    fn set(&mut self, name: &str, at: DVec3) {
        self.joints.insert(name.into(), at);
    }
}

/// Why `joints` were not found: it does not matter once they are given. `*`
/// is no joint's place but the model's.
struct Problem {
    joints: Vec<&'static str>,
    why: String,
}

/// The drawn surface with coincident vertices as one.
struct Surface {
    points: Vec<DVec3>,
    normals: Vec<DVec3>,
    /// sRGB, 0..1.
    colours: Vec<DVec3>,
    triangles: Vec<[u32; 3]>,
    around: Vec<Vec<u32>>,
    pieces: Vec<Piece>,
}

/// A primitive as one node places it.
struct Piece {
    node: usize,
    primitive: usize,
    /// Each source vertex's point.
    point: Vec<u32>,
    triangles: Vec<[u32; 3]>,
    /// Where its triangles start in the surface's.
    first: usize,
}

struct Bone {
    name: String,
    parent: Option<usize>,
    head: DVec3,
    tail: Option<DVec3>,
}

/// The plane a limb begins at.
#[derive(Clone, Copy)]
struct Root {
    at: DVec3,
    way: DVec3,
}

impl Root {
    fn past(&self, p: DVec3) -> f64 {
        (p - self.at).dot(self.way)
    }
}

/// Bones in a row that one part of the surface follows.
struct Limb {
    name: String,
    /// The part it grows out of.
    on: u8,
    bones: Vec<usize>,
    /// The bones' joints and the last one's end.
    line: Vec<DVec3>,
    /// Its flesh's usual thickness, from the middle.
    thick: f64,
    /// None for a person's leg, whose hip the trunk's cloth shares.
    root: Option<Root>,
    /// How far along from its root it is still inside the part it grows out
    /// of: an animal's foreleg shows only from the elbow.
    deep: f64,
    /// Its last bone turns all of what is past it.
    rigid: bool,
}

impl Limb {
    /// How far past where it leaves the trunk a point is, along it.
    fn start(&self, p: DVec3) -> f64 {
        let way = (self.line[1] - self.line[0]).normalize_or_zero();
        self.root.map_or(0.0, |r| (p - r.at).dot(way) - self.deep)
    }

    /// How far a point is from where the limb grows out of its part.
    fn off_root(&self, p: DVec3) -> Option<f64> {
        let root = self.root?.at;
        let way = (self.line[1] - self.line[0]).normalize_or_zero();
        let along = (p - root).dot(way).clamp(0.0, self.deep);
        Some(
            (root + way * along)
                .distance(p)
                .min(self.line[0].distance(p)),
        )
    }
}

struct Rig {
    bones: Vec<Bone>,
    trunk: Limb,
    limbs: Vec<Limb>,
    /// A person's: how high the legs part, and the body's height by its
    /// shoulders: a big head or hat adds nothing.
    person: Option<Person>,
    /// Its author gave all its bones: no measure says what only touches.
    given: bool,
}

#[derive(Clone, Copy)]
struct Person {
    crotch: f64,
    size: f64,
}

/// Whether the cook gave the model the skeleton of something that is no
/// person: its names and hind legs are not to be read as one's.
pub(crate) fn beast(src: &GltfSource) -> bool {
    src.json["extensions"][PARTS]["person"] == false
}

/// The model bound, from the cook's cache when it holds it: a GLB, and what
/// the report says of it.
pub(crate) fn bound(
    bytes: &[u8],
    read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    d: &input::Skeleton,
    settings: &[u8],
    cache: Option<&Path>,
) -> Result<(Vec<u8>, Vec<String>), String> {
    let files = RefCell::new(Vec::new());
    let read = |name: &str| {
        let bytes = read(name)?;
        files.borrow_mut().push((name.to_string(), bytes.clone()));
        Ok(bytes)
    };
    // What the model names beside itself is part of what it is.
    super::load_source(bytes, &read)?;
    let mut inputs = vec![bytes, settings];
    let named = files.take();
    for (name, bytes) in &named {
        inputs.extend([name.as_bytes(), bytes.as_slice()]);
    }
    let key = cache::key(&[Area::Model], "skeleton", &inputs);
    let store = cache.map(|p| Store::new(p.to_owned()));
    if let Some(made) = store
        .as_ref()
        .and_then(|s| s.action(&key))
        .and_then(|(bytes, _)| {
            let (len, rest) = bytes.split_first_chunk::<4>()?;
            let (notes, glb) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
            Some((glb.to_vec(), serde_json::from_slice(notes).ok()?))
        })
    {
        return Ok(made);
    }
    let (glb, notes) = super::asset::process(bytes, &read, super::asset::Edit::Skeleton(d))?;
    if let Some(store) = store {
        let text = serde_json::to_vec(&notes).map_err(|e| e.to_string())?;
        let mut kept = (text.len() as u32).to_le_bytes().to_vec();
        kept.extend(text);
        kept.extend(&glb);
        let _ = store.put_action(&key, &kept, &[]);
    }
    Ok((glb, notes))
}

/// The model with a skeleton of its own, or what was missing for one.
pub(super) fn bind(
    src: &GltfSource,
    out: &mut plain::Out,
    d: &input::Skeleton,
) -> Result<Vec<String>, String> {
    if src.doc.skins().next().is_some() {
        return Err("skeleton: the model already has a skeleton and skin weights; remove `skeleton` and use relaxSkin to repair them".into());
    }
    if src
        .doc
        .nodes()
        .any(|n| n.extension_value("MSFT_lod").is_some())
    {
        return Err("skeleton: the model carries levels of detail; give the full model and let `lods` make them".into());
    }
    let mut surface = gather(src)?;
    let mut solid = Solid::new(&surface.points, &surface.triangles);
    let mut notes = Vec::new();
    let (low, high) = surface
        .points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p.y), b.max(p.y))
        });
    let feet = quadruped::feet(&solid, low, high - low);
    let body = d.body.unwrap_or(match feet.len() {
        4 => input::Body::Quadruped,
        0..=3 => input::Body::Humanoid,
        // Cloth and the bones of a bare shin, over two feet.
        _ if human::standing(&solid, low, high - low).len() == 2 => input::Body::Humanoid,
        n => {
            return Err(format!(
                "skeleton: {n} limbs reach the ground: this is neither a person nor a four-legged animal. Give body: 'custom' with bones, or say which it is with body"
            ));
        }
    });
    // An animal is seldom made standing along an axis.
    let mut turn = DMat4::IDENTITY;
    if body == input::Body::Quadruped && feet.len() == 4 {
        let way = quadruped::facing(&surface.points, &feet, high - low).map_err(|e| {
            format!("skeleton: no four-legged animal's skeleton fits this model; {e}")
        })?;
        let askew = og_core::math::double::atan2(way.x, way.z);
        if askew.abs() > std::f64::consts::FRAC_PI_4 {
            let to = |x: bool, plus: bool| match (x, plus) {
                (true, true) => ("+X", "+x"),
                (true, false) => ("-X", "-x"),
                _ => ("-Z", "-z"),
            };
            let (is, front) = to(way.x.abs() > way.z.abs(), way.x > 0.0);
            return Err(format!(
                "skeleton: the animal faces {is}: turn it to +Z with front: '{front}'"
            ));
        }
        if askew.abs() > 0.02 {
            let (sin, cos) = og_core::math::double::sin_cos(-askew);
            turn.x_axis = glam::DVec4::new(cos, 0.0, -sin, 0.0);
            turn.z_axis = glam::DVec4::new(sin, 0.0, cos, 0.0);
            for p in &mut surface.points {
                *p = turn.transform_point3(*p);
            }
            for n in &mut surface.normals {
                *n = turn.transform_vector3(*n);
            }
            solid = Solid::new(&surface.points, &surface.triangles);
            notes.push(format!(
                "skeleton: it stood {:.0} degrees off +Z and was turned to face it; joints are measured after that",
                askew.abs().to_degrees()
            ));
        }
    }
    let mut rig = plan(&solid, &surface, d, body, &mut notes)?;
    let mut label = if rig.given {
        parts::by_way(&solid, &surface, &rig)
    } else {
        parts::assign(&solid, &surface, &rig)
    };
    let mut pins = vec![None; surface.points.len()];
    for part in &d.parts {
        let (l, pin) = rig.part(&part.part).ok_or_else(|| {
            let names: Vec<&str> = rig.bones.iter().map(|b| b.name.as_str()).collect();
            format!(
                "skeleton.parts: no part is named '{}'; parts: torso, {}",
                part.part,
                names.join(", ")
            )
        })?;
        let (lo, hi) = (DVec3::from(part.min), DVec3::from(part.max));
        let mut held = 0;
        for (i, &p) in surface.points.iter().enumerate() {
            if p.cmpge(lo).all()
                && p.cmple(hi).all()
                && part
                    .color
                    .is_none_or(|c| surface.colours[i].distance(DVec3::from(c)) < 0.15)
            {
                (label[i], pins[i]) = (l, pin);
                held += 1;
            }
        }
        if held == 0 {
            return Err(format!(
                "skeleton.parts: the box given to '{}' holds none of the surface",
                part.part
            ));
        }
    }
    let skin = weigh::weigh(&solid, &surface, &mut rig, &label, &pins, d.hem, &mut notes)?;
    write::write(src, out, &surface, turn, &rig, &skin)?;
    Ok(notes)
}

impl Rig {
    /// The part a name gives, and the one bone all of it follows when it is
    /// no whole limb's.
    fn part(&self, name: &str) -> Option<(u8, Option<usize>)> {
        if name == "torso" {
            return Some((TRUNK, None));
        }
        if let Some(i) = self.limbs.iter().position(|l| l.name == name) {
            return Some((i as u8 + 1, None));
        }
        let bone = self.bones.iter().position(|b| b.name == name)?;
        let limb = self.limbs.iter().position(|l| l.bones.contains(&bone));
        Some((limb.map_or(TRUNK, |i| i as u8 + 1), Some(bone)))
    }
}

/// Where each node stands.
fn worlds(src: &GltfSource) -> Vec<DMat4> {
    let mut world = vec![DMat4::IDENTITY; src.doc.nodes().len()];
    let mut parent = vec![None; world.len()];
    for n in src.doc.nodes() {
        for c in n.children() {
            parent[c.index()] = Some(n.index());
        }
    }
    let locals: Vec<DMat4> = src
        .doc
        .nodes()
        .map(|n| DMat4::from_cols_array_2d(&n.transform().matrix().map(|c| c.map(f64::from))))
        .collect();
    for (i, m) in world.iter_mut().enumerate() {
        let (mut at, mut steps) = (Some(i), 0);
        while let Some(k) = at.filter(|_| steps <= locals.len()) {
            *m = locals[k] * *m;
            at = parent[k];
            steps += 1;
        }
    }
    world
}

fn gather(src: &GltfSource) -> Result<Surface, String> {
    let world = worlds(src);
    let mut raw: Vec<(Piece, Vec<DVec3>, Vec<DVec3>)> = Vec::new();
    let mut images = BTreeMap::new();
    for node in src.doc.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let m = world[node.index()];
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(|b| Some(&src.buffers[b.index()].0));
            let points: Vec<DVec3> = reader
                .read_positions()
                .ok_or("skeleton: a primitive has no POSITION")?
                .map(|p| m.transform_point3(DVec3::from(p.map(f64::from))))
                .collect();
            if points.iter().any(|p| !p.is_finite()) {
                return Err("skeleton: a position is not finite".into());
            }
            let corners: Vec<u32> = reader.read_indices().map_or_else(
                || (0..points.len() as u32).collect(),
                |i| i.into_u32().collect(),
            );
            if corners.iter().any(|&i| i as usize >= points.len()) {
                return Err("skeleton: an index is out of range".into());
            }
            let base = prim.material().pbr_metallic_roughness();
            let factor = DVec3::from_slice(&base.base_color_factor().map(f64::from));
            let tint: Vec<DVec3> = reader.read_colors(0).map_or_else(Vec::new, |c| {
                c.into_rgb_f32()
                    .map(|c| DVec3::from(c.map(f64::from)))
                    .collect()
            });
            let map = base.base_color_texture();
            let uvs: Vec<[f32; 2]> = map
                .as_ref()
                .and_then(|t| reader.read_tex_coords(t.tex_coord()))
                .map_or_else(Vec::new, |t| t.into_f32().collect());
            if let Some(t) = &map {
                let i = t.texture().source().index();
                images
                    .entry(i)
                    .or_insert_with(|| super::super::texture::decode(&src.images[i]).ok());
            }
            let image = map.and_then(|t| images[&t.texture().source().index()].as_ref());
            let colours = (0..points.len())
                .map(|i| {
                    let texel = match (image, uvs.get(i)) {
                        (Some(image), Some(uv)) => {
                            let at = |v: f32, n: u32| {
                                (f64::from(v - v.floor()) * f64::from(n)) as u32 % n.max(1)
                            };
                            let (x, y) = (at(uv[0], image.width), at(uv[1], image.height));
                            let k = 4 * (x + image.width * y) as usize;
                            DVec3::from([0, 1, 2].map(|c| f64::from(image.rgba[k + c]) / 255.0))
                        }
                        _ => DVec3::ONE,
                    };
                    let tint = tint.get(i).copied().unwrap_or(DVec3::ONE) * factor;
                    texel * DVec3::from(tint.to_array().map(|v| v.max(0.0).sqrt()))
                })
                .collect();
            raw.push((
                Piece {
                    node: node.index(),
                    primitive: prim.index(),
                    point: Vec::new(),
                    triangles: corners.as_chunks::<3>().0.to_vec(),
                    first: 0,
                },
                points,
                colours,
            ));
        }
    }
    let (mut lo, mut hi) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    for p in raw.iter().flat_map(|r| &r.1) {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let size = (hi - lo).max_element();
    if !(size.is_finite() && size > 0.0) {
        return Err("skeleton: the model draws no triangles".into());
    }
    // Copies of a vertex along a UV seam move as one.
    let grain = size * 1e-5;
    let mut welded: BTreeMap<[i64; 3], u32> = BTreeMap::new();
    let mut s = Surface {
        points: Vec::new(),
        normals: Vec::new(),
        colours: Vec::new(),
        triangles: Vec::new(),
        around: Vec::new(),
        pieces: Vec::new(),
    };
    let mut copies = Vec::new();
    for (mut piece, points, colours) in raw {
        for (p, c) in points.into_iter().zip::<Vec<DVec3>>(colours) {
            let key = ((p - lo) / grain).to_array().map(|v| v.round() as i64);
            let at = *welded.entry(key).or_insert_with(|| {
                s.points.push(p);
                s.colours.push(DVec3::ZERO);
                copies.push(0.0);
                s.points.len() as u32 - 1
            });
            s.colours[at as usize] += c;
            copies[at as usize] += 1.0;
            piece.point.push(at);
        }
        piece.first = s.triangles.len();
        s.triangles.extend(
            piece
                .triangles
                .iter()
                .map(|t| t.map(|i| piece.point[i as usize])),
        );
        s.pieces.push(piece);
    }
    for (c, n) in s.colours.iter_mut().zip(copies) {
        *c /= n;
    }
    s.normals = vec![DVec3::ZERO; s.points.len()];
    s.around = vec![Vec::new(); s.points.len()];
    for t in &s.triangles {
        let [a, b, c] = t.map(|i| s.points[i as usize]);
        let n = (b - a).cross(c - a);
        for k in 0..3 {
            s.normals[t[k] as usize] += n;
            if t[k] != t[(k + 1) % 3] {
                s.around[t[k] as usize].push(t[(k + 1) % 3]);
                s.around[t[(k + 1) % 3] as usize].push(t[k]);
            }
        }
    }
    for n in &mut s.normals {
        *n = n.normalize_or_zero();
    }
    for a in &mut s.around {
        a.sort_unstable();
        a.dedup();
    }
    Ok(s)
}

fn list(joints: &BTreeMap<String, DVec3>) -> String {
    joints
        .iter()
        .map(|(n, p)| format!("{n}: [{:.3}, {:.3}, {:.3}]", p.x, p.y, p.z))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A person's bones, parents first, in the rows that parts follow.
const PERSON: [&[(&str, &str)]; 5] = [
    &[
        ("hips", ""),
        ("spine", "hips"),
        ("chest", "spine"),
        ("upperChest", "chest"),
        ("neck", "upperChest"),
        ("head", "neck"),
    ],
    &[
        ("leftUpperArm", "leftShoulder"),
        ("leftLowerArm", "leftUpperArm"),
        ("leftHand", "leftLowerArm"),
    ],
    &[
        ("rightUpperArm", "rightShoulder"),
        ("rightLowerArm", "rightUpperArm"),
        ("rightHand", "rightLowerArm"),
    ],
    &[
        ("leftUpperLeg", "hips"),
        ("leftLowerLeg", "leftUpperLeg"),
        ("leftFoot", "leftLowerLeg"),
        ("leftToes", "leftFoot"),
    ],
    &[
        ("rightUpperLeg", "hips"),
        ("rightLowerLeg", "rightUpperLeg"),
        ("rightFoot", "rightLowerLeg"),
        ("rightToes", "rightFoot"),
    ],
];
const ANIMAL: [&[(&str, &str)]; 6] = [
    &[
        ("hips", ""),
        ("spine", "hips"),
        ("chest", "spine"),
        ("neck", "chest"),
        ("neck2", "neck"),
        ("head", "neck2"),
    ],
    &[
        ("leftFrontUpperLeg", "chest"),
        ("leftFrontLowerLeg", "leftFrontUpperLeg"),
        ("leftFrontFoot", "leftFrontLowerLeg"),
        ("leftFrontToes", "leftFrontFoot"),
    ],
    &[
        ("rightFrontUpperLeg", "chest"),
        ("rightFrontLowerLeg", "rightFrontUpperLeg"),
        ("rightFrontFoot", "rightFrontLowerLeg"),
        ("rightFrontToes", "rightFrontFoot"),
    ],
    &[
        ("leftHindUpperLeg", "hips"),
        ("leftHindLowerLeg", "leftHindUpperLeg"),
        ("leftHindFoot", "leftHindLowerLeg"),
        ("leftHindToes", "leftHindFoot"),
    ],
    &[
        ("rightHindUpperLeg", "hips"),
        ("rightHindLowerLeg", "rightHindUpperLeg"),
        ("rightHindFoot", "rightHindLowerLeg"),
        ("rightHindToes", "rightHindFoot"),
    ],
    &[("tail1", "hips"), ("tail2", "tail1"), ("tail3", "tail2")],
];

/// The joints of a body the cook knows, measured, with the given ones in
/// their places.
fn joints(
    solid: &Solid,
    s: &Surface,
    d: &input::Skeleton,
    body: input::Body,
    notes: &mut Vec<String>,
) -> Result<Found, String> {
    let given: BTreeMap<String, DVec3> = d
        .joints
        .iter()
        .map(|(n, p)| (n.clone(), DVec3::from(*p)))
        .collect();
    let (what, mut found) = if body == input::Body::Quadruped {
        ("a four-legged animal", quadruped::measure(solid, &s.points))
    } else {
        ("a person", human::measure(solid, &s.points, &given))
    };
    let open: Vec<&Problem> = found
        .problems
        .iter()
        .filter(|p| p.joints.iter().any(|j| !given.contains_key(*j)))
        .collect();
    if !open.is_empty() {
        let mut text = format!("skeleton: no skeleton of {what} fits this model");
        for p in &open {
            text.push_str("; ");
            text.push_str(&p.why);
        }
        if d.body.is_none() && !text.contains("'custom'") {
            text.push_str(". If it is something else, give body: 'custom' and its bones");
        }
        if !found.joints.is_empty() {
            text.push_str(&format!(
                ". Measured so far: skeleton: {{ joints: {{ {} }} }}",
                list(&found.joints)
            ));
        }
        return Err(text);
    }
    notes.extend(found.notes.iter().map(|n| format!("skeleton: {n}")));
    let rows: &[&[(&str, &str)]] = if body == input::Body::Quadruped {
        &ANIMAL
    } else {
        &PERSON
    };
    for (name, p) in given {
        let known = name.ends_with("Shoulder") && body == input::Body::Humanoid
            || rows.iter().any(|r| r.iter().any(|b| b.0 == name));
        if !known {
            let names: Vec<&str> = found.joints.keys().map(String::as_str).collect();
            return Err(format!(
                "skeleton.joints: {what} has no joint '{name}'; joints: {}; add others with bones",
                names.join(", ")
            ));
        }
        if solid.blob(1, p, 3.0 * solid.cell).is_none() {
            let measured = found.joints.get(&name).map_or(String::new(), |m| {
                format!("; measured: [{:.3}, {:.3}, {:.3}]", m.x, m.y, m.z)
            });
            return Err(format!(
                "skeleton.joints.{name}: [{:.3}, {:.3}, {:.3}] is outside the model{measured}",
                p.x, p.y, p.z
            ));
        }
        found.joints.insert(name, p);
    }
    let kind = if body == input::Body::Quadruped {
        "quadruped"
    } else {
        "humanoid"
    };
    notes.push(format!(
        "skeleton: {kind}; to move a joint, copy it: skeleton: {{ joints: {{ {} }} }}",
        list(&found.joints)
    ));
    Ok(found)
}

/// The skeleton and its limbs.
fn plan(
    solid: &Solid,
    s: &Surface,
    d: &input::Skeleton,
    body: input::Body,
    notes: &mut Vec<String>,
) -> Result<Rig, String> {
    let mut bones: Vec<Bone> = Vec::new();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut person = None;
    let find = |bones: &[Bone], name: &str| bones.iter().position(|b| b.name == name);
    if body == input::Body::Custom {
        if d.bones.is_empty() {
            return Err("skeleton: body 'custom' takes its whole skeleton from bones: give each bone's name, parent and head".into());
        }
        if !d.joints.is_empty() {
            return Err(
                "skeleton.joints: body 'custom' has no measured joints to move; put them in bones"
                    .into(),
            );
        }
    } else {
        let found = joints(solid, s, d, body, notes)?;
        let table: &[&[(&str, &str)]] = if body == input::Body::Quadruped {
            &ANIMAL
        } else {
            let low = s.points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
            let mean = |a: &str, b: &str| 0.5 * (found.joints[a].y + found.joints[b].y);
            let size = (mean("leftUpperArm", "rightUpperArm") - low) / human::SHOULDER;
            person = Some(Person {
                crotch: mean("leftUpperLeg", "rightUpperLeg") - 0.055 * size,
                size,
            });
            &PERSON
        };
        for (k, row) in table.iter().enumerate() {
            // An animal may have no tail.
            if !found.joints.contains_key(row[0].0) {
                continue;
            }
            let mut own = Vec::new();
            for &(name, parent) in *row {
                if parent.ends_with("Shoulder") {
                    bones.push(Bone {
                        name: parent.into(),
                        parent: find(&bones, "upperChest"),
                        head: found.joints[parent],
                        tail: None,
                    });
                }
                own.push(bones.len());
                bones.push(Bone {
                    name: name.into(),
                    parent: find(&bones, parent),
                    head: found.joints[name],
                    tail: found.ends.get(name).copied(),
                });
            }
            if body == input::Body::Humanoid {
                let (a, b) = (
                    bones[own[own.len() - 2]].head,
                    bones[own[own.len() - 1]].head,
                );
                bones[own[own.len() - 1]].tail = Some(match k {
                    0 => {
                        let top = s.points.iter().map(|p| p.y).fold(b.y, f64::max);
                        b.with_y(top)
                    }
                    1 | 2 => b + (b - a) * 0.72,
                    _ => b + (b - a) * 0.6,
                });
            }
            rows.push(own);
        }
    }

    // The author's own: a bone's first child goes on its row.
    let first = bones.len();
    for b in &d.bones {
        if find(&bones, &b.name).is_some() {
            return Err(format!("skeleton.bones: two bones are named '{}'", b.name));
        }
        let parent = match &b.parent {
            None => (!bones.is_empty()).then_some(0),
            Some(p) => Some(find(&bones, p).ok_or_else(|| {
                format!(
                    "skeleton.bones.{}: no bone above it is named '{p}'; list parents first",
                    b.name
                )
            })?),
        };
        bones.push(Bone {
            name: b.name.clone(),
            parent,
            head: DVec3::from(b.head),
            tail: b.tail.map(DVec3::from),
        });
    }
    for i in first..bones.len() {
        if rows.iter().any(|r| r.contains(&i)) {
            continue;
        }
        let mut row = vec![i];
        while let Some(next) =
            (first..bones.len()).find(|&c| bones[c].parent == row.last().copied())
        {
            row.push(next);
        }
        rows.push(row);
    }

    let line = |row: &[usize]| -> Result<Vec<DVec3>, String> {
        let mut l: Vec<DVec3> = row.iter().map(|&b| bones[b].head).collect();
        let last = &bones[row[row.len() - 1]];
        let end = match (last.tail, l.len()) {
            (Some(t), _) => t,
            (None, 1) => {
                return Err(format!(
                    "skeleton.bones.{}: no bone hangs from it, so give its tail",
                    last.name
                ));
            }
            (None, n) => l[n - 1] + (l[n - 1] - l[n - 2]) * 0.6,
        };
        l.push(end);
        if let Some(k) = l
            .windows(2)
            .position(|p| p[0].distance(p[1]) < 0.5 * solid.cell)
        {
            return Err(format!(
                "skeleton: bone '{}' has no length",
                bones[row[k]].name
            ));
        }
        Ok(l)
    };
    let mut rows = rows.into_iter();
    let row = rows.next().expect("a body has a trunk");
    let trunk = Limb {
        name: "torso".into(),
        on: TRUNK,
        line: line(&row)?,
        bones: row,
        thick: f64::INFINITY,
        root: None,
        deep: 0.0,
        rigid: body != input::Body::Custom,
    };
    let most = match body {
        input::Body::Humanoid => 0.24 * trunk.line[0].distance(trunk.line[5]),
        input::Body::Quadruped => 0.16 * trunk.line[0].distance(trunk.line[2]),
        input::Body::Custom => f64::INFINITY,
    };
    let mut limbs: Vec<Limb> = Vec::new();
    for (k, row) in rows.enumerate() {
        let parent = bones[row[0]].parent;
        let on = limbs
            .iter()
            .position(|l| parent.is_some_and(|p| l.bones.contains(&p)))
            .map_or(TRUNK, |i| i as u8 + 1);
        let arm = person.is_some() && k < 2;
        let mut limb = Limb {
            name: bones[row[0]].name.clone(),
            on,
            line: line(&row)?,
            bones: row,
            thick: f64::INFINITY,
            root: None,
            deep: 0.0,
            rigid: arm,
        };
        let (thick, leaves) = flesh(solid, &trunk, &limb, most);
        limb.thick = thick;
        let start = limb.line[0];
        if arm {
            let side = ["left", "right"][k];
            let sign = if k == 0 { 1.0 } else { -1.0 };
            let leaves = leaves.ok_or_else(|| {
                format!(
                    "skeleton: with these joints the {side} arm lies inside the body all along: move {side}UpperArm, {side}LowerArm and {side}Hand to the arm's middle"
                )
            })?;
            let way = (limb.line[1] - start).normalize_or(DVec3::NEG_Y);
            // The armpit: under an arm held out, beside one that hangs.
            let beside = if way.x.abs() > 0.8 {
                DVec3::NEG_Y
            } else {
                DVec3::X * -sign
            };
            let pit = leaves + beside * thick;
            let over = start - DVec3::X * sign * 0.35 * thick;
            let up = (over - pit).with_z(0.0).normalize_or(DVec3::Y);
            limb.root = Some(Root {
                at: pit,
                way: DVec3::new(up.y, -up.x, 0.0) * sign,
            });
        } else if person.is_none() || k >= 4 {
            let along = limb.line[0].distance(limb.line[1]);
            limb.deep = leaves.map_or(0.0, |l| l.distance(start).min(along));
            limb.root = Some(Root {
                at: start,
                way: (limb.line[1] - start).normalize_or(DVec3::NEG_Y),
            });
        }
        limbs.push(limb);
    }
    if limbs.len() > 250 {
        return Err(format!("skeleton.bones: {} limbs, over 250", limbs.len()));
    }
    Ok(Rig {
        bones,
        trunk,
        limbs,
        person,
        given: body == input::Body::Custom,
    })
}

/// A limb's usual thickness, and the place on its line where it first shows
/// by itself; a cross-section thicker than `most` is the trunk's.
fn flesh(solid: &Solid, trunk: &Limb, limb: &Limb, most: f64) -> (f64, Option<DVec3>) {
    let mut radii = Vec::new();
    let mut leaves = None;
    let lines = limb.line.len() - 1;
    for (k, seg) in limb.line.windows(2).enumerate().take(lines.min(2)) {
        let way = seg[1] - seg[0];
        let axis = (0..3)
            .max_by(|&a, &b| way[a].abs().total_cmp(&way[b].abs()))
            .expect("three axes");
        // The limb's own cross-section there, or none where it is the
        // trunk's: that holds the trunk's line, or is far wider.
        let alone = |axis: usize, p: DVec3| {
            let own = solid.blob(axis, p, 1.6 * solid.cell)?;
            let within = axis == 1
                && trunk.line.windows(2).any(|t| {
                    let w = t[1] - t[0];
                    let s = (p.y - t[0].y) / w.y;
                    w.y.abs() > 1e-9
                        && (0.0..=1.0).contains(&s)
                        && solid.blob(1, t[0] + w * s, 0.0) == Some(own)
                });
            let blob = &solid.slices(axis)[solid.level(axis, p[axis])].blobs[own];
            (!within && blob.radius <= most).then_some(blob.radius)
        };
        let steps = (way[axis].abs() / solid.cell).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let p = seg[0] + way * (i as f64 / steps as f64);
            let Some(radius) = alone(axis, p) else {
                continue;
            };
            leaves.get_or_insert(p);
            if k == 0 || radii.len() < 8 {
                radii.push(radius);
            }
        }
    }
    radii.sort_by(f64::total_cmp);
    let thick = radii
        .get(radii.len() / 2)
        .copied()
        .unwrap_or(2.0 * solid.cell);
    (thick, leaves)
}
