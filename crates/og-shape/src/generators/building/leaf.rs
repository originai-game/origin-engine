//! What a door leaf is made of: upright boards with a groove between each two
//! outside, held by ledges across its inner side, and its ironwork (`iron`), strap
//! hinges and a pull. Boards and ledges stay within the leaf's own box, which
//! is all that collides; the ironwork stands a hand's breadth out of it.

use glam::{DVec2, DVec3};
use og_core::form::Form;

use super::acc::Acc;
use super::trim::DRAWN;
use crate::generators::Mesh;

/// How a leaf is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafMake {
    /// A board's width, about; 0: one smooth slab.
    pub board: f64,
    /// Level planks across its inner side.
    pub ledges: u32,
    /// Strap hinges outside and a pull on both sides.
    pub iron: bool,
}

impl Default for LeafMake {
    fn default() -> LeafMake {
        LeafMake {
            board: 0.16,
            ledges: 3,
            iron: true,
        }
    }
}

/// How far a groove's sides fall back, the ledges' edges too.
const GROOVE: f64 = 0.006;
/// The ledges' share of the leaf's thickness, and their height.
const LEDGE: [f64; 2] = [0.4, 0.14];
/// How thick strap iron is.
const STRAP: f64 = 0.005;

/// A solid of convex `outline` (across `x` and `y` from `from`), `long` metres
/// along `z`: its uvs run round it and along it, from `at`. The sides
/// `hidden` says are left out.
#[allow(clippy::too_many_arguments)]
fn prism(
    acc: &mut Acc,
    label: &str,
    outline: &[DVec2],
    from: DVec3,
    [x, y, z]: [DVec3; 3],
    long: f64,
    at: DVec2,
    hidden: &dyn Fn(DVec2, DVec2) -> bool,
) {
    let n = outline.len();
    let middle = outline.iter().sum::<DVec2>() / n as f64;
    let p = |q: DVec2, l: f64| from + x * q.x + y * q.y + z * l;
    let mut round = 0.0;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let side = b - a;
        let first = round;
        round += side.length();
        if hidden(a, b) {
            continue;
        }
        let mut out = side.perp().normalize();
        if out.dot(a - middle) < 0.0 {
            out = -out;
        }
        let (e, o) = (side.normalize(), p(a, 0.0));
        let e = x * e.x + y * e.y;
        acc.poly(
            label,
            &[p(a, 0.0), p(b, 0.0), p(b, long), p(a, long)],
            &[],
            x * out.x + y * out.y,
            &|q| at + DVec2::new(first + (q - o).dot(e), (q - o).dot(z)),
            DRAWN,
        );
    }
    for (l, out) in [(0.0, -z), (long, z)] {
        let cap: Vec<DVec3> = outline.iter().map(|q| p(*q, l)).collect();
        let uv = |q: DVec3| at + DVec2::new((q - from).dot(x), (q - from).dot(y));
        acc.poly(label, &cap, &[], out, &uv, DRAWN);
    }
}

/// A rectangle from `lo` to `hi`, its corners cut by `cut`.
fn cut(lo: DVec2, hi: DVec2, cut: f64) -> [DVec2; 8] {
    let c = cut.min((hi - lo).min_element() * 0.3);
    [
        [lo.x + c, lo.y],
        [hi.x - c, lo.y],
        [hi.x, lo.y + c],
        [hi.x, hi.y - c],
        [hi.x - c, hi.y],
        [lo.x + c, hi.y],
        [lo.x, hi.y - c],
        [lo.x, lo.y + c],
    ]
    .map(DVec2::from_array)
}

/// The leaf `size` wide, high and thick in its own frame (its hinge's foot at
/// the origin, +x across the opening, +z out of the wall): its boards and
/// ledges, and its ironwork. A style's `form` has fewer, broader boards and
/// deeper grooves between them.
pub(super) fn leaf(make: &LeafMake, size: DVec3, form: Form) -> (Mesh, Mesh) {
    let [x, y, z] = [DVec3::X, DVec3::Y, DVec3::Z];
    let shown = |_: DVec2, _: DVec2| false;
    let (front, inner) = (size.z / 2.0, -size.z / 2.0);
    // The boards' own inner face; the ledges fill the rest.
    let back = match make.ledges {
        0 => inner,
        _ => inner + size.z * LEDGE[0],
    };
    let mut acc = Acc::default();
    let (boards, groove) = match make.board > 0.0 {
        true => {
            let life = (size.x / make.board).round().max(1.0) as u32;
            // No deeper than the boards.
            let deep = form.push(GROOVE, 0.05).min((front - back) * 0.6);
            (form.count(life, 3), deep.max(GROOVE))
        }
        false => (1, 0.0),
    };
    let wide = size.x / f64::from(boards);
    for k in 0..boards {
        let [from, to] = [k, k + 1].map(|k| wide * f64::from(k));
        // Its outer corners fall back where it meets the next one. Its inner
        // ones do not: a groove there faces the sun through a board thinner
        // than a shadow can tell. Nor do the leaf's own edges, which shut
        // against the frame.
        let [l, r] = [k > 0, k + 1 < boards].map(|meets| if meets { groove } else { 0.0 });
        let mut outline = [
            [from, back],
            [to, back],
            [to, front - r],
            [to - r, front],
            [from + l, front],
            [from, front - l],
        ]
        .map(DVec2::from_array)
        .to_vec();
        outline.dedup();
        // Where one meets the next there is nothing to see.
        let hidden = |a: DVec2, b: DVec2| {
            (a.x == from && b.x == from && k > 0) || (a.x == to && b.x == to && k + 1 < boards)
        };
        prism(
            &mut acc,
            "leaf",
            &outline,
            DVec3::ZERO,
            [x, z, y],
            size.y,
            // No two of one stretch of grain.
            DVec2::new(0.37, 0.61) * f64::from(k),
            &hidden,
        );
    }
    let ledge = |k: u32| {
        let share = match make.ledges {
            1 => 0.5,
            n => 0.12 + 0.76 * f64::from(k) / f64::from(n - 1),
        };
        size.y * share
    };
    let tall = LEDGE[1].min(size.y / f64::from(make.ledges.max(1)) * 0.5);
    for k in 0..make.ledges {
        let middle = ledge(k);
        let [lo, hi] = [middle - tall / 2.0, middle + tall / 2.0];
        let edge = size.x * 0.04;
        prism(
            &mut acc,
            "leaf",
            &[
                [lo + GROOVE, inner],
                [hi - GROOVE, inner],
                [hi, inner + GROOVE],
                [hi, back],
                [lo, back],
                [lo, inner + GROOVE],
            ]
            .map(DVec2::from_array),
            x * edge,
            [y, z, x],
            size.x - 2.0 * edge,
            DVec2::new(0.23, 0.47) * f64::from(k + 1),
            // Against the boards.
            &|a, b| a.y == back && b.y == back,
        );
    }
    if !make.iron || size.x < 0.4 || size.y < 1.0 {
        return (
            acc.parts.remove("leaf").unwrap_or_default(),
            Mesh::default(),
        );
    }
    let round = |r: f64| {
        const H: f64 = std::f64::consts::FRAC_1_SQRT_2;
        [
            [1.0, 0.0],
            [H, H],
            [0.0, 1.0],
            [-H, H],
            [-1.0, 0.0],
            [-H, -H],
            [0.0, -1.0],
            [H, -H],
        ]
        .map(|q| DVec2::from_array(q) * r)
    };
    let mut iron = |outline: &[DVec2], from: DVec3, axes: [DVec3; 3], long: f64| {
        prism(
            &mut acc,
            "iron",
            outline,
            from,
            axes,
            long,
            DVec2::ZERO,
            &shown,
        );
    };
    for share in [0.12, 0.88] {
        let foot = DVec3::new(0.0, size.y * share, front);
        let reach = size.x * 0.62;
        let strap = [
            [0.0, -0.024],
            [reach - 0.05, -0.015],
            [reach, 0.0],
            [reach - 0.05, 0.015],
            [0.0, 0.024],
        ]
        .map(DVec2::from_array);
        iron(&strap, foot, [x, y, z], STRAP);
        for nail in [0.12, 0.45, 0.8] {
            let at = foot + x * (reach * nail) + z * STRAP;
            iron(&round(0.008), at, [x, y, z], 0.004);
        }
        iron(
            &round(0.011),
            foot + DVec3::new(0.0, -0.045, STRAP),
            [x, z, y],
            0.09,
        );
    }
    // The pull, on the middle ledge inside where there is one.
    let across = size.x - 0.075;
    let on = match make.ledges % 2 {
        0 => back,
        _ => inner,
    };
    for (face, out) in [(front, z), (on, -z)] {
        let at = DVec3::new(across, size.y * 0.5, face);
        let plate = cut(DVec2::new(-0.022, -0.06), DVec2::new(0.022, 0.06), 0.012);
        iron(&plate, at, [x, y, out], 0.004);
        for end in [-0.045, 0.045] {
            iron(&round(0.006), at + y * end, [x, y, out], 0.036);
        }
        iron(
            &round(0.0075),
            at + out * 0.036 - y * 0.055,
            [x, out, y],
            0.11,
        );
    }
    let mut take = |label: &str| acc.parts.remove(label).unwrap_or_default();
    (take("leaf"), take("iron"))
}
