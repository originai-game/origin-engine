//! A facade's articulation, every size the game's: an opening's frame,
//! glazing bars, glass or door leaf, sill, lintel and canopy; courses
//! (a plinth, string courses, a cornice) running round a storey; quoins
//! stacked at its convex corners.

use glam::{DVec2, DVec3};

use og_core::form::Form;
use og_core::rng::Rng;

use super::acc::{Acc, SOLID, Use, at, dir};
use super::leaf::LeafMake;
use crate::generators::Mesh;
use crate::generators::grammar::face;
use crate::generators::grammar::roof::on_line;

/// Drawn and not collided: door leaves and stair trim.
pub(super) const DRAWN: Use = Use {
    solid: false,
    walk: false,
};

/// A door leaf a dressing made: its meshes in its own frame (the hinge's
/// foot at the origin, +x across the opening, +y up, +z out of the wall)
/// and where that frame stands in the building's.
pub(super) struct LeafShape {
    pub hinge: DVec3,
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub mesh: Mesh,
    pub iron: Mesh,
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
    /// How a [`Fill::Leaf`] is made.
    pub leaf: LeafMake,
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

/// A box in a wall's frame: `s` along it, `d` out of it, `y` up.
pub(super) type Span = [[f64; 2]; 3];

/// A box in a wall's frame: from plan point `a`, `s` along `e`, `d` out of
/// the wall along `out`, `y` up. A style rounds its edges.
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
    stout(acc, label, [a, e, out], [s, d, y], [s, d, y], how);
}

/// A box that stops a body as `life` and is drawn as `drawn`, in the frame
/// `[a, e, out]`; as `life` where no style asks for more.
pub(super) fn stout(
    acc: &mut Acc,
    label: &str,
    [a, e, out]: [DVec2; 3],
    life: Span,
    drawn: Span,
    how: Use,
) {
    let [s, d, y] = life;
    if acc.form.is_life() {
        pitched_block(acc, Some(label), a, e, out, s, d, y, 0.0, how);
        return;
    }
    pitched_block(acc, None, a, e, out, s, d, y, 0.0, how);
    soft_block(acc, label, [a, e, out], drawn, 0.0);
}

/// A box with its edges cut back and shaded round, drawn only, rising
/// `pitch` metres per metre along `e`, with plumb ends.
pub(super) fn soft_block(
    acc: &mut Acc,
    label: &str,
    [a, e, out]: [DVec2; 3],
    span: Span,
    pitch: f64,
) {
    let thin = span.iter().map(|r| r[1] - r[0]).fold(f64::MAX, f64::min);
    if thin <= 1e-9 {
        return;
    }
    let r = (0.6 * thin).min(0.12) * acc.form.roundness;
    let axes = [dir(e), dir(out), (DVec3::Y - dir(e) * pitch).normalize()];
    let datum = acc.datum;
    // Wood's grain (a pattern's v) runs along a face's longer side.
    let wood = matches!(label, "frame" | "leaf" | "rail" | "stairs");
    let long = |k: usize| span[k][1] - span[k][0];
    // The corner `c` (0 or 1 an axis) of the face across axis `f`: in by `r`
    // along the other two.
    let point = |f: usize, c: [usize; 3]| {
        let v: [f64; 3] = std::array::from_fn(|k| {
            let inward = if c[k] == 0 { r } else { -r };
            span[k][c[k]] + if k == f { 0.0 } else { inward }
        });
        (v, at(a + e * v[0] + out * v[1], v[2] + pitch * v[0]))
    };
    let normal = |f: usize, side: usize| axes[f] * if side == 0 { -1.0 } else { 1.0 };
    let m = acc.parts.entry(label.to_string()).or_default();
    // Corners of a face, each with the face its normal is of; its uvs as the
    // face across `by` has them.
    let mut lay = |by: usize, corners: &[(usize, [usize; 3])]| {
        let first = m.positions.len() as u32;
        let mut want = DVec3::ZERO;
        let mut pts = Vec::with_capacity(corners.len());
        for &(f, c) in corners {
            let (v, p) = point(f, c);
            let n = normal(f, c[f]);
            want += n;
            pts.push(p);
            m.positions.push(p.as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
            let (g, h) = ((by + 1) % 3, (by + 2) % 3);
            let t = match by {
                _ if wood && long(g) > long(h) => [v[h], v[g]],
                _ if wood => [v[g], v[h]],
                0 => [v[1], v[2] - datum],
                1 => [v[0], v[2] - datum],
                _ => [p.x, p.z],
            };
            m.uvs.push([t[0] as f32, -t[1] as f32]);
        }
        let turned = (pts[1] - pts[0]).cross(pts[2] - pts[0]).dot(want) < 0.0;
        for k in 1..corners.len() as u32 - 1 {
            let (i, j) = if turned { (k + 1, k) } else { (k, k + 1) };
            m.indices.extend([first, first + i, first + j]);
        }
    };
    for f in 0..3 {
        let (g, h) = ((f + 1) % 3, (f + 2) % 3);
        let corner = |x: usize, y: usize, z: usize| {
            let mut c = [0; 3];
            (c[f], c[g], c[h]) = (x, y, z);
            c
        };
        for i in 0..2 {
            lay(
                f,
                &[(0, 0), (1, 0), (1, 1), (0, 1)].map(|(j, k)| (f, corner(i, j, k))),
            );
            // The edges between this face and the ones across `g`.
            for j in 0..2 {
                if r > 0.0 {
                    lay(
                        f,
                        &[(f, 0), (f, 1), (g, 1), (g, 0)].map(|(of, k)| (of, corner(i, j, k))),
                    );
                }
            }
        }
    }
    for c in (0..8).filter(|_| r > 0.0) {
        let c = [c & 1, c >> 1 & 1, c >> 2];
        lay(1, &[(0, c), (1, c), (2, c)]);
    }
}

/// Appends to `m` a timber `half` its size about `middle`, its edges cut back
/// as `form` has a building's own.
pub fn timber(m: &mut Mesh, middle: DVec3, half: DVec3, form: Form) {
    let mut acc = Acc {
        form,
        ..Acc::default()
    };
    let span = [0, 1, 2].map(|k| {
        let k = [0, 2, 1][k];
        [middle[k] - half[k], middle[k] + half[k]]
    });
    acc.parts.insert("frame".into(), std::mem::take(m));
    soft_block(
        &mut acc,
        "frame",
        [DVec2::ZERO, DVec2::X, -DVec2::Y],
        span,
        0.0,
    );
    *m = acc.parts.remove("frame").unwrap_or_default();
}

/// A box in a wall's frame as [`block`]'s, rising `pitch` metres per metre
/// along `e`, with plumb ends; under no `label` it only stops a body. A style
/// rounds its edges.
#[allow(clippy::too_many_arguments)]
pub(super) fn pitched_block(
    acc: &mut Acc,
    label: Option<&str>,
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
    let label = match label {
        Some(name) if !acc.form.is_life() => {
            soft_block(acc, name, [a, e, out], [s, d, y], pitch);
            None
        }
        _ => label,
    };
    let (e3, o3) = (dir(e), dir(out));
    let up = (DVec3::Y - e3 * pitch).normalize();
    let p =
        |si: usize, di: usize, yi: usize| at(a + e * s[si] + out * d[di], y[yi] + pitch * s[si]);
    let datum = acc.datum;
    let along = move |q: DVec3| DVec2::new((q - at(a, 0.0)).dot(e3), q.y - datum);
    let across = move |q: DVec3| DVec2::new((q - at(a, 0.0)).dot(o3), q.y - datum);
    let level = |q: DVec3| DVec2::new(q.x, q.z);
    let quad = |c: [(usize, usize, usize); 4]| c.map(|(i, j, k)| p(i, j, k));
    acc.surface(
        label,
        &quad([(0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)]),
        &[],
        o3,
        &along,
        how,
    );
    acc.surface(
        label,
        &quad([(0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)]),
        &[],
        -o3,
        &along,
        how,
    );
    acc.surface(
        label,
        &quad([(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)]),
        &[],
        e3,
        &across,
        how,
    );
    acc.surface(
        label,
        &quad([(0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)]),
        &[],
        -e3,
        &across,
        how,
    );
    acc.surface(
        label,
        &quad([(0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]),
        &[],
        up,
        &level,
        how,
    );
    acc.surface(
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
    let form = acc.form;
    let own = [a, e, out];
    // A style's frame is a broad surround: it laps onto the wall's faces, and
    // takes nothing from the opening.
    let (band, proud) = (form.push(0.0, 0.5), form.push(0.0, 0.3));
    if fw > 0.0 && fd > 0.0 {
        let over = [depth[0], if proud > 0.0 { proud } else { depth[1] }];
        for (life, drawn) in [
            ([s0, s0 + fw], [s0 - band, s0 + fw]),
            ([s1 - fw, s1], [s1 - fw, s1 + band]),
        ] {
            stout(
                acc,
                "frame",
                own,
                [life, depth, [y0, y1]],
                [drawn, over, [y0, y1]],
                SOLID,
            );
        }
        let head = match o.lintel {
            Some(_) => ([s0 + fw, s1 - fw], y1),
            None => ([s0 + fw - band.min(fw), s1 - fw + band.min(fw)], y1 + band),
        };
        stout(
            acc,
            "frame",
            own,
            [[s0 + fw, s1 - fw], depth, [y1 - fw, y1]],
            [head.0, over, [y1 - fw, head.1]],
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
        if band > 0.0 {
            // And round the hole on the wall's inner face.
            let d = [-(wall + 0.7 * proud), -wall + 1e-3];
            let foot = if door { y0 } else { y0 - band };
            let sides = [[s0 - band, s0], [s1, s1 + band]].map(|s| [s, d, [foot, y1 + band]]);
            let head = [[s0, s1], d, [y1, y1 + band]];
            let sill = [[s0, s1], d, [foot, y0]];
            for span in sides
                .into_iter()
                .chain([head])
                .chain((!door).then_some(sill))
            {
                soft_block(acc, "frame", own, span, 0.0);
            }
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
            let size = DVec3::new(l1 - l0, b1 - b0, thick);
            let (mesh, iron) = super::leaf::leaf(&o.leaf, size, form);
            leaf = Some(LeafShape {
                hinge: at(a + e * l0 + out * mid, b0),
                width: size.x,
                height: size.y,
                thickness: size.z,
                mesh,
                iron,
            });
        }
    }
    if o.bar > 0.0 && (o.bars[0] > 0 || o.bars[1] > 0) {
        let bd = [mid - fd.max(0.02) / 4.0, mid + fd.max(0.02) / 4.0];
        let hb = form.push(o.bar, 3.0 * o.bar) / 2.0;
        let bars = o.bars.map(|n| form.count(n, 1));
        for k in 1..=bars[0] {
            let s = l0 + (l1 - l0) * f64::from(k) / f64::from(bars[0] + 1);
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
        for k in 1..=bars[1] {
            let y = b0 + (b1 - b0) * f64::from(k) / f64::from(bars[1] + 1);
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
    // What stands over and under the surround reaches past it.
    let past = |t: &Trim| {
        let more = if band > 0.0 {
            t.overhang.max(band + 0.04)
        } else {
            t.overhang
        };
        [s0 - more, s1 + more]
    };
    let (deep, tall) = (form.push(0.0, 0.5), form.push(0.0, 0.35));
    if let Some(t) = &o.sill
        && !door
    {
        let life = [
            [s0 - t.overhang, s1 + t.overhang],
            [-inset, t.projection.max(1e-3)],
            [y0 - t.height, y0],
        ];
        let drawn = [
            past(t),
            [-inset, life[1][1] + deep],
            [y0 - t.height - tall, y0],
        ];
        stout(acc, "sill", own, life, drawn, SOLID);
    }
    let mut head = y1;
    if let Some(t) = &o.lintel {
        let life = [
            [s0 - t.overhang, s1 + t.overhang],
            [0.0, t.projection.max(1e-3)],
            [y1, y1 + t.height],
        ];
        // Under a canopy it has no room to rise.
        let rise = if o.canopy.is_some() { 0.0 } else { tall };
        let drawn = [
            past(t),
            [-0.03, life[1][1] + deep],
            [y1, y1 + t.height + rise],
        ];
        stout(acc, "lintel", own, life, drawn, SOLID);
        head += t.height;
    }
    if let Some(t) = &o.canopy {
        let life = [
            [s0 - t.overhang, s1 + t.overhang],
            [0.0, t.projection],
            [head, head + t.height],
        ];
        let drawn = [
            past(t),
            [-0.03, t.projection + deep],
            [head, head + t.height + tall],
        ];
        stout(acc, "canopy", own, life, drawn, SOLID);
    }
    Ok(leaf)
}

/// A course round `outer` (counter-clockwise in plan) from `y0` to `y1`,
/// `p` out of the walls, cut where `holes[i]` (each wall's openings, as
/// `[s0, s1, y0, y1]` from its start) cross it. It stops at the walls the next
/// house stands against, on one of `lines`, and reaches over none.
pub(super) fn course(
    acc: &mut Acc,
    label: &str,
    outer: &[DVec2],
    y: [f64; 2],
    p: f64,
    holes: &[Vec<[f64; 4]>],
    lines: &[(DVec2, f64)],
) -> Result<(), String> {
    if acc.form.is_life() {
        return band(acc, Some(label), outer, y, p, 0.0, holes, lines, SOLID);
    }
    band(acc, None, outer, y, p, 0.0, holes, lines, SOLID)?;
    let form = acc.form;
    let (out, tall) = (p + form.push(0.0, 0.25), form.push(0.0, 0.15));
    let y = [y[0] - tall, y[1] + tall];
    let slant = form.roundness * out.min(y[1] - y[0]);
    band(acc, Some(label), outer, y, out, slant, holes, lines, DRAWN)
}

/// Which of `outer`'s walls stand on one of `lines`, against the next house.
pub(super) fn shared(outer: &[DVec2], lines: &[(DVec2, f64)]) -> Vec<bool> {
    let n = outer.len();
    (0..n)
        .map(|i| on_line(lines, [outer[i], outer[(i + 1) % n]]))
        .collect()
}

/// [`course`]'s band, its outer edges cut back by `slant`.
#[allow(clippy::too_many_arguments)]
fn band(
    acc: &mut Acc,
    label: Option<&str>,
    outer: &[DVec2],
    y: [f64; 2],
    p: f64,
    slant: f64,
    holes: &[Vec<[f64; 4]>],
    lines: &[(DVec2, f64)],
    how: Use,
) -> Result<(), String> {
    if p <= 0.0 || y[1] <= y[0] {
        return Ok(());
    }
    let label_of = label.unwrap_or("course");
    let edge = [y[0] + slant, y[1] - slant];
    let po = face::offset(outer, -p)
        .ok_or_else(|| format!("a {label_of} standing {p} m out turns the walls inside out"))?;
    let n = outer.len();
    let shared = shared(outer, lines);
    for i in (0..n).filter(|i| !shared[*i]) {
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
        // Against the next house, in line with the wall they share.
        let ends = [
            ((i + n - 1) % n, a, po[i]),
            ((i + 1) % n, b, po[(i + 1) % n]),
        ];
        let [(pa, na), (pb, nb)] = ends.map(|(j, corner, mitre)| {
            if !shared[j] {
                return (mitre, None);
            }
            let along = (outer[(j + 1) % n] - outer[j]).normalize();
            let on = along.dot(out);
            let end = match on.abs() > 0.2 {
                true => corner + along * (p / on),
                false => corner + out * p,
            };
            (end, Some(-along.perp()))
        });
        let outer_at = |s: f64| -> DVec2 {
            let (from, to) = if s <= 1e-9 {
                (a, pa)
            } else if s >= len - 1e-9 {
                (b, pb)
            } else {
                (a + e * s, a + e * s + out * p)
            };
            // Behind the house the next one's ground may be nearer.
            (lines.iter()).fold(to, |to, (m, c)| {
                let (left, over) = ((c - from.dot(*m)).max(0.0), (to - from).dot(*m));
                match over > left + 1e-6 {
                    true => from + (to - from) * (left / over),
                    false => to,
                }
            })
        };
        for (r0, r1) in runs {
            let (i0, i1) = (a + e * r0, a + e * r1);
            let (o0, o1) = (outer_at(r0), outer_at(r1));
            let face = [
                at(o0, edge[0]),
                at(o1, edge[0]),
                at(o1, edge[1]),
                at(o0, edge[1]),
            ];
            let datum = acc.datum;
            let uv = move |x: DVec3| DVec2::new((x - at(a, 0.0)).dot(dir(e)), x.y - datum);
            acc.surface(label, &face, &[], dir(out), &uv, how);
            let level = |x: DVec3| DVec2::new(x.x, x.z);
            for (yy, oy, up) in [(y[1], edge[1], DVec3::Y), (y[0], edge[0], -DVec3::Y)] {
                let ring = [at(i0, yy), at(i1, yy), at(o1, oy), at(o0, oy)];
                let n = (up * p + dir(out) * slant).normalize();
                acc.surface(label, &ring, &[], n, &level, how);
            }
            // Its ends where an opening cuts it or the next house begins.
            for (s, inner, outp, n) in [(r0, i0, o0, -e), (r1, i1, o1, e)] {
                let end = match s {
                    s if s <= 1e-9 => na,
                    s if s >= len - 1e-9 => nb,
                    _ => Some(n),
                };
                if let Some(n) = end {
                    let cap = [
                        at(inner, y[0]),
                        at(outp, edge[0]),
                        at(outp, edge[1]),
                        at(inner, y[1]),
                    ];
                    acc.surface(label, &cap, &[], dir(n), &uv, how);
                }
            }
        }
    }
    Ok(())
}

/// Quoins at `outer`'s convex corners from `y0` to `y1`; a style draws fewer
/// and larger ones over life's, which stop a body. A wall on one of
/// `lines`, which the next house stands against, has none, nor do they reach
/// over it.
pub(super) fn quoins(
    acc: &mut Acc,
    outer: &[DVec2],
    lines: &[(DVec2, f64)],
    y: [f64; 2],
    q: &Quoins,
) {
    let form = acc.form;
    if form.is_life() {
        return quoins_of(outer, lines, y, q, |a, [e, out], [s, d, y]| {
            block(acc, "quoin", a, e, out, s, d, y, SOLID);
        });
    }
    quoins_of(outer, lines, y, q, |a, [e, out], [s, d, y]| {
        pitched_block(acc, None, a, e, out, s, d, y, 0.0, SOLID);
    });
    let drawn = Quoins {
        long: q.long + form.push(0.0, 0.5),
        short: q.short + form.push(0.0, 0.3),
        height: q.height * (1.0 + 0.8 * form.simplicity),
        gap: q.gap,
        projection: q.projection + form.push(0.0, 0.2),
    };
    quoins_of(outer, lines, y, &drawn, |a, [e, out], span| {
        soft_block(acc, "quoin", [a, e, out], span, 0.0);
    });
}

/// Hands `lay` each block of `q` at its corner, in a wall's frame.
fn quoins_of(
    outer: &[DVec2],
    lines: &[(DVec2, f64)],
    y: [f64; 2],
    q: &Quoins,
    mut lay: impl FnMut(DVec2, [DVec2; 2], Span),
) {
    let n = outer.len();
    let step = q.height + q.gap;
    if q.height <= 0.0 || q.projection <= 0.0 || step <= 0.0 {
        return;
    }
    let shared = shared(outer, lines);
    for i in 0..n {
        let (prev, c, next) = (outer[(i + n - 1) % n], outer[i], outer[(i + 1) % n]);
        let (e0, e1) = ((c - prev).normalize(), (next - c).normalize());
        if e0.perp_dot(e1) <= 1e-9 {
            continue;
        }
        let (len0, len1) = (prev.distance(c), c.distance(next));
        let mut k = 0u32;
        let mut y0 = y[0];
        while y0 + q.height <= y[1] + 1e-9 {
            let (l0, l1) = if k % 2 == 0 {
                (q.long, q.short)
            } else {
                (q.short, q.long)
            };
            let (d, yy) = ([0.0, q.projection], [y0, y0 + q.height]);
            // Along the wall after the corner, covering the corner's square,
            // and along the wall before it, back from the corner.
            let [before, after] = [shared[(i + n - 1) % n], shared[i]];
            // How far along a wall that runs `e` the line it ends at, on out of
            // the corner along `on`, leans at a block's face.
            let lean = |e: DVec2, on: DVec2| q.projection * on.dot(e) / on.dot(-e.perp()).max(0.2);
            if !after {
                let from = if before {
                    lean(e1, e0).max(0.0)
                } else {
                    -q.projection
                };
                lay(c, [e1, -e1.perp()], [[from, l1.min(len1 / 2.0)], d, yy]);
            }
            if !before {
                let to = if after { lean(e0, -e1).min(0.0) } else { 0.0 };
                lay(c, [e0, -e0.perp()], [[-l0.min(len0 / 2.0), to], d, yy]);
            }
            k += 1;
            y0 += step;
        }
    }
}

/// The bricks a style draws where a plastered wall shows them: a few
/// together, no two alike, at its corners, along its foot and under its
/// windows, in the wall's own `label`. `frame` is the wall's `[a, e, out]`,
/// `len` its length, `y` from what stands along its foot to its top, `holes`
/// its openings; `corners` says whether its corners are bare.
#[allow(clippy::too_many_arguments)]
pub(super) fn bricks(
    acc: &mut Acc,
    label: &str,
    frame: [DVec2; 3],
    len: f64,
    y: [f64; 2],
    holes: &[[f64; 4]],
    corners: bool,
    rng: &mut Rng,
) {
    /// A brick as drawn: its length and height, and how much either differs.
    const BRICK: [f64; 2] = [0.36, 0.15];
    const APART: f64 = 0.03;
    /// Clear wall round an opening's surround and its sill.
    const CLEAR: f64 = 0.3;
    let share = acc.form.simplicity;
    // Where each patch starts, and which way it runs along the wall.
    let mut patches: Vec<([f64; 2], f64)> = Vec::new();
    if corners {
        for (s, way) in [(0.0, 1.0), (len, -1.0)] {
            if rng.next_f64() < 0.5 * share {
                patches.push(([s, rng.range(y[0], y[0].max(y[1] - 1.0))], way));
            }
        }
    }
    if len > 3.0 && rng.next_f64() < 0.7 * share {
        patches.push(([rng.range(0.5, len - 1.5), y[0]], 1.0));
    }
    for h in holes {
        let under = h[2] - CLEAR - 3.0 * BRICK[1];
        if under > y[0] && rng.next_f64() < 0.35 * share {
            patches.push(([rng.range(h[0] - 0.2, h[1] - 0.4), under], 1.0));
        }
    }
    for ([s0, y0], way) in patches {
        let mut foot = y0;
        let courses = rng.integer(2, 3);
        for course in 0..courses {
            let high = BRICK[1] * rng.range(0.85, 1.2);
            // Each course breaks off somewhere else than the one under it.
            let mut from = match course % 2 {
                0 => 0.0,
                _ => BRICK[0] * rng.range(0.3, 0.6),
            };
            for _ in 0..rng.integer(1, 2) {
                let long = BRICK[0] * rng.range(0.7, 1.35);
                let (a, b) = (s0 + way * from, s0 + way * (from + long));
                let s = [a.min(b), a.max(b)];
                from += long + APART;
                let clear = s[0] >= -1e-9
                    && s[1] <= len + 1e-9
                    && foot + high < y[1]
                    && holes.iter().all(|h| {
                        s[1] < h[0] - CLEAR
                            || s[0] > h[1] + CLEAR
                            || foot + high < h[2] - 0.8 * CLEAR
                            || foot > h[3] + CLEAR
                    });
                if !clear {
                    continue;
                }
                let d = [-0.01, rng.range(0.012, 0.03)];
                // The wall's own colour, a tone or two down.
                let tone = rng.range(0.66, 0.86) as f32;
                let first = acc.parts.get(label).map_or(0, |m| m.positions.len());
                soft_block(acc, label, frame, [s, d, [foot, foot + high]], 0.0);
                if let Some(m) = acc.parts.get_mut(label) {
                    m.colors.resize(first, [1.0; 4]);
                    m.colors
                        .resize(m.positions.len(), [tone, tone * 0.94, tone * 0.9, 1.0]);
                }
            }
            foot += high + APART;
        }
    }
}
