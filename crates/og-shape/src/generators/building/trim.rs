//! A facade's articulation, every size the game's: an opening's frame,
//! glazing bars, glass or door leaf, sill, lintel and canopy; courses
//! (a plinth, string courses, a cornice) running round a storey; quoins
//! stacked at its convex corners.

use glam::{DVec2, DVec3};

use super::acc::{Acc, SOLID, Use, at, dir};
use crate::generators::grammar::face;

/// Drawn and not collided: door leaves and stair trim.
pub(super) const DRAWN: Use = Use {
    solid: false,
    walk: false,
};

/// A door leaf a dressing made: its mesh in its own frame (the hinge's
/// foot at the origin, +x across the opening, +y up, +z out of the wall)
/// and where that frame stands in the building's.
pub(super) struct LeafShape {
    pub hinge: DVec3,
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub mesh: crate::generators::Mesh,
}

/// A projecting block over an opening or under it.
#[derive(Clone, Debug, PartialEq)]
pub struct Trim {
    /// Its thickness, up the wall.
    pub height: f64,
    /// Metres it stands out of the wall's outer face.
    pub projection: f64,
    /// Metres it reaches past the opening on each side.
    pub overhang: f64,
}

/// What fills an opening inside its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// Nothing: an open arch or a doorway.
    None,
    /// A pane (`glass`), solid.
    Glass,
    /// A door leaf (`leaf`), drawn but not collided: the game opens it.
    Leaf,
}

/// An opening's dressing, inside and round its hole.
#[derive(Clone, Debug, PartialEq)]
pub struct Dressing {
    /// The frame's width across its face (0: none).
    pub frame: f64,
    /// The frame's depth into the wall.
    pub frame_depth: f64,
    /// Metres the frame sits in from the wall's outer face.
    pub inset: f64,
    pub fill: Fill,
    /// Glazing bars: vertical, then horizontal.
    pub bars: [u32; 2],
    /// A glazing bar's width.
    pub bar: f64,
    pub sill: Option<Trim>,
    pub lintel: Option<Trim>,
    /// Over the lintel (or the head without one), standing out `projection`.
    pub canopy: Option<Trim>,
}

/// A band round a storey's walls.
#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub label: String,
    /// The first and last storey, from 0.
    pub from: u32,
    pub to: u32,
    /// Its bottom above the storey's floor.
    pub bottom: f64,
    pub height: f64,
    pub projection: f64,
}

/// Blocks stacked at a storey's convex corners, alternately long and short
/// along each side (`quoin`).
#[derive(Clone, Debug, PartialEq)]
pub struct Quoins {
    pub long: f64,
    pub short: f64,
    pub height: f64,
    /// Metres between two blocks, up the corner.
    pub gap: f64,
    pub projection: f64,
}

/// A box in a wall's frame: from plan point `a`, `s` along `e`, `d` out of
/// the wall along `out`, `y` up.
#[allow(clippy::too_many_arguments)]
pub(super) fn block(
    acc: &mut Acc,
    label: &str,
    a: DVec2,
    e: DVec2,
    out: DVec2,
    s: [f64; 2],
    d: [f64; 2],
    y: [f64; 2],
    how: Use,
) {
    pitched_block(acc, label, a, e, out, s, d, y, 0.0, how);
}

/// Like `block`, rising `pitch` metres per metre along `e`, with plumb ends.
#[allow(clippy::too_many_arguments)]
pub(super) fn pitched_block(
    acc: &mut Acc,
    label: &str,
    a: DVec2,
    e: DVec2,
    out: DVec2,
    s: [f64; 2],
    d: [f64; 2],
    y: [f64; 2],
    pitch: f64,
    how: Use,
) {
    if s[1] - s[0] <= 1e-9 || d[1] - d[0] <= 1e-9 || y[1] - y[0] <= 1e-9 {
        return;
    }
    let (e3, o3) = (dir(e), dir(out));
    let up = (DVec3::Y - e3 * pitch).normalize();
    let p =
        |si: usize, di: usize, yi: usize| at(a + e * s[si] + out * d[di], y[yi] + pitch * s[si]);
    let datum = acc.datum;
    let along = move |q: DVec3| DVec2::new((q - at(a, 0.0)).dot(e3), q.y - datum);
    let across = move |q: DVec3| DVec2::new((q - at(a, 0.0)).dot(o3), q.y - datum);
    let level = |q: DVec3| DVec2::new(q.x, q.z);
    let quad = |c: [(usize, usize, usize); 4]| c.map(|(i, j, k)| p(i, j, k));
    acc.poly(
        label,
        &quad([(0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)]),
        &[],
        o3,
        &along,
        how,
    );
    acc.poly(
        label,
        &quad([(0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)]),
        &[],
        -o3,
        &along,
        how,
    );
    acc.poly(
        label,
        &quad([(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)]),
        &[],
        e3,
        &across,
        how,
    );
    acc.poly(
        label,
        &quad([(0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)]),
        &[],
        -e3,
        &across,
        how,
    );
    acc.poly(
        label,
        &quad([(0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]),
        &[],
        up,
        &level,
        how,
    );
    acc.poly(
        label,
        &quad([(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]),
        &[],
        -up,
        &level,
        how,
    );
}

/// An opening's dressing in a wall from plan point `a` along `e` (its
/// outer face, the wall `wall` thick behind it), round hole `h` (`[s0, s1,
/// y0, y1]`); `door` when its sill is at the floor.
#[allow(clippy::too_many_arguments)]
pub(super) fn dress(
    acc: &mut Acc,
    a: DVec2,
    e: DVec2,
    wall: f64,
    h: [f64; 4],
    door: bool,
    o: &Dressing,
) -> Result<Option<LeafShape>, String> {
    let out = -e.perp();
    let [s0, s1, y0, y1] = h;
    let fw = o.frame;
    if fw * 2.0 >= (s1 - s0).min(y1 - y0) {
        return Err(format!(
            "a frame {fw} m wide leaves no light in an opening {:.3} × {:.3} m",
            s1 - s0,
            y1 - y0
        ));
    }
    let inset = o.inset.clamp(0.0, wall);
    let fd = o.frame_depth.clamp(0.0, wall - inset);
    let depth = [-(inset + fd.max(1e-3)), -inset];
    let bottom = if door { y0 } else { y0 + fw };
    if fw > 0.0 && fd > 0.0 {
        block(
            acc,
            "frame",
            a,
            e,
            out,
            [s0, s0 + fw],
            depth,
            [y0, y1],
            SOLID,
        );
        block(
            acc,
            "frame",
            a,
            e,
            out,
            [s1 - fw, s1],
            depth,
            [y0, y1],
            SOLID,
        );
        block(
            acc,
            "frame",
            a,
            e,
            out,
            [s0 + fw, s1 - fw],
            depth,
            [y1 - fw, y1],
            SOLID,
        );
        if !door {
            block(
                acc,
                "frame",
                a,
                e,
                out,
                [s0 + fw, s1 - fw],
                depth,
                [y0, y0 + fw],
                SOLID,
            );
        }
    }
    let (l0, l1, b0, b1) = (s0 + fw, s1 - fw, bottom, y1 - fw);
    let mid = -(inset + fd / 2.0);
    let mut leaf = None;
    match o.fill {
        Fill::None => {}
        Fill::Glass => {
            // One pane, facing out: its material is seen from both sides
            // (double-sided), so a second face on the same plane would
            // only fight it for depth and shadow itself.
            let p = |s: f64, y: f64| at(a + e * s + out * mid, y);
            let q = [p(l0, b0), p(l1, b0), p(l1, b1), p(l0, b1)];
            let uv = |x: DVec3| DVec2::new((x - q[0]).dot(dir(e)), x.y - b0);
            acc.poly("glass", &q, &[], dir(out), &uv, SOLID);
        }
        Fill::Leaf => {
            // Its own mesh in its own frame (its hinge's foot at the
            // origin, +x across the opening, +z out of the wall), so the
            // door is an entity the game swings.
            let thick = (fd * 0.5).max(0.02);
            let mut own = Acc::default();
            block(
                &mut own,
                "leaf",
                DVec2::ZERO,
                DVec2::X,
                -DVec2::X.perp(),
                [0.0, l1 - l0],
                [-thick / 2.0, thick / 2.0],
                [0.0, b1 - b0],
                DRAWN,
            );
            leaf = Some(LeafShape {
                hinge: at(a + e * l0 + out * mid, b0),
                width: l1 - l0,
                height: b1 - b0,
                thickness: thick,
                mesh: own.parts.remove("leaf").unwrap_or_default(),
            });
        }
    }
    if o.bar > 0.0 && (o.bars[0] > 0 || o.bars[1] > 0) {
        let bd = [mid - fd.max(0.02) / 4.0, mid + fd.max(0.02) / 4.0];
        let hb = o.bar / 2.0;
        for k in 1..=o.bars[0] {
            let s = l0 + (l1 - l0) * f64::from(k) / f64::from(o.bars[0] + 1);
            block(
                acc,
                "frame",
                a,
                e,
                out,
                [s - hb, s + hb],
                bd,
                [b0, b1],
                SOLID,
            );
        }
        for k in 1..=o.bars[1] {
            let y = b0 + (b1 - b0) * f64::from(k) / f64::from(o.bars[1] + 1);
            block(
                acc,
                "frame",
                a,
                e,
                out,
                [l0, l1],
                bd,
                [y - hb, y + hb],
                SOLID,
            );
        }
    }
    if let Some(t) = &o.sill
        && !door
    {
        block(
            acc,
            "sill",
            a,
            e,
            out,
            [s0 - t.overhang, s1 + t.overhang],
            [-inset, t.projection.max(1e-3)],
            [y0 - t.height, y0],
            SOLID,
        );
    }
    let mut head = y1;
    if let Some(t) = &o.lintel {
        block(
            acc,
            "lintel",
            a,
            e,
            out,
            [s0 - t.overhang, s1 + t.overhang],
            [0.0, t.projection.max(1e-3)],
            [y1, y1 + t.height],
            SOLID,
        );
        head += t.height;
    }
    if let Some(t) = &o.canopy {
        block(
            acc,
            "canopy",
            a,
            e,
            out,
            [s0 - t.overhang, s1 + t.overhang],
            [0.0, t.projection],
            [head, head + t.height],
            SOLID,
        );
    }
    Ok(leaf)
}

/// A course round `outer` (counter-clockwise in plan) from `y0` to `y1`,
/// `p` out of the walls, cut where `holes[i]` (each wall's openings, as
/// `[s0, s1, y0, y1]` from its start) cross it.
pub(super) fn course(
    acc: &mut Acc,
    label: &str,
    outer: &[DVec2],
    y: [f64; 2],
    p: f64,
    holes: &[Vec<[f64; 4]>],
) -> Result<(), String> {
    if p <= 0.0 || y[1] <= y[0] {
        return Ok(());
    }
    let po = face::offset(outer, -p)
        .ok_or_else(|| format!("a {label} standing {p} m out turns the walls inside out"))?;
    let n = outer.len();
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let len = a.distance(b);
        let e = (b - a) / len;
        let out = -e.perp();
        // Where it is cut along this wall, merged.
        let mut cuts: Vec<(f64, f64)> = holes[i]
            .iter()
            .filter(|h| h[2] < y[1] && h[3] > y[0])
            .map(|h| (h[0], h[1]))
            .collect();
        cuts.sort_by(|x, z| x.0.total_cmp(&z.0));
        let mut runs: Vec<(f64, f64)> = Vec::new();
        let mut from = 0.0;
        for (c0, c1) in cuts {
            if c0 > from {
                runs.push((from, c0));
            }
            from = from.max(c1);
        }
        if len > from {
            runs.push((from, len));
        }
        // A run's outer end: the mitre at a corner, square at a cut.
        let (pa, pb) = (po[i], po[(i + 1) % n]);
        let outer_at = |s: f64| -> DVec2 {
            if s <= 1e-9 {
                pa
            } else if s >= len - 1e-9 {
                pb
            } else {
                a + e * s + out * p
            }
        };
        for (r0, r1) in runs {
            let (i0, i1) = (a + e * r0, a + e * r1);
            let (o0, o1) = (outer_at(r0), outer_at(r1));
            let face = [at(o0, y[0]), at(o1, y[0]), at(o1, y[1]), at(o0, y[1])];
            let datum = acc.datum;
            let uv = move |x: DVec3| DVec2::new((x - at(a, 0.0)).dot(dir(e)), x.y - datum);
            acc.poly(label, &face, &[], dir(out), &uv, SOLID);
            let level = |x: DVec3| DVec2::new(x.x, x.z);
            for (yy, n) in [(y[1], DVec3::Y), (y[0], -DVec3::Y)] {
                let ring = [at(i0, yy), at(i1, yy), at(o1, yy), at(o0, yy)];
                acc.poly(label, &ring, &[], n, &level, SOLID);
            }
            // Square ends where an opening cuts it.
            for (s, inner, outp, n) in [(r0, i0, o0, -e), (r1, i1, o1, e)] {
                if s > 1e-9 && s < len - 1e-9 {
                    let cap = [
                        at(inner, y[0]),
                        at(outp, y[0]),
                        at(outp, y[1]),
                        at(inner, y[1]),
                    ];
                    acc.poly(label, &cap, &[], dir(n), &uv, SOLID);
                }
            }
        }
    }
    Ok(())
}

/// Quoins at `outer`'s convex corners from `y0` to `y1`.
pub(super) fn quoins(acc: &mut Acc, outer: &[DVec2], y: [f64; 2], q: &Quoins) {
    let n = outer.len();
    let step = q.height + q.gap;
    if q.height <= 0.0 || q.projection <= 0.0 || step <= 0.0 {
        return;
    }
    for i in 0..n {
        let (prev, c, next) = (outer[(i + n - 1) % n], outer[i], outer[(i + 1) % n]);
        let (e0, e1) = ((c - prev).normalize(), (next - c).normalize());
        if e0.perp_dot(e1) <= 1e-9 {
            continue;
        }
        let (len0, len1) = (prev.distance(c), c.distance(next));
        let (out0, out1) = (-e0.perp(), -e1.perp());
        let mut k = 0u32;
        let mut y0 = y[0];
        while y0 + q.height <= y[1] + 1e-9 {
            let (l0, l1) = if k % 2 == 0 {
                (q.long, q.short)
            } else {
                (q.short, q.long)
            };
            let yy = [y0, y0 + q.height];
            // Along the wall after the corner, covering the corner's square.
            block(
                acc,
                "quoin",
                c,
                e1,
                out1,
                [-q.projection, l1.min(len1 / 2.0)],
                [0.0, q.projection],
                yy,
                SOLID,
            );
            // Along the wall before it, back from the corner.
            block(
                acc,
                "quoin",
                c,
                e0,
                out0,
                [-l0.min(len0 / 2.0), 0.0],
                [0.0, q.projection],
                yy,
                SOLID,
            );
            k += 1;
            y0 += step;
        }
    }
}
