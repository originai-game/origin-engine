//! The skin below the head, painted over the body's uv layout: palms and
//! soles, nails, knuckles, creases, elbows and knees.
//!
//! Every mark is placed by the model's own joints on its template, whose
//! uvs every person shares, so one painting fits every build.
use super::super::model::FINGERS;
use super::super::raster;
use super::{BLOOD, DEEP, Encode, MELANIN, Maps, Model, PALE, SHADE, Skin, byte, ramp};
use crate::generators::vertex_normals;
use glam::{DVec2, DVec3, Vec3};
use og_core::math::double::{exp, ln, pow, sin};
use og_core::noise::perlin3;
use og_core::rng::Rng;

const NONE: u32 = u32::MAX;
/// Texels a map runs on past its islands' edges, for its smaller levels.
const MARGIN: usize = 6;
/// Palm lines, across from the index's knuckle to the little finger's and
/// along to the fingers, in palm widths: control points, half width in
/// metres and depth.
const PALM: [([[f64; 2]; 4], f64, f64); 3] = [
    (
        [[1.12, -0.02], [0.75, -0.10], [0.40, -0.05], [0.18, 0.22]],
        5.5e-4,
        1.0,
    ),
    (
        [[-0.22, -0.10], [0.25, -0.18], [0.70, -0.42], [1.10, -0.62]],
        5.5e-4,
        0.9,
    ),
    (
        [[-0.22, -0.12], [0.32, -0.25], [0.42, -0.80], [0.22, -1.15]],
        6e-4,
        1.0,
    ),
];

/// What one point of skin has more of than the neck's.
#[derive(Clone, Copy, Default)]
struct Dab {
    melanin: f64,
    blood: f64,
    shade: f64,
    /// How far its melanin gives way as a palm's does, 0..1.
    pale: f64,
    /// Metres off the shape.
    relief: f64,
    rough: f64,
}

impl Dab {
    /// A crease `depth` metres deep.
    fn crease(&mut self, share: f64, depth: f64, blood: f64, shade: f64) {
        self.relief -= depth * share;
        self.blood += blood * share;
        self.shade += shade * share;
    }
}

fn soft(from: f64, to: f64, x: f64) -> f64 {
    f64::from(ramp(from as f32, to as f32, x as f32))
}

/// A line's cover `off` its middle. One thinner than a texel covers its
/// share of it.
fn line(off: f64, half: f64, texel: f64) -> f64 {
    let wide = half.max(0.8 * texel);
    let d = off / wide;
    exp(-d * d) * half / wide
}

fn uneven(seed: u32, at: DVec3, per: f64) -> f64 {
    let p = (at * per).as_vec3();
    2.0 * f64::from(perlin3(seed, p.x, p.y, p.z))
}

struct Finger {
    /// Its four joints, the last in its tip, and which way its back faces.
    joints: [DVec3; 4],
    backs: [DVec3; 4],
    /// Half its width at the last joint and how far it reaches past it.
    half: f64,
    end: f64,
    thumb: bool,
}

struct Hand {
    fingers: Vec<Finger>,
    back: DVec3,
    wrist: DVec3,
    /// The palm's corner, its unit axes and its width.
    from: DVec3,
    across: DVec3,
    along: DVec3,
    width: f64,
    lines: Vec<(Vec<DVec2>, f64, f64)>,
    side: f64,
}

/// How far `p` is from `a` to `b`.
fn off(p: DVec3, a: DVec3, b: DVec3) -> f64 {
    let e = b - a;
    let t = ((p - a).dot(e) / e.length_squared().max(1e-18)).clamp(0.0, 1.0);
    (p - a - e * t).length()
}

/// The way a joint's flesh faces that is a limb's outside: the back of a
/// hand, the tip of an elbow, a kneecap.
fn back(m: &Model, joint: &str, side: f64) -> DVec3 {
    m.joint_backs[m.joint(joint)] * side
}

impl Hand {
    fn new(m: &Model, name: &str, side: f64, rng: &mut Rng) -> Self {
        let group = m.groups.mask(&format!("{name}_hand"));
        let flesh: Vec<DVec3> = (m.template.iter().zip(&m.groups.bits))
            .filter(|(_, g)| *g & group != 0)
            .map(|(p, _)| *p)
            .collect();
        let bones: Vec<([DVec3; 4], [DVec3; 4])> = FINGERS
            .iter()
            .map(|f| {
                let named = [1, 2, 3, 4].map(|i| format!("{name}_hand_{f}_{i}"));
                (
                    named.each_ref().map(|n| m.joint_template[m.joint(n)]),
                    named.each_ref().map(|n| back(m, n, side)),
                )
            })
            .collect();
        let fingers: Vec<Finger> = (0..bones.len())
            .map(|k| {
                let (joints, backs) = bones[k];
                let axis = (joints[3] - joints[2]).normalize();
                let across = axis.cross(backs[2]).normalize();
                let length = joints[3].distance(joints[2]);
                let (mut wide, mut end) = (Vec::new(), 0.0f64);
                for p in &flesh {
                    let up = (*p - joints[3]).dot(axis);
                    if up > -0.3 * length && nearest(&bones, *p) == k {
                        wide.push((*p - joints[3]).dot(across).abs());
                        end = end.max(up);
                    }
                }
                wide.sort_by(f64::total_cmp);
                Finger {
                    joints,
                    backs,
                    half: wide.get(wide.len() * 24 / 25).copied().unwrap_or(0.007),
                    end,
                    thumb: k == 0,
                }
            })
            .collect();
        let wrist = m.joint_template[m.joint(&format!("{name}_hand"))];
        let back: DVec3 = fingers[1..].iter().map(|f| f.backs[0]).sum();
        let back = back.normalize();
        let from = fingers[1].joints[0];
        let across = fingers[4].joints[0] - from;
        let width = across.length();
        let across = across / width;
        let along = back.cross(across).normalize();
        let middle = fingers[1..].iter().map(|f| f.joints[0]).sum::<DVec3>() / 4.0;
        let along = along * (middle - wrist).dot(along).signum();
        let lines = PALM
            .iter()
            .map(|(way, half, depth)| {
                let way = way.map(|p| {
                    DVec2::from_array(p)
                        + DVec2::new(rng.range(-0.05, 0.05), rng.range(-0.05, 0.05))
                });
                let points = (0..=24).map(|i| {
                    let t = f64::from(i) / 24.0;
                    let u = 1.0 - t;
                    way[0] * (u * u * u)
                        + way[1] * (3.0 * u * u * t)
                        + way[2] * (3.0 * u * t * t)
                        + way[3] * (t * t * t)
                });
                (points.collect(), *half, *depth)
            })
            .collect();
        Self {
            fingers,
            back,
            wrist,
            from,
            across,
            along,
            width,
            lines,
            side,
        }
    }

    fn paint(&self, p: DVec3, n: DVec3, texel: f64, s: &Skin, d: &mut Dab) {
        let out = n.dot(self.back);
        let by: Vec<f64> = (self.fingers.iter())
            .map(|f| {
                f.joints
                    .windows(2)
                    .map(|e| off(p, e[0], e[1]))
                    .fold(f64::MAX, f64::min)
            })
            .collect();
        let k = (0..by.len())
            .min_by(|a, b| by[*a].total_cmp(&by[*b]))
            .unwrap_or(0);
        let f = &self.fingers[k];
        // A palm gives way to the forearm over the wrist.
        let up = (p - self.wrist).dot(self.along);
        let past = soft(-0.007, 0.022, up);
        let palm = soft(-0.25, 0.25, -out) * past;
        d.pale = d.pale.max(palm);
        d.melanin -= 0.06 * palm;
        d.blood += 0.11 * palm;
        d.rough -= 0.03 * palm;
        for (at, share) in [(0.0, 1.0), (0.007, 0.6)] {
            let bow = 0.0012 * sin((p - self.wrist).dot(self.across) * 130.0 + at * 300.0);
            let g = line(up - at - bow, 4e-4, texel) * soft(0.1, 0.5, -out) * share;
            d.crease(g, 1e-4, 0.14, 0.06);
        }

        // Tendons run from the wrist to the knuckles.
        let hand = soft(0.2, 0.7, out);
        for f in &self.fingers[1..] {
            let to = f.joints[0];
            let t = (p - self.wrist).dot(to - self.wrist) / to.distance_squared(self.wrist);
            let run = soft(0.1, 0.5, t) * (1.0 - soft(0.85, 1.05, t));
            d.relief += 2.2e-4
                * line(
                    across_only(off_line(p, self.wrist, to), self.back),
                    0.0026,
                    texel,
                )
                * hand
                * run;
            let knuckle = to + self.back * 0.012;
            let near = p.distance(knuckle) / 0.010;
            let near = exp(-near * near) * soft(0.0, 0.5, out);
            d.melanin += 0.05 * near;
            d.blood += 0.12 * near;
        }

        self.finger(k, p, n, texel, s, d);
        if !f.thumb {
            // Where the finger leaves the palm.
            let a = (f.joints[1] - f.joints[0]).normalize();
            let inner = soft(-0.15, 0.35, -out);
            let g = line((p - f.joints[0]).dot(a) - 0.022, 4e-4, texel) * inner;
            d.crease(g, 1.2e-4, 0.28, 0.10);
        }
        let at = DVec2::new(
            (p - self.from).dot(self.across),
            (p - self.from).dot(self.along),
        ) / self.width;
        let inner = soft(-0.1, 0.3, -out);
        if inner > 0.0 {
            for (points, half, depth) in &self.lines {
                let last = (points.len() - 1) as f64;
                let (mut least, mut run) = (f64::MAX, 0.0);
                for (i, e) in points.windows(2).enumerate() {
                    let (t, d) = super::plane::along(at, e[0], e[1]);
                    if d < least {
                        (least, run) = (d, (i as f64 + t) / last);
                    }
                }
                let ends = soft(0.0, 0.12, run) * soft(0.0, 0.25, 1.0 - run);
                let g = line(least * self.width, *half, texel) * ends * inner * depth;
                d.crease(g, 1.6e-4, 0.30, 0.13);
            }
        }
    }

    fn finger(&self, k: usize, p: DVec3, n: DVec3, texel: f64, s: &Skin, d: &mut Dab) {
        let f = &self.fingers[k];
        let q = &f.joints;
        let axis = (q[3] - q[2]).normalize();
        let up = (f.backs[2] - axis * f.backs[2].dot(axis)).normalize();
        let r = p - q[3];
        let (x, y) = (r.dot(axis.cross(up)), r.dot(axis));

        // The nail: a rounded plate on the back of the last joint.
        let half = 0.80 * f.half;
        let from = f.end - if f.thumb { 0.0165 } else { 0.0125 };
        let to = f.end - 0.0012;
        let (u, v) = (
            x.abs() / half,
            (y - 0.5 * (from + to)) / (0.5 * (to - from)),
        );
        let ring = pow(pow(u, 3.2) + pow(v.abs(), 3.2), 1.0 / 3.2);
        let edge = (1.6 * texel / half).max(0.08);
        let top = soft(0.10, 0.35, n.dot(up));
        let nail = (1.0 - soft(1.0, 1.0 + edge, ring)) * top;
        let far = pow(
            (u / 0.9) * (u / 0.9) + ((v + 1.05) / 0.55) * ((v + 1.05) / 0.55),
            0.5,
        );
        let moon = (1.0 - soft(0.50, 0.62, far)) * nail;
        let free = soft(0.0, 0.08, v - 0.84 - 0.10 * u * u) * nail;
        let rim = (ring - 1.0 - edge) / edge;
        let fold = exp(-rim * rim) * top * (1.0 - soft(0.7, 0.9, v));
        d.pale = d.pale.max(0.8 * nail);
        d.melanin -= 0.13 * nail + 0.10 * free;
        d.blood += 0.15 * nail - 0.12 * moon - 0.22 * free + 0.10 * fold;
        d.shade += 0.12 * fold;
        d.relief += 1.5e-4 * nail * (1.0 - 0.55 * (u * u).min(1.0)) - 0.9e-4 * fold;
        d.rough -= 0.22 * nail;
        d.blood += 0.15 * (1.0 - nail) * soft(-0.004, 0.008, y);

        // Loose skin on the back of the two bending joints, creases inside.
        let deep = 0.75 + 0.7 * s.age;
        for i in [1, 2] {
            let a = ((q[i] - q[i - 1]).normalize() + (q[i + 1] - q[i]).normalize()).normalize();
            let up = (f.backs[i] - a * f.backs[i].dot(a)).normalize();
            let r = p - q[i];
            let (y, x) = (r.dot(a), r.dot(a.cross(up)));
            if y.abs() > 0.02 {
                continue;
            }
            let (outer, inner) = (soft(0.1, 0.6, n.dot(up)), soft(-0.15, 0.35, -n.dot(up)));
            let near = exp(-(y / 0.0062) * (y / 0.0062)) * outer;
            d.melanin += 0.10 * near;
            d.blood += 0.13 * near;
            let wide = x / if f.thumb { 0.009 } else { 0.0075 };
            let wide = exp(-wide * wide);
            // Beside a thumb's joint lies the palm.
            let front = 1.0 - soft(1.0, 1.6, x.abs() / f.half);
            for (o, h) in [
                (-0.0036, 0.5),
                (-0.0018, 0.8),
                (0.0, 1.0),
                (0.0019, 0.75),
                (0.0038, 0.45),
            ] {
                let bow = 1.2e-3 * uneven(17 + k as u32, p + DVec3::splat(o * 40.0), 260.0) * 0.5;
                let g = line(y - o - bow + 28.0 * o * x.abs(), 3.4e-4, texel) * outer * h * wide;
                d.crease(g, 7e-5 * deep, 0.10, 0.10 * deep);
            }
            for (o, h) in [(-8e-4, 1.0), (1.1e-3, 0.6)] {
                let bow = 3e-4 * sin(x * 300.0 * self.side + k as f64);
                let g = line(y - o - bow, 3.3e-4, texel) * inner * h * front;
                d.crease(g, 1.2e-4 * deep, 0.28, 0.10 * deep);
            }
        }
    }
}

fn nearest(bones: &[([DVec3; 4], [DVec3; 4])], p: DVec3) -> usize {
    let by = |k: &usize| {
        bones[*k]
            .0
            .windows(2)
            .map(|e| off(p, e[0], e[1]))
            .fold(f64::MAX, f64::min)
    };
    (0..bones.len())
        .min_by(|a, b| by(a).total_cmp(&by(b)))
        .unwrap_or(0)
}

/// From the nearest point of the line through `a` and `b` to `p`.
fn off_line(p: DVec3, a: DVec3, b: DVec3) -> DVec3 {
    let e = (b - a).normalize();
    p - a - e * (p - a).dot(e)
}

/// How long `v` is, `up` left out.
fn across_only(v: DVec3, up: DVec3) -> f64 {
    (v - up * v.dot(up)).length()
}

/// Paints the body to match a head whose neck is `neck`, linear colour.
pub(super) fn body(m: &Model, s: &Skin, neck: DVec3, rng: &Rng) -> Maps {
    let side = s.texels as usize;
    let faces: Vec<[u32; 3]> = m.body_faces().collect();
    let corners: Vec<DVec2> = m
        .body_uvs
        .iter()
        .map(|[u, v]| DVec2::new(f64::from(*u), 1.0 - f64::from(*v)) * side as f64)
        .collect();
    let own: Vec<[u32; 3]> = (0..faces.len() as u32)
        .map(|k| [3 * k, 3 * k + 1, 3 * k + 2])
        .collect();
    let drawn = raster::draw(&own, side, side, |i| corners[i as usize].extend(0.0)).face;
    let normals = vertex_normals(&m.template, m.triangles.as_flattened());
    let mut lines = rng.fork("palms");
    let hands = [("left", 1.0), ("right", -1.0)].map(|(n, side)| Hand::new(m, n, side, &mut lines));
    let groups = ["left_hand", "right_hand"].map(|n| m.groups.mask(n));
    let whose: Vec<Option<usize>> = faces
        .iter()
        .map(|t| {
            (0..2).find(|&h| {
                t.iter()
                    .all(|&i| m.groups.bits[i as usize] & groups[h] != 0)
            })
        })
        .collect();
    let joints: Vec<(DVec3, DVec3, f64)> = [("left", 1.0), ("right", -1.0)]
        .iter()
        .flat_map(|(n, side)| {
            [("elbow", 0.036), ("knee", 0.052)].map(|(j, wide)| {
                let name = format!("{n}_{j}");
                (
                    m.joint_template[m.joint(&name)],
                    back(m, &name, *side),
                    wide,
                )
            })
        })
        .collect();
    let mut r = rng.fork("body moles");
    let moles: Vec<(DVec3, f64, f64)> = (0..s.moles)
        .map(|_| {
            let t = faces[(r.next_f64() * faces.len() as f64) as usize % faces.len()];
            let at = m.template[t[0] as usize];
            (at, r.range(0.0011, 0.0024), r.range(0.6, 1.1))
        })
        .collect();
    let [broad, patchy, fine, pores, veins] = [
        "body broad",
        "body patchy",
        "body fine",
        "body pores",
        "veins",
    ]
    .map(|l| rng.fork(l).seed());
    let (tone, age) = (s.tone, s.age);
    let base = Vec3::from_array(neck.to_array().map(|x| -ln(x.max(1e-4)) as f32));
    // What melanin takes from the deepest skin that it leaves the palest.
    let deeper = Vec3::from_array(std::array::from_fn(|i| (ln(PALE[i]) - ln(DEEP[i])) as f32));
    let encode = Encode::new();

    let plain = neck.to_array().map(|x| encode.srgb(x as f32));
    let mut maps = Maps {
        colour: [plain[0], plain[1], plain[2], 255].repeat(side * side),
        normal: [128, 128, 255, 255].repeat(side * side),
        finish: [255, 133, 0, 255].repeat(side * side),
    };
    let mut height = vec![0.0f32; side * side];
    // Metres a texel spans in each face.
    let span: Vec<f64> = (faces.iter().zip(&own))
        .map(|(t, c)| {
            let [a, b, d] = t.map(|i| m.template[i as usize]);
            let [u, v, w] = c.map(|i| corners[i as usize]);
            ((b - a).cross(d - a).length() / (v - u).perp_dot(w - u).abs().max(1e-9)).sqrt()
        })
        .collect();
    for (i, &k) in drawn.iter().enumerate() {
        if k == NONE {
            continue;
        }
        let k = k as usize;
        let at = DVec2::new((i % side) as f64 + 0.5, (i / side) as f64 + 0.5);
        let [a, b, c] = own[k].map(|i| corners[i as usize]);
        let area = (b - a).perp_dot(c - a);
        let u = (b - at).perp_dot(c - at) / area;
        let v = (c - at).perp_dot(a - at) / area;
        let mix = |of: &[DVec3]| {
            let [a, b, c] = faces[k].map(|i| of[i as usize]);
            a * u + b * v + c * (1.0 - u - v)
        };
        let (p, n) = (mix(&m.template), mix(&normals).normalize_or_zero());
        let wide = uneven(broad, p, 22.0);
        let patch = uneven(patchy, p, 75.0);
        let mut d = Dab {
            melanin: (0.035 + 0.05 * age) * wide + (0.02 + 0.03 * age) * patch,
            blood: 0.02 * wide + (0.018 + 0.02 * age) * uneven(fine, p, 270.0),
            relief: 1.0e-5 * uneven(pores, p, 1400.0) + 0.7e-5 * uneven(pores, p, 2600.0),
            rough: 0.52 + 0.05 * (age - 0.3),
            ..Dab::default()
        };
        for (joint, out, near) in &joints {
            let d2 = p.distance_squared(*joint) / (near * near);
            if d2 < 9.0 {
                let w = exp(-d2 * d2 * 0.25) * soft(0.1, 0.75, n.dot(*out));
                d.melanin += 0.09 * w;
                d.blood += 0.11 * w;
                d.rough += 0.05 * w;
                d.relief += 5e-5 * w * uneven(fine, p * DVec3::new(0.35, 1.0, 0.35), 420.0);
            }
        }
        if p.y < 0.06 {
            let sole = soft(0.35, 0.8, -n.y);
            d.pale = d.pale.max(sole);
            d.blood += 0.10 * sole + 0.05 * soft(0.09, 0.13, p.z);
        }
        if let Some(h) = whose[k] {
            hands[h].paint(p, n, span[k], s, &mut d);
            // Veins run up the hand, joining now and then.
            let hand = &hands[h];
            let up = (p - hand.wrist).dot(hand.along);
            let vein = uneven(veins, p - hand.along * (0.75 * up), 62.0) / 0.13;
            let vein = exp(-vein * vein)
                * soft(0.4, 0.8, n.dot(hand.back))
                * soft(-0.007, 0.022, up)
                * (1.0 - soft(0.07, 0.10, up));
            d.relief += (0.5e-4 + 1.5e-4 * age) * vein;
            d.blood -= 0.05 * vein;
            d.shade += 0.02 * vein;
        }
        // None on a palm, a sole or a nail.
        for (mole, radius, ink) in &moles {
            let d2 = p.distance_squared(*mole);
            if d2 < 4.0 * radius * radius {
                d.melanin += ink * (1.0 - d.pale) * (1.0 - soft(0.6, 1.15, d2.sqrt() / radius));
            }
        }
        let lost = base - deeper * (0.55 * tone * d.pale) as f32
            + MELANIN * (d.melanin * (1.0 + 0.35 * tone)) as f32
            + BLOOD * (d.blood * (1.0 - 0.45 * tone)) as f32
            + SHADE * d.shade as f32;
        let rgb = lost
            .to_array()
            .map(|q| encode.srgb(exp(-f64::from(q)) as f32));
        maps.colour[4 * i..][..3].copy_from_slice(&rgb);
        maps.finish[4 * i + 1] = byte(d.rough.clamp(0.25, 0.85) as f32);
        height[i] = d.relief as f32;
    }
    for (i, &k) in drawn.iter().enumerate() {
        if k == NONE {
            continue;
        }
        let (x, y) = (i % side, i / side);
        let at = |j: usize| {
            if drawn[j] == NONE {
                height[i]
            } else {
                height[j]
            }
        };
        let across = at(y * side + (x + 1).min(side - 1)) - at(y * side + x.saturating_sub(1));
        let down = at((y + 1).min(side - 1) * side + x) - at(y.saturating_sub(1) * side + x);
        let per = (0.5 / span[k as usize]) as f32;
        let v = (Vec3::new(-across * per, down * per, 1.0).normalize() * 0.5 + 0.5).to_array();
        maps.normal[4 * i..][..3].copy_from_slice(&v.map(byte));
    }
    spread(&mut maps, drawn, side);
    maps
}

/// Runs the maps on past their islands, a texel at a time.
fn spread(maps: &mut Maps, mut drawn: Vec<u32>, side: usize) {
    for _ in 0..MARGIN {
        let next: Vec<(usize, usize)> = (0..side * side)
            .filter(|&i| drawn[i] == NONE)
            .filter_map(|i| {
                let (x, y) = (i % side, i / side);
                [
                    (x > 0).then(|| i - 1),
                    (x + 1 < side).then(|| i + 1),
                    (y > 0).then(|| i - side),
                    (y + 1 < side).then(|| i + side),
                ]
                .into_iter()
                .flatten()
                .find(|&j| drawn[j] != NONE)
                .map(|j| (i, j))
            })
            .collect();
        for (i, j) in next {
            drawn[i] = drawn[j];
            for map in [&mut maps.colour, &mut maps.normal, &mut maps.finish] {
                map.copy_within(4 * j..4 * j + 4, 4 * i);
            }
        }
    }
}
