//! Finger bones for a person whose file ends at the hand. Many rigs do, and
//! such a hand can neither rest nor close on what it holds. The fingers are
//! found in the surface: walking out over it from the wrist, each one is an
//! end that nothing goes on from. Each gets the standard skeleton's three
//! bones, and the hand's own skin is shared out among them.
use super::{GltfSource, plain};
use glam::{DMat4, DVec3};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BinaryHeap};

const NAMES: [[&str; 3]; 5] = [
    ["ThumbMetacarpal", "ThumbProximal", "ThumbDistal"],
    ["IndexProximal", "IndexIntermediate", "IndexDistal"],
    ["MiddleProximal", "MiddleIntermediate", "MiddleDistal"],
    ["RingProximal", "RingIntermediate", "RingDistal"],
    ["LittleProximal", "LittleIntermediate", "LittleDistal"],
];
/// A finger from its knuckle over the way from the wrist to its tip, and
/// where along it its joints are.
const FINGER: f64 = 0.52;
const JOINTS: [f64; 3] = [0.0, 0.46, 0.74];
/// The thumb's joints over the way from the wrist to its tip.
const THUMB: [f64; 3] = [0.18, 0.48, 0.75];
/// A finger stands out from the hand by this much of the hand's length, and
/// its tip lies at least this far out.
const STANDS: f64 = 0.07;
const OUT: f64 = 0.5;
/// The shortest of the four fingers reaches this much as far as the longest.
const SHORT: f64 = 0.6;

struct Finger {
    /// Its three joints and its tip.
    line: [DVec3; 4],
    radius: f64,
}

/// One primitive's skinned vertices.
struct Piece {
    mesh: usize,
    primitive: usize,
    positions: Vec<DVec3>,
    /// Where the hand's bone has them at rest, in model space.
    points: Vec<DVec3>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    triangles: Vec<[u32; 3]>,
}

struct Skin {
    pieces: Vec<Piece>,
    joints: Vec<usize>,
    /// The inverse bind matrices, 16 numbers each.
    binds: Vec<f32>,
}

impl Skin {
    fn read(src: &GltfSource, skin: &gltf::Skin<'_>) -> Skin {
        let buffer = |b: gltf::Buffer<'_>| Some(&*src.buffers[b.index()].0);
        let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
        let given = skin.reader(buffer).read_inverse_bind_matrices();
        let mut binds: Vec<f32> = given
            .into_iter()
            .flatten()
            .flat_map(|m| glam::Mat4::from_cols_array_2d(&m).to_cols_array())
            .collect();
        for _ in binds.len() / 16..joints.len() {
            binds.extend(glam::Mat4::IDENTITY.to_cols_array());
        }
        let mut pieces = Vec::new();
        let nodes =
            (src.doc.nodes()).filter(|n| n.skin().is_some_and(|s| s.index() == skin.index()));
        let meshes: BTreeMap<usize, gltf::Mesh<'_>> = nodes
            .filter_map(|n| n.mesh())
            .map(|m| (m.index(), m))
            .collect();
        for (mesh, m) in meshes {
            for p in m.primitives() {
                let r = p.reader(buffer);
                let (Some(positions), Some(js), Some(ws)) =
                    (r.read_positions(), r.read_joints(0), r.read_weights(0))
                else {
                    continue;
                };
                let positions: Vec<DVec3> =
                    positions.map(|v| glam::Vec3::from(v).as_dvec3()).collect();
                let indices: Vec<u32> = match r.read_indices() {
                    Some(i) => i.into_u32().collect(),
                    None => (0..positions.len() as u32).collect(),
                };
                pieces.push(Piece {
                    mesh,
                    primitive: p.index(),
                    points: Vec::new(),
                    joints: js.into_u16().collect(),
                    weights: ws.into_f32().collect(),
                    triangles: indices.as_chunks().0.to_vec(),
                    positions,
                });
            }
        }
        Skin {
            pieces,
            joints,
            binds,
        }
    }
}

/// The file with finger bones, `None` when every hand has them or none can be
/// told apart, and what the report says of its hands.
pub(crate) fn grow(src: &GltfSource) -> Result<(Option<Vec<u8>>, Vec<String>), String> {
    let node = |name: &str| src.doc.nodes().find(|n| n.name() == Some(name));
    let worlds = super::person::worlds(src);
    let mut json = src.json.clone();
    let mut buffers: Vec<_> = src.buffers.iter().map(|b| b.0.clone()).collect();
    let mut out = plain::Out {
        json: &mut json,
        buffers: &mut buffers,
        extra: Vec::new(),
    };
    let leg =
        |side: &str| node(&format!("{side}UpperLeg")).map(|n| worlds[n.index()].w_axis.truncate());
    let forward = (leg("left").zip(leg("right"))).map_or(DVec3::Z, |(l, r)| {
        (l - r).cross(DVec3::Y).normalize_or(DVec3::Z)
    });
    let (mut notes, mut grown) = (Vec::new(), false);
    let mut skinned: BTreeMap<usize, Skin> = BTreeMap::new();
    for side in ["left", "right"] {
        let (Some(hand), Some(elbow)) = (
            node(&format!("{side}Hand")),
            node(&format!("{side}LowerArm")),
        ) else {
            continue;
        };
        let named = |f: &&str| node(&format!("{side}{f}")).is_some();
        if NAMES.iter().flatten().any(named) {
            continue;
        }
        let mut skins = src
            .doc
            .skins()
            .filter(|s| s.joints().any(|j| j.index() == hand.index()));
        let (Some(skin), None) = (skins.next(), skins.next()) else {
            continue;
        };
        let at = skin
            .joints()
            .position(|j| j.index() == hand.index())
            .expect("the skin has the hand");
        let Skin {
            pieces,
            joints,
            binds,
        } = skinned
            .entry(skin.index())
            .or_insert_with(|| Skin::read(src, &skin));
        let bind = glam::Mat4::from_cols_slice(&binds[16 * at..][..16]).as_dmat4();
        let place = worlds[hand.index()] * bind;
        if place.determinant().abs() < 1e-12 {
            continue;
        }
        let wrist = worlds[hand.index()].w_axis.truncate();
        let from = worlds[elbow.index()].w_axis.truncate();
        for p in pieces.iter_mut() {
            p.points = (p.positions.iter())
                .map(|v| place.transform_point3(*v))
                .collect();
        }
        let surface = Surface::new(pieces, at as u16);
        let Some((fingers, own)) =
            surface.fingers(wrist, (wrist - from).normalize_or_zero(), forward)
        else {
            notes.push(format!(
                "{side}Hand has no finger bones, and no five fingers can be told apart in its mesh: it cannot close on what it holds"
            ));
            continue;
        };
        let first = joints.len();
        let inverse = worlds[hand.index()].inverse();
        for (finger, names) in fingers.iter().zip(NAMES) {
            let mut parent = hand.index();
            let mut above = DVec3::ZERO;
            for (joint, name) in finger.line.iter().zip(names) {
                let local = inverse.transform_point3(*joint);
                let nodes = out.list("nodes");
                nodes.push(json!({
                    "name": format!("{side}{name}"),
                    "translation": (local - above).as_vec3().to_array(),
                }));
                let n = nodes.len() - 1;
                match nodes[parent]
                    .get_mut("children")
                    .and_then(Value::as_array_mut)
                {
                    Some(c) => c.push(json!(n)),
                    None => nodes[parent]["children"] = json!([n]),
                }
                joints.push(n);
                (parent, above) = (n, local);
            }
        }
        surface.share(pieces, at as u16, first as u16, &fingers, &own);
        for f in &fingers {
            for joint in &f.line[..3] {
                let local = inverse.transform_point3(*joint);
                let world = worlds[hand.index()] * DMat4::from_translation(local);
                binds.extend((world.inverse() * place).as_mat4().to_cols_array());
            }
        }
        notes.push(format!(
            "{side}Hand had no finger bones: five fingers were found in its mesh and given the standard ones"
        ));
        grown = true;
    }
    if !grown {
        return Ok((None, notes));
    }
    for (skin, s) in &skinned {
        let binds = out.accessor(&json!({"type": "MAT4"}), &s.binds, 16, 5126, false, None);
        out.json["skins"][skin]["inverseBindMatrices"] = json!(binds);
        out.json["skins"][skin]["joints"] = json!(s.joints);
        for p in &s.pieces {
            let view = out.view(bytemuck::cast_slice(&p.joints));
            let accessors = out.list("accessors");
            accessors.push(
                json!({"bufferView": view, "componentType": 5123, "type": "VEC4", "count": p.joints.len()}),
            );
            let joints = accessors.len() - 1;
            let flat = p.weights.as_flattened();
            let weights = out.accessor(&json!({"type": "VEC4"}), flat, 4, 5126, false, None);
            let attributes =
                &mut out.json["meshes"][p.mesh]["primitives"][p.primitive]["attributes"];
            attributes["JOINTS_0"] = json!(joints);
            attributes["WEIGHTS_0"] = json!(weights);
        }
    }
    super::asset::embed_images(src, &mut out)?;
    out.extra_buffer();
    Ok((Some(super::asset::pack(json, buffers)?), notes))
}

fn weight(j: &[u16; 4], w: &[f32; 4], of: u16) -> f32 {
    (0..4).filter(|&k| j[k] == of).map(|k| w[k]).sum()
}

/// What of the skin is the hand's, its seams closed.
struct Surface {
    points: Vec<DVec3>,
    near: Vec<Vec<(u32, f64)>>,
    /// Each piece's vertices here, `u32::MAX` for one that is not the hand's.
    index: Vec<Vec<u32>>,
}

/// A distance walked and where it leads, the nearest first in a heap.
#[derive(PartialEq)]
struct Reach(f64, u32);
impl Eq for Reach {}
impl Ord for Reach {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}
impl PartialOrd for Reach {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Surface {
    fn new(pieces: &[Piece], hand: u16) -> Surface {
        let held = |p: &Piece, v: usize| weight(&p.joints[v], &p.weights[v], hand) >= 0.5;
        let all = pieces.iter().flat_map(|p| {
            (0..p.points.len())
                .filter(|&v| held(p, v))
                .map(|v| p.points[v])
        });
        let (lo, hi) = all.fold((DVec3::MAX, DVec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        let grain = (hi - lo).max_element().max(1e-9) * 1e-4;
        let mut at: BTreeMap<[i64; 3], u32> = BTreeMap::new();
        let mut points = Vec::new();
        let mut index = Vec::new();
        for p in pieces {
            let own = (0..p.points.len()).map(|v| {
                if !held(p, v) {
                    return u32::MAX;
                }
                let key = ((p.points[v] - lo) / grain).round().as_i64vec3().to_array();
                *at.entry(key).or_insert_with(|| {
                    points.push(p.points[v]);
                    points.len() as u32 - 1
                })
            });
            index.push(own.collect::<Vec<u32>>());
        }
        let mut near = vec![Vec::new(); points.len()];
        for (p, index) in pieces.iter().zip(&index) {
            for t in &p.triangles {
                let t = t.map(|v| index[v as usize]);
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    if a != b && a != u32::MAX && b != u32::MAX {
                        let far = points[a as usize].distance(points[b as usize]);
                        near[a as usize].push((b, far));
                        near[b as usize].push((a, far));
                    }
                }
            }
        }
        for n in &mut near {
            n.sort_unstable_by_key(|a| a.0);
            n.dedup_by_key(|a| a.0);
        }
        Surface {
            points,
            near,
            index,
        }
    }

    /// How far each point is over the surface from the wrist's end of the
    /// part that reaches furthest out along `ahead`; infinite off that part.
    fn walked(&self, wrist: DVec3, ahead: DVec3) -> Vec<f64> {
        let out: Vec<f64> = self
            .points
            .iter()
            .map(|p| (*p - wrist).dot(ahead))
            .collect();
        let mut far = vec![f64::INFINITY; out.len()];
        let Some(tip) = (0..out.len()).max_by(|&a, &b| out[a].total_cmp(&out[b])) else {
            return far;
        };
        let (mut part, mut next) = (vec![false; out.len()], vec![tip]);
        part[tip] = true;
        while let Some(v) = next.pop() {
            for &(n, _) in &self.near[v] {
                if !std::mem::replace(&mut part[n as usize], true) {
                    next.push(n as usize);
                }
            }
        }
        let low = (0..out.len())
            .filter(|&v| part[v])
            .map(|v| out[v])
            .fold(f64::INFINITY, f64::min)
            .max(-0.5 * out[tip]);
        let mut heap = BinaryHeap::new();
        for v in (0..out.len()).filter(|&v| part[v] && out[v] < low + 0.12 * (out[tip] - low)) {
            far[v] = 0.0;
            heap.push(Reach(0.0, v as u32));
        }
        while let Some(Reach(d, v)) = heap.pop() {
            if d > far[v as usize] {
                continue;
            }
            for &(n, step) in &self.near[v as usize] {
                if d + step < far[n as usize] {
                    far[n as usize] = d + step;
                    heap.push(Reach(d + step, n));
                }
            }
        }
        far
    }

    /// The thumb and the four fingers from it on, and whose each point past
    /// the web is.
    fn fingers(
        &self,
        wrist: DVec3,
        ahead: DVec3,
        forward: DVec3,
    ) -> Option<([Finger; 5], Vec<Option<usize>>)> {
        let far = self.walked(wrist, ahead);
        let mut order: Vec<usize> = (0..far.len()).filter(|&v| far[v].is_finite()).collect();
        order.sort_unstable_by(|&a, &b| far[b].total_cmp(&far[a]).then(a.cmp(&b)));
        let length = far[*order.first()?];
        // From the ends inwards, each point joins the ends it touches; where
        // two meet, the nearer end stood out by what lies between.
        let join = |tips: Option<&[usize]>, met: &mut dyn FnMut(usize, usize, usize)| {
            let mut of = vec![usize::MAX; far.len()];
            let mut end = vec![usize::MAX; far.len()];
            fn root(of: &mut [usize], mut v: usize) -> usize {
                while of[v] != v {
                    of[v] = of[of[v]];
                    v = of[v];
                }
                v
            }
            for &v in &order {
                of[v] = v;
                end[v] = if tips.is_none_or(|t| t.contains(&v)) {
                    v
                } else {
                    usize::MAX
                };
                for &(n, _) in &self.near[v] {
                    if of[n as usize] == usize::MAX {
                        continue;
                    }
                    let (a, b) = (root(&mut of, v), root(&mut of, n as usize));
                    if a == b {
                        continue;
                    }
                    let (a, b) = match (end[a], end[b]) {
                        (usize::MAX, _) => (b, a),
                        (_, usize::MAX) => (a, b),
                        (x, y) => {
                            let (a, b) = if far[x] >= far[y] { (a, b) } else { (b, a) };
                            met(end[a], end[b], v);
                            (a, b)
                        }
                    };
                    of[b] = a;
                }
            }
        };
        let mut ends = vec![(length, order[0])];
        join(None, &mut |_, end, at| ends.push((far[end] - far[at], end)));
        ends.retain(|&(stands, end)| stands > STANDS * length && far[end] > OUT * length);
        ends.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        if ends.len() < 5 {
            return None;
        }
        let tips: Vec<usize> = ends[..5].iter().map(|e| e.1).collect();
        let mut web = [0f64; 5];
        join(Some(&tips), &mut |a, b, at| {
            for tip in [a, b] {
                let k = tips.iter().position(|&t| t == tip).expect("a tip");
                web[k] = web[k].max(far[at]);
            }
        });
        // A finger's middle line: the surface past its web, cut across.
        let mut own = vec![None; far.len()];
        let lines: Vec<Vec<DVec3>> = (0..5)
            .map(|k| {
                let (mut next, tip) = (vec![tips[k]], tips[k]);
                own[tip] = Some(k);
                const CUTS: usize = 6;
                let mut cuts = [(DVec3::MAX, DVec3::MIN); CUTS];
                while let Some(v) = next.pop() {
                    let t = (far[v] - web[k]) / (far[tip] - web[k]).max(1e-12);
                    let cut = &mut cuts[((t * CUTS as f64) as usize).min(CUTS - 1)];
                    *cut = (cut.0.min(self.points[v]), cut.1.max(self.points[v]));
                    for &(n, _) in &self.near[v] {
                        if far[n as usize] > web[k] && own[n as usize].is_none() {
                            own[n as usize] = Some(k);
                            next.push(n as usize);
                        }
                    }
                }
                let mut line: Vec<DVec3> = (cuts.iter())
                    .filter(|c| c.0.x < c.1.x)
                    .map(|c| (c.0 + c.1) / 2.0)
                    .collect();
                for _ in 0..2 {
                    let was = line.clone();
                    for i in 1..line.len().saturating_sub(1) {
                        line[i] = (was[i - 1] + was[i] * 2.0 + was[i + 1]) / 4.0;
                    }
                }
                if line.is_empty() {
                    line.push(self.points[tip].lerp(wrist, 0.1));
                }
                line.push(self.points[tip]);
                line
            })
            .collect();
        // The thumb leaves the hand nearest the wrist, and is on the side the
        // person faces; the rest follow in the order they stand from it.
        let middle = lines.iter().map(|l| l[0]).sum::<DVec3>() / 5.0;
        let early = |k: usize| web[k] - (lines[k][0] - middle).dot(forward);
        let thumb = (0..5).min_by(|&a, &b| early(a).total_cmp(&early(b)))?;
        let mut row: Vec<usize> = (0..5).filter(|&k| k != thumb).collect();
        // An end far short of the others is no finger.
        let long = |k: usize| self.points[tips[k]].distance(wrist);
        let longest = row.iter().map(|&k| long(k)).fold(0.0, f64::max);
        if row.iter().any(|&k| long(k) < SHORT * longest) {
            return None;
        }
        let base = |k: usize| lines[k][0];
        let across = {
            let middle = row.iter().map(|&k| base(k)).sum::<DVec3>() / 4.0;
            let out = (middle - wrist).normalize_or_zero();
            let to = middle - base(thumb);
            (to - out * to.dot(out)).normalize_or_zero()
        };
        row.sort_unstable_by(|&a, &b| base(a).dot(across).total_cmp(&base(b).dot(across)));
        let sorted = [thumb, row[0], row[1], row[2], row[3]];
        for o in own.iter_mut().flatten() {
            *o = sorted.iter().position(|k| k == o).expect("a finger");
        }
        // Where the fingers leave the palm: all the same way, on one row.
        let on = (row
            .iter()
            .map(|&k| (lines[k][0] - lines[k][1]).normalize_or_zero()))
        .sum::<DVec3>()
        .normalize_or_zero();
        let mut fingers: [Finger; 5] = std::array::from_fn(|f| {
            let line = &lines[sorted[f]];
            let tip = line[line.len() - 1];
            let long = tip.distance(wrist);
            // From the tip back along it, and on into the palm.
            let back = |mut want: f64| {
                for pair in line.windows(2).rev() {
                    let step = pair[0].distance(pair[1]);
                    if want <= step {
                        return pair[1].lerp(pair[0], want / step.max(1e-12));
                    }
                    want -= step;
                }
                let on = if f == 0 {
                    (line[0] - line[1]).normalize_or_zero()
                } else {
                    on
                };
                let home = (wrist - line[0]).normalize_or_zero();
                line[0] + (on * 0.7 + home * 0.3).normalize_or_zero() * want
            };
            let joints = if f == 0 {
                THUMB.map(|t| {
                    let p = back((1.0 - t) * long);
                    // Its first bone starts at the wrist's side.
                    if t == THUMB[0] {
                        wrist.lerp(back((1.0 - THUMB[1]) * long), 0.35)
                    } else {
                        p
                    }
                })
            } else {
                JOINTS.map(|t| back((1.0 - t) * FINGER * long))
            };
            let line = [joints[0], joints[1], joints[2], tip];
            let round: Vec<f64> = (0..far.len())
                .filter(|&v| own[v] == Some(f))
                .map(|v| along(&line, self.points[v]).1)
                .collect();
            Finger {
                line,
                radius: round.iter().sum::<f64>() / round.len().max(1) as f64,
            }
        });
        let row = |f: usize| f as f64 - 2.5;
        let middle = fingers[1..].iter().map(|f| f.line[0]).sum::<DVec3>() / 4.0;
        let step = (1..5).map(|f| fingers[f].line[0] * row(f)).sum::<DVec3>() / 5.0;
        let out = (middle - wrist).normalize_or_zero();
        for (f, finger) in fingers.iter_mut().enumerate().skip(1) {
            let even = middle + step * row(f);
            finger.line[0] = even + out * (finger.line[0] - even).dot(out);
        }
        Some((fingers, own))
    }

    /// Shares the hand's weight out among the fingers.
    fn share(
        &self,
        pieces: &mut [Piece],
        hand: u16,
        first: u16,
        fingers: &[Finger; 5],
        own: &[Option<usize>],
    ) {
        // Whose each point is: a finger's own past the web, and in the palm
        // the nearest one's, evened out over the surface.
        let mut whose: Vec<[f64; 5]> = (self.points.iter().zip(own))
            .map(|(p, own)| {
                let mut row = [0.0; 5];
                let near = |&f: &usize| along(&fingers[f].line, *p).1;
                let f = own.or_else(|| (0..5).min_by(|a, b| near(a).total_cmp(&near(b))));
                row[f.expect("a finger")] = 1.0;
                row
            })
            .collect();
        for _ in 0..6 {
            whose = (0..whose.len())
                .map(|v| {
                    if own[v].is_some() || self.near[v].is_empty() {
                        return whose[v];
                    }
                    let n = self.near[v].len() as f64;
                    std::array::from_fn(|f| {
                        let round = self.near[v].iter().map(|&(n, _)| whose[n as usize][f]);
                        0.5 * whose[v][f] + 0.5 * round.sum::<f64>() / n
                    })
                })
                .collect();
        }
        let soft = |t: f64| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        for (piece, index) in pieces.iter_mut().zip(&self.index) {
            for (v, &at) in index.iter().enumerate().filter(|(_, at)| **at != u32::MAX) {
                let (js, ws) = (&mut piece.joints[v], &mut piece.weights[v]);
                let held = f64::from(weight(js, ws, hand));
                let mut all: Vec<(u16, f64)> = (0..4)
                    .filter(|&k| js[k] != hand && ws[k] > 0.0)
                    .map(|k| (js[k], f64::from(ws[k])))
                    .collect();
                let mut palm = 0.0;
                for (f, finger) in fingers.iter().enumerate() {
                    let share = held * whose[at as usize][f];
                    if share <= 0.0 {
                        continue;
                    }
                    let (s, _) = along(&finger.line, self.points[at as usize]);
                    let mut from = 0.0;
                    let mut left = 1.0;
                    for k in 0..3 {
                        let wide = finger.radius * if k == 0 { 1.4 } else { 0.8 };
                        let on = left * soft((s - from + wide) / (2.0 * wide).max(1e-12));
                        if k == 0 {
                            palm += share * (left - on);
                        } else {
                            all.push((first + (3 * f + k - 1) as u16, share * (left - on)));
                        }
                        left = on;
                        from += finger.line[k].distance(finger.line[k + 1]);
                    }
                    all.push((first + (3 * f + 2) as u16, share * left));
                }
                all.push((hand, palm));
                all.sort_by(|a, b| b.1.total_cmp(&a.1));
                all.truncate(4);
                let total: f64 = all.iter().map(|a| a.1).sum();
                (*js, *ws) = ([0; 4], [0.0; 4]);
                for (k, (joint, w)) in all.into_iter().filter(|a| a.1 > 0.0).enumerate() {
                    js[k] = joint;
                    ws[k] = (w / total) as f32;
                }
            }
        }
    }
}

/// Where along a finger from its first joint a point lies, before it
/// negative, and how far from its line.
fn along(line: &[DVec3; 4], p: DVec3) -> (f64, f64) {
    let mut best = (0.0, f64::INFINITY);
    let mut from = 0.0;
    for (k, pair) in line.windows(2).enumerate() {
        let long = pair[0].distance(pair[1]);
        let on = (pair[1] - pair[0]).normalize_or_zero();
        let mut t = (p - pair[0]).dot(on).min(long);
        if k > 0 {
            t = t.max(0.0);
        }
        let off = p.distance(pair[0] + on * t);
        if off < best.1 {
            best = (from + t, off);
        }
        from += long;
    }
    best
}
