//! What a creature's surface carries: bone weights, uvs, the coat's lay and
//! roots, and each bone's flesh as a capsule. All of it is read from where a
//! vertex falls on the limbs, so it follows any description.

use super::body::{Blob, Body, Ring, STEPS, Strand};
use super::desc::Creature;
use super::field::{Field, Hit, Tiles, blob};
use super::surface::Net;
use super::{Capsule, Coat, Joint, Leg, Part};
use crate::generators::{finish, scatter};
use glam::{DVec2, DVec3};
use og_core::math::double::{acos, atan2, cos, exp, sin};
use og_core::rng::Rng;
use std::collections::BTreeMap;

/// Rounds of smoothing the weights and the coat over the surface.
const SMOOTH: usize = 6;

/// A vertex's share of each strand near it.
pub(super) struct Near {
    pub strand: usize,
    pub share: f64,
    pub hit: Hit,
}

/// What is smoothed over the surface.
#[derive(Clone, Default)]
struct Bound {
    bones: Vec<(u16, f64)>,
    flow: DVec3,
    length: f64,
    density: f64,
    stand: f64,
}

/// The strands whose flesh a vertex is on, nearest first.
pub(super) fn near(field: &Field<'_>, p: DVec3, cell: f64) -> Vec<Near> {
    let mut all: Vec<(usize, Hit, f64, f64)> = field
        .hits(p)
        .map(|(i, h, flesh)| {
            let d = flesh.iter().map(|b| blob(b, p)).fold(h.distance, f64::min);
            (field.ids[i], h, d, field.strands[i].blend_at(p))
        })
        .collect();
    all.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
    let least = all[0].2;
    let shares: Vec<f64> = all
        .iter()
        .map(|(_, _, d, blend)| exp(-(d - least) / (0.3 * blend + 0.5 * cell)))
        .collect();
    let total: f64 = shares.iter().sum();
    all.into_iter()
        .zip(shares)
        .filter(|(_, w)| *w > 1e-3 * total)
        .map(|((strand, hit, ..), w)| Near {
            strand,
            share: w / total,
            hit,
        })
        .collect()
}

/// A strand's bones at `arc` metres along: each hands over to the next
/// across its joint, over about the flesh's own radius there.
pub(super) fn bones(s: &Strand, arc: f64, share: f64, out: &mut Vec<(u16, f64)>) {
    let joint = |k: usize| &s.rings[k * STEPS];
    let past = |k: usize| {
        if k == 0 {
            return 1.0;
        }
        if k == s.bones {
            return 0.0;
        }
        let r = joint(k);
        let room = (r.arc - joint(k - 1).arc).min(joint(k + 1).arc - r.arc);
        let half = (0.5 * (r.width + r.height)).min(0.48 * room);
        let t = ((arc - r.arc) / (2.0 * half) + 0.5).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for k in 0..s.bones {
        let w = past(k) - past(k + 1);
        if w > 1e-6 {
            out.push(((s.first_bone + k) as u16, w * share));
        }
    }
}

fn gather(list: impl IntoIterator<Item = (u16, f64)>) -> Vec<(u16, f64)> {
    let mut sum: BTreeMap<u16, f64> = BTreeMap::new();
    for (b, w) in list {
        *sum.entry(b).or_insert(0.0) += w;
    }
    sum.into_iter().filter(|p| p.1 > 1e-5).collect()
}

/// The vertices round each one.
fn rings(points: usize, triangles: &[[u32; 3]]) -> Vec<Vec<u32>> {
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); points];
    for t in triangles {
        for k in 0..3 {
            around[t[k] as usize].push(t[(k + 1) % 3]);
        }
    }
    around
}

/// How far a bone's hold on the skin fades out along it, in its limb's
/// radii: any less and skin folds over where a leg swings from the trunk.
const HOLD: f64 = 0.6;

/// Spreads the bones' weights along the surface over `HOLD` of the flesh's
/// radius `thick` at each vertex, so a haunch yields widely and a toe keeps
/// to its own bone. `side` is the net's mean edge.
fn soften(bound: &mut [Bound], around: &[Vec<u32>], thick: &[f64], side: f64) {
    const ROUNDS: usize = 128;
    // A share this small is not worth following.
    const LEAST: f32 = 1e-5;
    // Every round moves a weight an edge along with this chance: a walk
    // whose spread is half its steps' squares.
    let moves: Vec<f32> = thick
        .iter()
        .map(|t| HOLD * t / side)
        .map(|far| (2.0 * (far * far) / ROUNDS as f64).min(0.8) as f32)
        .collect();
    let mut held: BTreeMap<u16, Vec<(u32, f32)>> = BTreeMap::new();
    for (i, b) in bound.iter_mut().enumerate() {
        for (bone, w) in b.bones.drain(..) {
            held.entry(bone).or_default().push((i as u32, w as f32));
        }
    }
    let (mut now, mut next) = (vec![0.0f32; bound.len()], vec![0.0f32; bound.len()]);
    let mut met = vec![false; bound.len()];
    for (bone, skin) in held {
        // The vertices it has reached; those from `edge` on have not passed
        // it to their neighbours yet.
        let mut live: Vec<u32> = Vec::with_capacity(2 * skin.len());
        for (i, w) in skin {
            now[i as usize] = w;
            met[i as usize] = true;
            live.push(i);
        }
        let mut edge = 0;
        for _ in 0..ROUNDS {
            let reached = live.len();
            let mut waits = edge;
            for k in edge..reached {
                let i = live[k] as usize;
                if now[i] < LEAST {
                    live.swap(k, waits);
                    waits += 1;
                }
            }
            for k in waits..reached {
                for &j in &around[live[k] as usize] {
                    if !std::mem::replace(&mut met[j as usize], true) {
                        live.push(j);
                    }
                }
            }
            // Those that passed it on go before those that wait.
            live[edge..reached].rotate_left(waits - edge);
            edge += reached - waits;
            for &i in &live {
                let i = i as usize;
                let ring = &around[i];
                let from: f32 = ring.iter().map(|&j| now[j as usize]).sum();
                next[i] = now[i] + moves[i] * (from / ring.len().max(1) as f32 - now[i]);
            }
            std::mem::swap(&mut now, &mut next);
        }
        for i in live {
            let i = i as usize;
            bound[i].bones.push((bone, f64::from(now[i])));
            (now[i], next[i], met[i]) = (0.0, 0.0, false);
        }
    }
    for b in bound {
        b.bones = gather(b.bones.drain(..));
    }
}

/// Evens out what is bound to each vertex with its neighbours.
fn smooth(bound: &mut Vec<Bound>, around: &[Vec<u32>]) {
    for _ in 0..SMOOTH {
        *bound = around
            .iter()
            .zip(bound.iter())
            .map(|(ring, own)| {
                if ring.is_empty() {
                    return own.clone();
                }
                let w = 0.5 / ring.len() as f64;
                let each = |f: &dyn Fn(&Bound) -> f64| {
                    0.5 * f(own) + ring.iter().map(|&i| w * f(&bound[i as usize])).sum::<f64>()
                };
                Bound {
                    bones: gather(own.bones.iter().map(|&(b, x)| (b, 0.5 * x)).chain(
                        ring.iter().flat_map(|&i| {
                            bound[i as usize]
                                .bones
                                .iter()
                                .map(move |&(b, x)| (b, w * x))
                        }),
                    )),
                    flow: DVec3::new(
                        each(&|b| b.flow.x),
                        each(&|b| b.flow.y),
                        each(&|b| b.flow.z),
                    ),
                    length: each(&|b| b.length),
                    density: each(&|b| b.density),
                    stand: each(&|b| b.stand),
                }
            })
            .collect();
    }
}

/// The four heaviest, summing to 1. What the fifth weighs is taken off each,
/// so a bone that gives way to another does so at nothing.
pub(super) fn four(mut list: Vec<(u16, f64)>) -> ([u16; 4], [f32; 4]) {
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    if let Some(&(_, fifth)) = list.get(4)
        && list[0].1 > fifth
    {
        list.iter_mut().for_each(|b| b.1 -= fifth);
    }
    list.truncate(4);
    let total: f64 = list.iter().map(|p| p.1).sum();
    let (mut joints, mut weights) = ([0; 4], [0.0; 4]);
    for (k, (b, w)) in list.into_iter().enumerate() {
        joints[k] = b;
        weights[k] = (w / total) as f32;
    }
    (joints, weights)
}

/// Where a point lies on an unrolled tube: the angle round it from its
/// `up`, its radius there and the way along, over the caps too.
pub(super) fn unroll(h: &Hit, end: f64) -> (f64, f64, f64) {
    let round = (h.across * h.across + h.through * h.through).sqrt();
    let cap = (0.5 * (h.ring.width + h.ring.height) - round).max(0.0) + h.past.abs();
    let v = if h.past == 0.0 {
        h.ring.arc
    } else if h.at <= 0.0 {
        -cap
    } else {
        end + cap
    };
    (atan2(h.across, h.through), round, v)
}

/// An ellipsoid's axis it is thinnest along, and the two across it.
fn thinnest(b: &Blob) -> [usize; 3] {
    let r = b.radius;
    let t = (0..3).fold(0, |t, k| if r[k] < r[t] { k } else { t });
    [t, (t + 1) % 3, (t + 2) % 3]
}

/// Where a point of a hollow's wall lies on one half of it spread flat: a
/// half is what faces the other over its thinnest axis.
fn spread(b: &Blob, high: bool, p: DVec3) -> DVec2 {
    let v = DVec3::from(b.axes.map(|a| (p - b.at).dot(a)));
    let [t, x, y] = thinnest(b);
    let unit = (v / b.radius).normalize_or_zero();
    let off = acos(if high { unit[t] } else { -unit[t] }.clamp(-1.0, 1.0));
    let q = DVec2::new(v[x], v[y]) * if off > 1e-6 { off / sin(off) } else { 1.0 };
    // Its wall is seen from inside.
    let hand = b.axes[x].cross(b.axes[y]).dot(b.axes[t]);
    DVec2::new(if (hand > 0.0) == high { q.x } else { -q.x }, q.y)
}

/// Binds a net to the skeleton and lays its uvs out: a chart per limb, cut
/// along the side its `up` turns from, and one for each wall of a slit, which
/// its limb's chart would press flat.
pub(super) fn bind(name: &str, field: &Field<'_>, net: &Net, cell: f64) -> Result<Part, String> {
    let mut bound: Vec<Bound> = Vec::with_capacity(net.points.len());
    // The limb (or, past them, the loose ellipsoid) each vertex is on most.
    let mut most: Vec<usize> = Vec::with_capacity(net.points.len());
    // Shares fade out within about twice the longest blend.
    let tiles = Tiles::of(field, &net.points, 8.0 * cell, field.band);
    let mut thick: Vec<f64> = Vec::with_capacity(net.points.len());
    for &p in &net.points {
        if field.strands.is_empty() {
            let (k, b) = field
                .loose
                .iter()
                .enumerate()
                .min_by(|a, b| blob(a.1, p).total_cmp(&blob(b.1, p)))
                .ok_or_else(|| format!("part '{name}' has no flesh"))?;
            most.push(k);
            bound.push(Bound {
                bones: vec![(b.bone as u16, 1.0)],
                ..Bound::default()
            });
            thick.push(0.0);
            continue;
        }
        let close = near(tiles.at(p), p, cell);
        let mut b = Bound::default();
        let radius = |n: &Near| 0.5 * (n.hit.ring.width + n.hit.ring.height) * n.share;
        thick.push(close.iter().map(radius).sum());
        for n in &close {
            let s = field.strands[n.strand];
            bones(s, n.hit.ring.arc, n.share, &mut b.bones);
            b.flow += n.hit.ring.flow * n.share;
            b.length += n.hit.ring.coat * n.share;
            b.density += n.hit.ring.density * n.share;
            b.stand += n.hit.ring.stand * n.share;
        }
        b.bones = gather(b.bones);
        most.push(close[0].strand);
        bound.push(b);
    }
    let around = rings(net.points.len(), &net.triangles);
    smooth(&mut bound, &around);
    soften(&mut bound, &around, &thick, cell);

    let flat = |chart: usize, p: DVec3| -> (f64, f64, f64) {
        if field.strands.is_empty() {
            let b = field.loose[chart];
            let v = (p - b.at).normalize_or(b.axes[2]);
            let [x, y, z] = b.axes.map(|a| v.dot(a));
            let r = b.radius.max_element();
            let round = (x * x + y * y).sqrt() * r;
            // Reflected axes are left-handed: turn the other way.
            let hand = b.axes[0].cross(b.axes[1]).dot(b.axes[2]).signum();
            return (hand * atan2(x, y), round, acos(-z.clamp(-1.0, 1.0)) * r);
        }
        let s = field.strands[chart];
        let (a, r, v) = unroll(&s.hit(p), s.rings[s.rings.len() - 1].arc);
        (if s.reflected { -a } else { a }, r, v)
    };
    let limbs = field.strands.len().max(field.loose.len());
    let charts = limbs + 2 * field.hollows.len();
    let mut made: BTreeMap<(u32, usize, bool), u32> = BTreeMap::new();
    let mut from: Vec<(u32, usize)> = Vec::new();
    let mut unrolled: Vec<DVec2> = Vec::new();
    let mut indices: Vec<u32> = Vec::with_capacity(net.triangles.len() * 3);
    let pi = core::f64::consts::PI;
    // How far a point is from the limbs without what is cut into them.
    let limb = |p: DVec3| {
        let all = field.strands.iter().map(|s| s.hit(p).distance);
        all.fold(f64::INFINITY, f64::min)
    };
    // The hollow whose wall across its thinnest axis, or whose back where the
    // two meet, a triangle is on, and which half of it.
    let wall = |t: &[u32; 3]| {
        let [p, q, r] = t.map(|i| net.points[i as usize]);
        let middle = (p + q + r) / 3.0;
        let out = (q - p).cross(r - p).normalize_or_zero();
        field.hollows.iter().enumerate().find_map(|(h, b)| {
            let axis = b.axes[thinnest(b)[0]];
            let high = (middle - b.at).dot(axis) > 0.0;
            let facing = if high { -out.dot(axis) } else { out.dot(axis) };
            let off = blob(b, middle).abs() / (b.mass.blend + cell);
            let deep = limb(middle) < -b.mass.blend;
            (off < 0.5 && facing > 0.5 || off < 1.0 && deep).then_some((h, high))
        })
    };
    // A hollow pressed into its limb (an eye's) lies in the limb's chart as
    // it is; one cut into it on edge (a mouth) does not.
    let slits: Vec<bool> = (field.hollows.iter())
        .map(|b| {
            let axis = b.axes[thinnest(b)[0]];
            let slope = |a: DVec3| limb(b.at + a * cell) - limb(b.at - a * cell);
            let out = DVec3::new(slope(DVec3::X), slope(DVec3::Y), slope(DVec3::Z));
            out.normalize_or_zero().dot(axis).abs() < 0.5
        })
        .collect();
    for t in &net.triangles {
        if let Some((h, high)) = wall(t).filter(|w| slits[w.0]) {
            let b = field.hollows[h];
            let chart = limbs + 2 * h + usize::from(high);
            for &i in t {
                indices.push(*made.entry((i, chart, false)).or_insert_with(|| {
                    from.push((i, chart));
                    unrolled.push(spread(b, high, net.points[i as usize]));
                    from.len() as u32 - 1
                }));
            }
            continue;
        }
        let own = t.map(|i| most[i as usize]);
        let chart = if own[1] == own[2] { own[1] } else { own[0] };
        let at = t.map(|i| flat(chart, net.points[i as usize]));
        let turns = at.map(|a| a.0);
        let across = turns.iter().fold(f64::NEG_INFINITY, |m, &a| m.max(a))
            - turns.iter().fold(f64::INFINITY, |m, &a| m.min(a))
            > pi;
        for (&i, (a, r, v)) in t.iter().zip(at) {
            let wrapped = across && a < 0.0;
            let turn = if wrapped { a + 2.0 * pi } else { a };
            let k = *made.entry((i, chart, wrapped)).or_insert_with(|| {
                from.push((i, chart));
                unrolled.push(DVec2::new(turn * r, v));
                from.len() as u32 - 1
            });
            indices.push(k);
        }
    }
    settle(&mut unrolled, &indices);
    let uvs = pack(&unrolled, &from, charts, cell);

    let mut part = Part {
        name: name.to_string(),
        mesh: finish(
            &from
                .iter()
                .map(|f| net.points[f.0 as usize])
                .collect::<Vec<_>>(),
            &from
                .iter()
                .map(|f| net.normals[f.0 as usize])
                .collect::<Vec<_>>(),
            &uvs,
            indices,
        ),
        joints: Vec::with_capacity(from.len()),
        weights: Vec::with_capacity(from.len()),
        coat: Coat::default(),
        maps: None,
    };
    for (i, _) in &from {
        let b = &bound[*i as usize];
        let (joints, weights) = four(b.bones.clone());
        part.joints.push(joints);
        part.weights.push(weights);
        let n = net.normals[*i as usize];
        let flow = (b.flow - n * b.flow.dot(n)).normalize_or_zero();
        let flow = flow * cos(b.stand) + n * sin(b.stand);
        part.coat.flow.push(flow.as_vec3().to_array());
        part.coat.length.push(b.length as f32);
        part.coat.density.push(b.density as f32);
    }
    Ok(part)
}

/// Turns the triangles an unrolled chart folded over (an ear's cup, a toe, a
/// limb's root) back: the vertices round them move to their neighbours'
/// middle, those on a chart's edge along the edge, until none is folded or
/// `ROUNDS` have passed.
fn settle(at: &mut [DVec2], indices: &[u32]) {
    const ROUNDS: usize = 400;
    let triangles = indices.as_chunks::<3>().0;
    // Each side's count tells the edge of a chart from its inside.
    let mut sides: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for t in triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); at.len()];
    let mut edge: Vec<Vec<u32>> = vec![Vec::new(); at.len()];
    for (&(a, b), &n) in &sides {
        for (a, b) in [(a, b), (b, a)] {
            around[a as usize].push(b);
            if n == 1 {
                edge[a as usize].push(b);
            }
        }
    }
    // Unrolled, a face seen from outside turns clockwise.
    let folded = |at: &[DVec2], t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| at[i as usize]);
        (b - a).perp_dot(c - a) >= 0.0
    };
    for _ in 0..ROUNDS {
        let mut moved: Vec<u32> = triangles
            .iter()
            .filter(|t| folded(at, t))
            .flatten()
            .copied()
            .collect();
        if moved.is_empty() {
            return;
        }
        moved.sort_unstable();
        moved.dedup();
        for i in moved {
            let i = i as usize;
            let ring = match edge[i].len() {
                0 => &around[i],
                2 => &edge[i],
                _ => continue,
            };
            let sum: DVec2 = ring.iter().map(|&j| at[j as usize]).sum();
            at[i] = sum / ring.len() as f64;
        }
    }
}

/// Charts in metres laid on shelves in one square, a gutter between them.
fn pack(at: &[DVec2], from: &[(u32, usize)], charts: usize, cell: f64) -> Vec<[f64; 2]> {
    let gutter = 2.0 * cell;
    let mut boxes = vec![(DVec2::INFINITY, DVec2::NEG_INFINITY); charts];
    for (p, (_, c)) in at.iter().zip(from) {
        boxes[*c] = (boxes[*c].0.min(*p), boxes[*c].1.max(*p));
    }
    let size = |c: usize| (boxes[c].1 - boxes[c].0).max(DVec2::ZERO) + DVec2::splat(gutter);
    let mut order: Vec<usize> = (0..charts).filter(|&c| boxes[c].0.is_finite()).collect();
    order.sort_by(|&a, &b| size(b).y.total_cmp(&size(a).y).then(a.cmp(&b)));
    let area: f64 = order.iter().map(|&c| size(c).x * size(c).y).sum();
    let widest = order.iter().map(|&c| size(c).x).fold(0.0, f64::max);
    let mut side = area.sqrt().max(widest);
    let mut corner = vec![DVec2::ZERO; charts];
    loop {
        let (mut pen, mut shelf) = (DVec2::ZERO, 0.0);
        for &c in &order {
            let s = size(c);
            if pen.x + s.x > side {
                pen = DVec2::new(0.0, pen.y + shelf);
                shelf = 0.0;
            }
            corner[c] = pen;
            pen.x += s.x;
            shelf = s.y.max(shelf);
        }
        if pen.y + shelf <= side {
            break;
        }
        side *= 1.03;
    }
    at.iter()
        .zip(from)
        .map(|(p, (_, c))| {
            let q = (*p - boxes[*c].0 + corner[*c] + DVec2::splat(0.5 * gutter)) / side;
            [q.x, q.y]
        })
        .collect()
}

/// Spreads `n` roots over the skin by its density.
pub(super) fn plant(part: &mut Part, seed: u32, n: u32) {
    let grown = |i: usize| {
        if part.coat.length[i] > 0.0 {
            f64::from(part.coat.density[i])
        } else {
            0.0
        }
    };
    let mut rng = Rng::new(seed).fork("roots").fork(&part.name);
    part.coat.roots = scatter(&part.mesh, grown, n, &mut rng);
}

fn segment(p: DVec3, a: DVec3, b: DVec3) -> (f64, f64) {
    let d = b - a;
    let t = (p - a).dot(d) / d.length_squared().max(1e-18);
    ((p - a - d * t.clamp(0.0, 1.0)).length(), t)
}

/// Each bone's flesh as a capsule along its sections' middles, as wide as
/// the skin bound to it is far from there.
pub(super) fn capsules(parts: &[Part], body: &Body) -> Vec<Capsule> {
    let mut out = Vec::with_capacity(body.joints.len());
    for s in &body.strands {
        for k in 0..s.bones {
            let (a, b): (Ring, Ring) = (s.rings[k * STEPS], s.rings[(k + 1) * STEPS]);
            out.push((
                Capsule {
                    bone: s.first_bone + k,
                    a: a.at,
                    b: b.at,
                    radius: 0.25 * (a.width + a.height + b.width + b.height),
                },
                (0.0, 0u32),
                k + 1 == s.bones,
            ));
        }
    }
    out.sort_by_key(|c| c.0.bone);
    for part in parts {
        for (i, p) in part.mesh.positions.iter().enumerate() {
            if part.weights[i][0] < 0.5 {
                continue;
            }
            let (c, sum, _) = &mut out[usize::from(part.joints[i][0])];
            let (d, t) = segment(DVec3::from(p.map(f64::from)), c.a, c.b);
            if (0.0..=1.0).contains(&t) {
                sum.0 += d;
                sum.1 += 1;
            }
        }
    }
    out.into_iter()
        .map(|(mut c, (sum, n), last)| {
            if n > 0 {
                c.radius = sum / f64::from(n);
            }
            // A last bone's flesh ends about where the bone does.
            if last {
                let l = (c.b - c.a).length();
                c.b =
                    c.a.lerp(c.b, (1.0 - c.radius / l.max(1e-9)).clamp(0.05, 1.0));
            }
            c
        })
        .collect()
}

/// The limbs it stands on, and the lowest flesh round each one's last bone.
pub(super) fn legs(c: &Creature, nets: &[Net], body: &Body) -> Vec<Leg> {
    let nearest = |p: DVec3| {
        let far = |j: &Joint| segment(p, j.head, j.tail).0;
        // Blades' bones come after the limbs'.
        let limbs = body.strands.iter().map(|s| s.bones).sum();
        let all = body.joints[..limbs].iter().map(far).enumerate();
        all.min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |(i, _)| i)
    };
    body.strands
        .iter()
        .filter(|s| c.limbs[s.limb].foot)
        .map(|s| {
            let last = s.first_bone + s.bones - 1;
            let j = &body.joints[last];
            let middle = j.head.lerp(j.tail, 0.5);
            let low = nets
                .iter()
                .flat_map(|n| &n.points)
                .filter(|p| p.y < middle.y && nearest(**p) == last)
                .map(|p| p.y)
                .fold(middle.y, f64::min);
            Leg {
                bones: (s.first_bone..s.first_bone + s.bones).collect(),
                sole: DVec3::new(middle.x, low, middle.z),
            }
        })
        .collect()
}
