//! A rock worn round: each block [`super::rock`] cuts keeps its planes flat
//! and has its edges rolled over, so broad faces meet in soft shoulders. It
//! is the convex solid of the planes drawn in by the shoulder's radius, with
//! a ball of that radius run over it: a face moved out, a strip along each
//! edge, a fan over each corner. So it takes few triangles, and its normals
//! turn in the shoulders alone. Each plane is painted in a tone of its own,
//! lighter the more it looks up, the shoulders lighter still, and all of it
//! darker towards the ground.

use std::collections::BTreeMap;

use glam::DVec3;
use og_core::form::Form;
use og_core::hash::{pcg, unit24};

use crate::boolean::fracture::{self, BOUNDS, Plane, box_uv};
use crate::generators::Mesh;

/// How light the paint is where the rock looks straight up, over its darkest
/// underside, and how much lighter than that a shoulder is where two planes
/// meet square.
const TOP: f64 = 0.88;
const UNDER: f64 = 0.46;
const WORN: f64 = 0.12;
/// How far a plane's own tone goes either way.
const OWN: f64 = 0.12;
/// How much of its light the rock keeps at its foot.
const FOOT: f64 = 0.72;

/// A point of the rock: where it is, its normal, and its paint.
type Point = (DVec3, DVec3, f64);

/// The rock within `planes`, less each of `notches` (what lies past both of
/// its planes, each higher and further in than the last), `half` its half
/// sizes, its bedding facing `up`; laid on its bed. `None` when nothing is
/// left of it.
pub(super) fn worn(
    planes: &[Plane],
    notches: &[[Plane; 2]],
    (half, up): (DVec3, DVec3),
    form: Form,
) -> Option<Mesh> {
    let soft = half.min_element() * 0.45 * form.roundness;
    let turned = |p: &Plane| Plane {
        normal: -p.normal,
        d: -p.d,
        tag: BOUNDS,
    };
    // The step under each notch is a block, and what stands over them all
    // the last, each let into the one below it.
    let mut out = Mesh::default();
    for k in 0..=notches.len() {
        let mut block = planes.to_vec();
        if let Some([bed, _]) = notches.get(k) {
            block.push(turned(bed));
        }
        if let Some([bed, joint]) = k.checked_sub(1).map(|k| &notches[k]) {
            block.push(turned(joint));
            block.push(Plane {
                d: bed.d + 2.0 * soft,
                ..*bed
            });
        }
        roll(&mut out, &block, half, soft, up);
    }
    super::rest(&mut out, up);
    (!out.indices.is_empty()).then_some(out)
}

/// Adds the solid within `planes`, its edges rolled over by `soft`, to `out`.
fn roll(out: &mut Mesh, planes: &[Plane], half: DVec3, soft: f64, up: DVec3) {
    let inner: Vec<Plane> = (planes.iter())
        .map(|p| Plane {
            d: p.d - soft,
            ..*p
        })
        .collect();
    let Some(core) = fracture::convex(&inner, -half * 3.0, half * 3.0, 1.0) else {
        return;
    };
    // Its faces: each a normal and a ring of corners.
    let mut faces: Vec<(DVec3, Vec<[u32; 3]>)> = Vec::new();
    let mut first = None;
    for t in core.indices.as_chunks::<3>().0 {
        let at = |i: u32| core.positions[i as usize].map(f32::to_bits);
        if first != Some(t[0]) {
            first = Some(t[0]);
            let normal = DVec3::from(core.normals[t[0] as usize].map(f64::from));
            faces.push((normal.normalize(), vec![at(t[0]), at(t[1])]));
        }
        faces.last_mut().expect("just pushed").1.push(at(t[2]));
    }
    let edges = |ring: &[[u32; 3]]| -> Vec<[[u32; 3]; 2]> {
        let next = ring.iter().cycle().skip(1);
        ring.iter().zip(next).map(|(a, b)| [*a, *b]).collect()
    };
    let (mut beside, mut round) = (BTreeMap::new(), BTreeMap::new());
    for (n, ring) in &faces {
        for [a, b] in edges(ring) {
            beside.insert([a, b], *n);
            let (sum, count) = round.entry(a).or_insert((DVec3::ZERO, 0.0));
            (*sum, *count) = (*sum + *n, *count + 1.0);
        }
    }
    let tall = (up * half).length();
    let light = |n: DVec3| UNDER + (TOP - UNDER) * (0.5 + 0.5 * n.dot(up));
    let point = |corner: [u32; 3], n: DVec3, tone: f64| -> Point {
        let corner = DVec3::from(corner.map(f32::from_bits).map(f64::from));
        (corner + n * soft, n, tone)
    };
    for (n, ring) in &faces {
        let own = (n.as_vec3().to_array().iter()).fold(0, |h, x| pcg(h ^ x.to_bits()));
        let tone = light(*n) + OWN * (2.0 * f64::from(unit24(own)) - 1.0);
        let base = out.positions.len() as u32;
        let mut add = |(at, normal, tone): Point| {
            out.positions.push(at.as_vec3().to_array());
            out.normals.push(normal.as_vec3().to_array());
            out.uvs.push(box_uv(at, *n, 1.0));
            let high = (0.5 + 0.5 * at.dot(up) / tall).clamp(0.0, 1.0);
            let tone = tone * (FOOT + (1.0 - FOOT) * high);
            // A darker tone is a cooler one.
            let blue = tone + 0.14 * (1.0 - tone);
            let paint = [tone, tone, blue].map(|c| c.min(1.0) as f32);
            out.colors.push([paint[0], paint[1], paint[2], 1.0]);
            out.positions.len() as u32 - 1
        };
        for &corner in ring {
            add(point(corner, *n, tone));
        }
        // `over` the shoulder between planes that turn by `turn`, 1 a right angle.
        let worn = |corner, over: DVec3, turn: f64| {
            point(corner, over, light(over) + WORN * turn.min(1.0))
        };
        let mut skirt = Vec::new();
        for (k, [a, b]) in edges(ring).into_iter().enumerate() {
            let other = beside.get(&[b, a]).copied().unwrap_or(*n);
            let over = (*n + other).normalize();
            let turn = 1.0 - n.dot(other);
            let (fa, fb) = (base + k as u32, base + ((k + 1) % ring.len()) as u32);
            let (ma, mb) = (add(worn(a, over, turn)), add(worn(b, over, turn)));
            let [ca, cb] = [a, b].map(|corner| {
                let (sum, count): (DVec3, f64) = round[&corner];
                let turn = 2.0 * (1.0 - sum.length() / count);
                add(worn(corner, sum.normalize(), turn))
            });
            skirt.extend([fa, ma, mb, fa, mb, fb, fb, mb, cb, ma, fa, ca]);
        }
        for k in 1..ring.len() as u32 - 1 {
            out.indices.extend([base, base + k, base + k + 1]);
        }
        out.indices.extend(skirt);
    }
}
