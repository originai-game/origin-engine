//! A shaped person as meshes, one per surface that needs a material.
use super::bend::Shape;
use super::lashes::{Strands, lashes};
use super::suit::Suit;
use super::{Model, Shaped};
use crate::generators::{Mesh, finish, vertex_normals};
use glam::{DVec2, DVec3};
use og_core::math::double::acos;
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// What an expression adds at its full weight.
#[derive(Clone, Debug, PartialEq)]
pub struct Expression {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
}

/// One surface of a person.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: &'static str,
    pub mesh: Mesh,
    /// Four of the person's bones per vertex, heaviest first, and their
    /// weights, summing to 1.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    /// The head's in `Grown::expressions`' order, the suit's as
    /// `Grown::bends` numbers them, and the hands' too where the suit is cut
    /// short of them; else the hands have none.
    pub expressions: Vec<Expression>,
}

/// Vertices at rest and in each expression.
pub(super) struct Cloud<'a> {
    pub(super) rest: &'a [DVec3],
    pub(super) expressions: Vec<Vec<DVec3>>,
    /// What each adds to the normals, where that is not read off the rest
    /// surface it moves.
    pub(super) normals: Option<Vec<Vec<DVec3>>>,
    /// The whole surface, which lights the faces, where they are only what
    /// shows of it.
    pub(super) whole: Option<&'a [[u32; 3]]>,
}

/// Faces of a cloud with a uv per corner as an indexed mesh: a vertex splits
/// where its corners' uvs differ.
pub(super) fn part(
    name: &'static str,
    of: &Cloud<'_>,
    faces: &[[u32; 3]],
    uvs: Option<&[[f64; 2]]>,
    bound: impl Fn(usize) -> ([u16; 4], [f32; 4]),
) -> Part {
    let flat = faces.as_flattened();
    let mut seen: BTreeMap<(u32, [i64; 2]), u32> = BTreeMap::new();
    let mut from = Vec::new();
    let mut uv = Vec::new();
    let indices = flat
        .iter()
        .enumerate()
        .map(|(c, &i)| {
            let at = uvs.map_or([0.0; 2], |u| u[c]);
            let key = (i, at.map(|x| (x * 65536.0).round() as i64));
            *seen.entry(key).or_insert_with(|| {
                from.push(i as usize);
                uv.push(at);
                from.len() as u32 - 1
            })
        })
        .collect();
    if uvs.is_none() {
        uv.clear();
    }
    let pick = |v: &[DVec3]| -> Vec<DVec3> { from.iter().map(|&i| v[i]).collect() };
    let narrow = |v: Vec<DVec3>| v.iter().map(|p| p.as_vec3().to_array()).collect();
    let whole = of.whole.map_or(flat, |w| w.as_flattened());
    let normals = vertex_normals(of.rest, whole);
    let expressions = of
        .expressions
        .iter()
        .enumerate()
        .map(|(e, by)| {
            let turned = match &of.normals {
                Some(own) => pick(&own[e]),
                None => {
                    let posed: Vec<DVec3> = of.rest.iter().zip(by).map(|(p, d)| *p + *d).collect();
                    let mut turned = vertex_normals(&posed, whole);
                    turned.iter_mut().zip(&normals).for_each(|(a, b)| *a -= *b);
                    pick(&turned)
                }
            };
            Expression {
                positions: narrow(pick(by)),
                normals: narrow(turned),
            }
        })
        .collect();
    let (joints, weights) = from.iter().map(|&i| bound(i)).unzip();
    Part {
        name,
        mesh: finish(&pick(of.rest), &pick(&normals), &uv, indices),
        joints,
        weights,
        expressions,
    }
}

/// Each fine vertex as shares of coarse ones.
type Shares = Vec<Vec<(u32, f64)>>;

/// One level of Loop subdivision inside each tooth, its border kept, so an
/// edge is round and paint shows no facets. Answers the finer faces, their
/// corners' uvs and the vertices.
fn subdivide(faces: &[[u32; 3]], uvs: &[[f64; 2]]) -> (Vec<[u32; 3]>, Vec<[f64; 2]>, Shares) {
    let mut local: BTreeMap<u32, u32> = BTreeMap::new();
    for &i in faces.as_flattened() {
        local.entry(i).or_default();
    }
    local.values_mut().zip(0..).for_each(|(v, k)| *v = k);
    let n = local.len() as u32;
    // Each edge's ends and the corners across it.
    let mut edges: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    let sides = |f: &[u32; 3]| [(f[0], f[1], f[2]), (f[1], f[2], f[0]), (f[2], f[0], f[1])];
    for f in faces {
        for (a, b, c) in sides(f) {
            edges.entry((a.min(b), a.max(b))).or_default().push(c);
        }
    }
    let middle: BTreeMap<(u32, u32), u32> = edges.keys().zip(n..).map(|(e, i)| (*e, i)).collect();
    let mut near: BTreeMap<u32, (Vec<u32>, bool)> = BTreeMap::new();
    for (&(a, b), across) in &edges {
        for (i, k) in [(a, b), (b, a)] {
            let at = near.entry(i).or_default();
            at.0.push(k);
            at.1 |= across.len() == 1;
        }
    }
    let mut shares: Shares = near
        .iter()
        .map(|(&i, (around, border))| {
            if *border {
                return vec![(i, 1.0)];
            }
            let k = around.len() as f64;
            let w = if around.len() == 3 {
                3.0 / 16.0
            } else {
                3.0 / (8.0 * k)
            };
            let mut row: Vec<(u32, f64)> = around.iter().map(|&a| (a, w)).collect();
            row.push((i, 1.0 - k * w));
            row
        })
        .collect();
    shares.extend(edges.iter().map(|(&(a, b), across)| {
        if across.len() == 1 {
            return vec![(a, 0.5), (b, 0.5)];
        }
        let mut row = vec![(a, 0.375), (b, 0.375)];
        row.extend(across.iter().map(|&c| (c, 0.125)));
        row
    }));
    let mut fine = Vec::with_capacity(faces.len() * 4);
    let mut fine_uvs = Vec::with_capacity(faces.len() * 12);
    let half = |a: [f64; 2], b: [f64; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    for (f, uv) in faces.iter().zip(uvs.as_chunks::<3>().0) {
        let corner = f.map(|i| local[&i]);
        let mid = sides(f).map(|(a, b, _)| middle[&(a.min(b), a.max(b))]);
        let mid_uv = [half(uv[0], uv[1]), half(uv[1], uv[2]), half(uv[2], uv[0])];
        for k in 0..3 {
            let last = (k + 2) % 3;
            fine.push([corner[k], mid[k], mid[last]]);
            fine_uvs.extend([uv[k], mid_uv[k], mid_uv[last]]);
        }
        fine.push(mid);
        fine_uvs.extend(mid_uv);
    }
    (fine, fine_uvs, shares)
}

/// An eyeball's uvs, the pupil at the centre and the equator at the edge of
/// the unit square.
pub(super) fn eye_uvs(at: &[DVec3], ball: &[usize], iris: &[usize]) -> Vec<[f64; 2]> {
    let mean = |v: &[usize]| v.iter().map(|&i| at[i]).sum::<DVec3>() / v.len().max(1) as f64;
    let points: Vec<DVec3> = ball.iter().map(|&i| at[i]).collect();
    let centre = super::contact::sphere(&points);
    let look = (mean(iris) - centre).normalize_or(DVec3::Z);
    let up = (DVec3::Y - look * look.y).normalize_or(DVec3::Y);
    let right = up.cross(look);
    at.iter()
        .map(|p| {
            let d = (*p - centre).normalize_or(look);
            let out = DVec2::new(d.dot(right), d.dot(up)).normalize_or_zero();
            let r = (acos(d.dot(look).clamp(-1.0, 1.0)) / PI).min(0.5);
            [0.5 + out.x * r, 0.5 - out.y * r]
        })
        .collect()
}

pub(super) fn parts(
    m: &Model,
    s: &Shaped,
    suit: &Suit,
    // The suit's, and those of the skin beside it.
    [bends, bare]: [Vec<Shape>; 2],
    covered: &[bool],
) -> Vec<Part> {
    let head: Vec<DVec3> = m.head.iter().map(|&i| s.positions[i as usize]).collect();
    let cloud = Cloud {
        rest: &head,
        expressions: s.expressions.clone(),
        normals: None,
        whole: None,
    };
    let bound = |i: usize| {
        let i = m.head[i] as usize;
        (s.joints[i], s.weights[i])
    };
    let mask = |names: &[&str]| names.iter().fold(0, |b, n| b | m.head_groups.mask(n));
    let is = |i: usize, g: u64| m.head_groups.bits[i] & g != 0;
    let whole = |t: &[u32; 3], g: u64| t.iter().all(|&i| is(i as usize, g));
    // The faces that pass, and their corners' uvs.
    let take = |test: &dyn Fn(&[u32; 3]) -> bool| -> (Vec<[u32; 3]>, Vec<[f64; 2]>) {
        let kept = m
            .head_triangles
            .iter()
            .zip(m.head_uvs.as_chunks::<3>().0)
            .filter(|(t, _)| test(t));
        let (faces, uvs): (Vec<_>, Vec<_>) = kept.map(|(t, u)| (*t, *u)).unzip();
        let uvs = uvs
            .as_flattened()
            .iter()
            .map(|u| [f64::from(u[0]), 1.0 - f64::from(u[1])])
            .collect();
        (faces, uvs)
    };
    let mut out = Vec::new();
    let skin = mask(&["skin"]);
    let hidden = |t: &[u32; 3]| t.iter().all(|&i| suit.covered[m.head[i as usize] as usize]);
    let (faces, uvs) = take(&|t| whole(t, skin) && !hidden(t));
    out.push(part("skin", &cloud, &faces, Some(&uvs), bound));
    let (ball, iris) = (mask(&["eye_exteriors"]), mask(&["irises"]));
    let (mut eyes, mut eye_corners) = (Vec::new(), Vec::new());
    for side in ["left_eye", "right_eye"] {
        let side = mask(&[side]);
        let own = |g: u64| -> Vec<usize> {
            (0..head.len())
                .filter(|&i| is(i, side) && is(i, g))
                .collect()
        };
        let uv = eye_uvs(&head, &own(ball), &own(iris));
        let (faces, _) = take(&|t| whole(t, side) && whole(t, ball));
        eye_corners.extend(faces.as_flattened().iter().map(|&i| uv[i as usize]));
        eyes.extend(faces);
    }
    out.push(part("eyes", &cloud, &eyes, Some(&eye_corners), bound));
    let jaws = mask(&["upper_teeth_and_gums", "lower_teeth_and_gums"]);
    let (tooth, tongue) = (mask(&["teeth"]), mask(&["tongue"]));
    let (faces, uvs) = take(&|t| whole(t, jaws) && whole(t, tooth));
    if let Some(&first) = faces.as_flattened().first() {
        let (faces, uvs, shares) = subdivide(&faces, &uvs);
        let finer = |v: &[DVec3]| -> Vec<DVec3> {
            shares
                .iter()
                .map(|row| row.iter().map(|&(i, w)| v[i as usize] * w).sum())
                .collect()
        };
        let rest = finer(&head);
        let fine = Cloud {
            rest: &rest,
            expressions: s.expressions.iter().map(|d| finer(d)).collect(),
            normals: None,
            whole: None,
        };
        // A tooth is rigid: the jaw's drop is an expression, not a bone.
        let stiff = bound(first as usize);
        out.push(part("teeth", &fine, &faces, Some(&uvs), |_| stiff));
    }
    let (faces, uvs) = take(&|t| whole(t, jaws) && !whole(t, tooth));
    out.push(part("gums", &cloud, &faces, Some(&uvs), bound));
    let (faces, uvs) = take(&|t| whole(t, tongue));
    out.push(part("tongue", &cloud, &faces, Some(&uvs), bound));
    out.push(brush(m, &s.expressions, &head, m.joint("head") as u16, 1.));
    // Of faces below the head, those no garment covers.
    let shown = |t: &[u32; 3]| !t.iter().all(|&i| covered[suit.on(i as usize)]);
    let split = |shapes: Vec<Shape>| -> (Vec<Vec<DVec3>>, Vec<Vec<DVec3>>) {
        shapes.into_iter().map(|s| (s.positions, s.normals)).unzip()
    };
    let (expressions, normals) = split(bends);
    let cloth = Cloud {
        rest: &suit.positions,
        expressions,
        normals: Some(normals),
        whole: Some(&suit.faces),
    };
    let faces: Vec<[u32; 3]> = suit.faces.iter().copied().filter(shown).collect();
    out.push(part("suit", &cloth, &faces, None, |i| {
        (suit.joints[i], suit.weights[i])
    }));
    // The hands, and what of the limbs the suit leaves bare.
    let below: Vec<[u32; 3]> = m.body_faces().collect();
    let (faces, uvs): (Vec<_>, Vec<_>) = below
        .iter()
        .zip(m.body_uvs.as_chunks::<3>().0)
        .filter(|(t, _)| shown(t) && t.iter().any(|&i| suit.bare[i as usize]))
        .map(|(t, u)| (*t, u.map(|[u, v]| [f64::from(u), 1.0 - f64::from(v)])))
        .unzip();
    let (expressions, normals) = split(bare);
    let flesh = Cloud {
        rest: &s.positions,
        expressions,
        normals: Some(normals),
        whole: Some(&below),
    };
    out.push(part(
        "hands",
        &flesh,
        &faces,
        Some(uvs.as_flattened()),
        |i| (s.joints[i], s.weights[i]),
    ));
    out
}

/// Both eyes' lashes, which follow the lids through every expression.
pub(super) fn brush(m: &Model, moves: &[Vec<DVec3>], head: &[DVec3], bone: u16, size: f64) -> Part {
    let grow = |now: &[DVec3]| {
        let mut all = Strands::default();
        for side in [1.0, -1.0] {
            let (p, n, uv, f) = lashes(m, head, now, side, size);
            let first = all.0.len() as u32;
            all.0.extend(p);
            all.1.extend(n);
            all.2.extend(uv);
            all.3.extend(f.iter().map(|t| t.map(|i| i + first)));
        }
        all
    };
    let (positions, normals, uvs, faces) = grow(head);
    let expressions = moves
        .iter()
        .map(|by| {
            let posed: Vec<DVec3> = head.iter().zip(by).map(|(p, d)| *p + *d).collect();
            let (p, n, ..) = grow(&posed);
            let less = |a: Vec<DVec3>, b: &[DVec3]| {
                a.iter()
                    .zip(b)
                    .map(|(a, b)| (*a - *b).as_vec3().to_array())
                    .collect()
            };
            Expression {
                positions: less(p, &positions),
                normals: less(n, &normals),
            }
        })
        .collect();
    Part {
        name: "lashes",
        joints: vec![[bone, 0, 0, 0]; positions.len()],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; positions.len()],
        mesh: finish(&positions, &normals, &uvs, faces.into_flattened()),
        expressions,
    }
}
