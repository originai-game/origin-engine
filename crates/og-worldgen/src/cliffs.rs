//! Cliffs: the steep bands of a terrain's ground cut into scarps, each a
//! stepped ground under one continuous bedded rock face, a mesh standing
//! over the heightfield (a stamp drawn with the terrain), because a 2 m
//! lattice can hold neither a wall nor a ledge, an overhang or a joint.
//!
//! A band is a connected run of samples steeper than [`Cliffs::slope`]
//! that drops at least [`Cliffs::height`]. Its face is traced along the
//! strike: the contour at the band's middle height (marching squares),
//! resampled every [`Cliffs::step`] metres. From each station the fall
//! line is walked down to the band's foot and up to its top, where the
//! ground eases below half the slope, reading the drawn ground (the same
//! triangles physics collides with); the feet and tops are smoothed along
//! the strike.
//!
//! The scarp is how a cliff stands (Selby, *Hillslope Materials and
//! Processes*, 1993, ch. 13): a free face over a talus apron, its rock in
//! beds, resistant caps over weaker beds that weather back. So the ground
//! is reshaped as the face needs it: in front of the traced line it is cut
//! to the foot, under an apron that stands [`Cliffs::talus`] of the drop
//! against the face and runs out at [`TALUS`] degrees; behind it, it is
//! filled to the top. The step lies a cell and a half behind the recessed
//! lip, so the lattice's ramp across it stays behind the
//! rock, and the ground stays the collision surface, stepping where the
//! rock does.
//!
//! The face stands over the step leaning back [`Cliffs::batter`] degrees,
//! its middle on the traced line. Every [`Cliffs::bed`] metres a bed whose
//! upper [`Cliffs::hard`] share juts [`Cliffs::relief`] out of the soft
//! rock under it, a slight overhang at its underside; vertical joints cut
//! each bed into blocks some [`Cliffs::joint`] metres long, each standing
//! out its own amount with a groove at the joint, and buttresses and
//! gullies metres wide break the line of the wall. The face is one
//! surface through all of it, so it reads as a cliff, not a row of
//! blocks. A skirt runs its foot under the apron and a roll carries it
//! back over its top into the filled ground. Where the band stops being a
//! cliff (its ends, a low or gentle stretch) the face, the cut and the
//! fill ease together back to the ground as it was, the face sunk into it.
//!
//! The faces are drawn with [`Cliffs::layer`] whatever the slope rules lay
//! at their normals, their foot and lip taking the ground's look.
//!
//! Ground a corridor owns is never a cliff, nor cut or filled: a road's
//! graded ground, its cut and fill slopes included, and the water's
//! channel and banks (within [`WATER_CLEAR`] of it), so a river falls over
//! a ledge between faces, never through one.

use crate::{Field, Lattice};
use og_core::hash::{mix64, unit24_of64};
use std::collections::BTreeMap;

/// What a cliffs stage finds and builds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cliffs {
    /// The least slope a cliff's ground stands at (degrees).
    pub slope: f32,
    /// The least drop of a band to be a cliff (m).
    pub height: f32,
    /// Metres between the ground's stations along a face.
    pub step: f32,
    /// How far a hard bed stands out of the soft rock under it (m).
    pub relief: f32,
    /// Metres from one bed to the next, and the share of each that is hard.
    pub bed: f32,
    pub hard: f32,
    /// The mean length of a bed's blocks between joints (m).
    pub joint: f32,
    /// Degrees the face leans back from vertical.
    pub batter: f32,
    /// How high the talus apron stands against the face, as a share of its
    /// drop.
    pub talus: f32,
    /// The terrain layer the faces are drawn with, and the one painted
    /// over their talus aprons.
    pub layer: Option<u32>,
    pub apron: Option<u32>,
    pub seed: u32,
}

/// One face, in the lattice's world frame (metres): positions, normals,
/// uvs (metres along the strike and up the face), triangles and the layer
/// it is drawn with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CliffMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub layer: Option<u32>,
    /// Metres per colour band of its rock (its beds' mean thickness).
    pub bed: f32,
}

/// Metres from the water a cliff keeps clear of: the channel's banks and
/// a fall's lip are the water's to draw.
pub const WATER_CLEAR: f32 = 1.5;

/// The angle of repose a talus apron runs out at (degrees): angular scree
/// rests at 34 to 37 (Selby 1993, ch. 13).
pub const TALUS: f32 = 35.0;

/// The most stations a face has, and rows up it.
const MAX_STATIONS: usize = 4096;
const MAX_ROWS: usize = 160;
/// The most metres between rows up a face, and the columns across a block
/// and rows up a bed that keep their edges.
const ROW: f32 = 0.2;
const BLOCK: f32 = 6.0;
/// The longest walk from a station to a face's foot or top (m).
const REACH: f32 = 60.0;
/// The metres over which a face's relief and the ground's cut and fill
/// ease out at its ends.
const TAPER: f32 = 4.0;
/// The cells outward along its normal at which rock reads the ground's
/// material: `stamp_ground` in terrain_stamp.wgsl.
const READ: f64 = 1.5;
/// Metres a face eased back to the ground lies sunk in it.
const SUNK: f32 = 0.3;

/// Finds the cliffs of `field` and builds their faces, cutting and filling
/// the ground under each.
/// `owned` holds, per sample, whether a corridor owns it (no cliff there).
pub fn cliffs(
    lattice: &Lattice,
    field: &mut Field<f32>,
    owned: &[bool],
    p: &Cliffs,
) -> Result<Built, String> {
    let ok = |v: f32| v.is_finite() && v >= 0.0;
    if !(ok(p.slope)
        && p.slope < 90.0
        && ok(p.height)
        && p.step > 0.0
        && ok(p.relief)
        && p.bed > 0.0)
        || !((0.0..=1.0).contains(&p.hard)
            && p.joint > 0.0
            && (0.0..60.0).contains(&p.batter)
            && (0.0..=1.0).contains(&p.talus))
        || p.layer.is_some_and(|l| l >= 16)
        || p.apron.is_some_and(|l| l >= 16)
    {
        return Err("cliffs: needs a slope under 90, a finite height and relief, a bed, a joint and a step above 0, a batter under 60, a hard share and talus of 0 to 1 and a layer under 16".into());
    }
    let region = field.region;
    let (w, h) = (region.columns(), region.rows());
    if w < 3 || h < 3 {
        return Ok(Built::default());
    }
    let [sx, sz] = lattice.spacing;
    let at = |c: usize, r: usize| {
        let [x, z] = lattice.position(region.index(c, r));
        [x as f32, z as f32]
    };
    let tan = {
        let (s, c) = og_core::math::sin_cos(p.slope.to_radians());
        s / c
    };
    let steep: Vec<bool> = (0..w * h)
        .map(|i| {
            let (c, r) = (i % w, i / w);
            let (c0, c1) = (c.saturating_sub(1), (c + 1).min(w - 1));
            let (r0, r1) = (r.saturating_sub(1), (r + 1).min(h - 1));
            let dx = (field.at(c1, r) - field.at(c0, r)) / ((c1 - c0) as f64 * sx) as f32;
            let dz = (field.at(c, r1) - field.at(c, r0)) / ((r1 - r0) as f64 * sz) as f32;
            !owned[i] && (dx * dx + dz * dz).sqrt() >= tan
        })
        .collect();
    // The bands: 8-connected runs of steep samples.
    let mut band = vec![u32::MAX; w * h];
    let mut bands: Vec<Vec<usize>> = Vec::new();
    for s in 0..w * h {
        if !steep[s] || band[s] != u32::MAX {
            continue;
        }
        let id = bands.len() as u32;
        let mut cells = vec![s];
        band[s] = id;
        let mut k = 0;
        while k < cells.len() {
            let (c, r) = ((cells[k] % w) as i64, (cells[k] / w) as i64);
            k += 1;
            for (dc, dr) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let (nc, nr) = (c + dc, r + dr);
                if nc < 0 || nr < 0 || nc >= w as i64 || nr >= h as i64 {
                    continue;
                }
                let n = nr as usize * w + nc as usize;
                if steep[n] && band[n] == u32::MAX {
                    band[n] = id;
                    cells.push(n);
                }
            }
        }
        bands.push(cells);
    }
    let before = field.clone();
    let mut out = Vec::new();
    let mut aprons = vec![0.0f32; w * h];
    let mut walls = vec![-1.0f32; w * h];
    for (id, cells) in bands.iter().enumerate() {
        let mut ys: Vec<f32> = cells.iter().map(|&i| before.data[i]).collect();
        ys.sort_by(f32::total_cmp);
        let q = |t: f32| ys[((ys.len() - 1) as f32 * t) as usize];
        if cells.len() < 3 || q(0.95) - q(0.05) < p.height {
            continue;
        }
        let level = q(0.5);
        // Cells next to the band (a sample of it at a corner, or beside).
        let near = |c: usize, r: usize| {
            (0..2).any(|a| (0..2).any(|b| band[(r + b) * w + c + a] == id as u32))
        };
        for line in contours(&before, w, h, level, &near) {
            let xz: Vec<[f32; 2]> = line
                .iter()
                .map(|&(c, r)| {
                    let a = at(0, 0);
                    [a[0] + c * sx as f32, a[1] + r * sz as f32]
                })
                .collect();
            if let Some(face) = face(
                lattice,
                &before,
                field,
                &mut aprons,
                &mut walls,
                owned,
                &xz,
                p,
                id as u64,
            ) {
                out.push(face);
            }
        }
    }
    Ok(Built {
        faces: out,
        aprons,
        walls,
    })
}

/// What a cliffs stage builds: its faces and, per sample, how much of it
/// is a talus apron (0 to 1), which the stage paints with
/// [`Cliffs::apron`], and the slope of the rock drawn over it (degrees, -1
/// where none is): the ground is level under a steep face and steep under
/// the level return over its top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    pub faces: Vec<CliffMesh>,
    pub aprons: Vec<f32>,
    pub walls: Vec<f32>,
}

/// The beds the faces of one terrain cut: from a fixed origin, so every
/// face's beds line up, each bed its own thickness, hard share and how far
/// it stands out, as real sequences alternate thick and thin, resistant and
/// weak (Selby 1993). Bed thicknesses are log-normal, not uniform (Bokman
/// 1957; Carlson & Grotzinger 2001: their spread spans an order of
/// magnitude), and come in packages: runs of thin flaggy beds between
/// massive ones, each package its own scale (0.4 to 1.6), each bed 0.2 to
/// 2.2 times [`Cliffs::bed`] within it. An even spacing drew a cliff as a
/// stack of pancakes.
struct Strata {
    /// The bottom of each bed from the first, its thickness, hard share
    /// and stand.
    beds: Vec<(f32, f32, f32, f32)>,
    first: i64,
}

impl Strata {
    const ORIGIN: f32 = -512.0;

    fn new(p: &Cliffs, lo: f32, hi: f32) -> Strata {
        let unit = |k: i64, salt: u64| {
            unit24_of64(mix64((k as u64) ^ mix64(salt ^ u64::from(p.seed) << 8)))
        };
        let mut y = Self::ORIGIN;
        let mut k = 0i64;
        let mut beds = Vec::new();
        let mut first = 0;
        while y < hi.max(Self::ORIGIN) {
            // A package a few beds long: its own scale, the beds in it
            // log-normal about it (`e^(1.5 z)`, z from the sum of two
            // uniforms, so most beds near the scale, a few thin or massive).
            let package = 0.4 + 1.2 * unit(k.div_euclid(4), 6);
            let z = unit(k, 1) + unit(k, 7) - 1.0;
            let thick =
                (p.bed * package * og_core::math::exp(1.5 * z)).clamp(0.2 * p.bed, 2.2 * p.bed);
            if y + thick >= lo {
                if beds.is_empty() {
                    first = k;
                }
                // A third of the beds weak throughout, the rest a varied
                // resistant cap.
                let hard = if unit(k, 2) < 0.3 {
                    0.0
                } else {
                    (p.hard * (0.6 + 0.8 * unit(k, 3))).clamp(0.1, 0.9)
                };
                // How far it stands: some beds barely, a few as overhangs.
                let stand = 0.2 + 1.5 * unit(k, 4) * unit(k, 4).sqrt();
                beds.push((y, thick, hard, stand));
            }
            y += thick;
            k += 1;
        }
        Strata { beds, first }
    }

    /// The bed at height `y`: its index, how far up it `y` is (0 to 1),
    /// its thickness, hard share and stand.
    fn at(&self, y: f32) -> (i64, f32, f32, f32, f32) {
        let j = self
            .beds
            .partition_point(|b| b.0 <= y)
            .saturating_sub(1)
            .min(self.beds.len().saturating_sub(1));
        let Some(&(bottom, thick, hard, stand)) = self.beds.get(j) else {
            return (0, 0.0, 1.0, 0.0, 0.0);
        };
        (
            self.first + j as i64,
            ((y - bottom) / thick).clamp(0.0, 1.0),
            thick,
            hard,
            stand,
        )
    }
}

/// The contours of `f` at `level` through the cells `near` admits, as
/// polylines in sample coordinates (column, row), each run end to end.
fn contours(
    f: &Field<f32>,
    w: usize,
    h: usize,
    level: f32,
    near: &dyn Fn(usize, usize) -> bool,
) -> Vec<Vec<(f32, f32)>> {
    // Edges by id: a cell's bottom (c, r)-(c+1, r) is 2(r w + c), its
    // left (c, r)-(c, r+1) is 2(r w + c) + 1.
    let v = |c: usize, r: usize| f.at(c, r) - level;
    let point = |e: usize| {
        let (cell, left) = (e / 2, e % 2 == 1);
        let (c, r) = (cell % w, cell / w);
        let (a, b, (c1, r1)) = if left {
            (v(c, r), v(c, r + 1), (c, r + 1))
        } else {
            (v(c, r), v(c + 1, r), (c + 1, r))
        };
        let t = (a / (a - b)).clamp(0.0, 1.0);
        (
            c as f32 + (c1 - c) as f32 * t,
            r as f32 + (r1 - r) as f32 * t,
        )
    };
    let mut segs: Vec<[usize; 2]> = Vec::new();
    for r in 0..h - 1 {
        for c in 0..w - 1 {
            if !near(c, r) {
                continue;
            }
            let corner = [v(c, r), v(c + 1, r), v(c + 1, r + 1), v(c, r + 1)];
            let code = corner
                .iter()
                .enumerate()
                .fold(0, |m, (k, x)| m | (usize::from(*x > 0.0) << k));
            let (bottom, right, top, left) = (
                2 * (r * w + c),
                2 * (r * w + c + 1) + 1,
                2 * ((r + 1) * w + c),
                2 * (r * w + c) + 1,
            );
            let centre = corner.iter().sum::<f32>() > 0.0;
            let pairs: &[[usize; 2]] = match code {
                1 | 14 => &[[left, bottom]],
                2 | 13 => &[[bottom, right]],
                3 | 12 => &[[left, right]],
                4 | 11 => &[[right, top]],
                6 | 9 => &[[bottom, top]],
                7 | 8 => &[[left, top]],
                5 if centre => &[[left, top], [bottom, right]],
                5 => &[[left, bottom], [right, top]],
                10 if centre => &[[left, bottom], [right, top]],
                10 => &[[left, top], [bottom, right]],
                _ => &[],
            };
            segs.extend_from_slice(pairs);
        }
    }
    let mut by_edge: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (k, s) in segs.iter().enumerate() {
        for e in s {
            by_edge.entry(*e).or_default().push(k);
        }
    }
    let mut used = vec![false; segs.len()];
    let mut lines = Vec::new();
    // Open lines first (from an edge one segment meets), then loops.
    let starts: Vec<usize> = by_edge
        .iter()
        .filter(|(_, s)| s.len() == 1)
        .map(|(e, _)| *e)
        .chain(segs.iter().map(|s| s[0]))
        .collect();
    for start in starts {
        let mut edges = vec![start];
        let mut e = start;
        while let Some(&k) = by_edge[&e].iter().find(|&&k| !used[k]) {
            used[k] = true;
            e = if segs[k][0] == e {
                segs[k][1]
            } else {
                segs[k][0]
            };
            edges.push(e);
        }
        if edges.len() >= 3 {
            lines.push(edges.into_iter().map(point).collect());
        }
    }
    lines
}

/// One scarp along the traced line `xz` (world metres), or `None` where it
/// is too short or nowhere a cliff: cuts and fills `field` (the ground as
/// it stands) under it and returns its face. `before` is the ground the
/// bands were found on, which the stations walk.
#[allow(clippy::too_many_arguments)]
fn face(
    lattice: &Lattice,
    before: &Field<f32>,
    field: &mut Field<f32>,
    aprons: &mut [f32],
    walls: &mut [f32],
    owned: &[bool],
    xz: &[[f32; 2]],
    p: &Cliffs,
    salt: u64,
) -> Option<CliffMesh> {
    let dist = |a: [f32; 2], b: [f32; 2]| {
        ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()
    };
    let mut along = vec![0.0f32];
    for k in 1..xz.len() {
        along.push(along[k - 1] + dist(xz[k - 1], xz[k]));
    }
    let length = *along.last()?;
    if length < 2.0 * p.step.max(1.0) {
        return None;
    }
    let n = ((length / p.step).ceil() as usize + 1).clamp(2, MAX_STATIONS);
    let natural = |x: f32, z: f32| {
        crate::ground::value(lattice, before, f64::from(x), f64::from(z))
            .map(|a| (a.height, a.slope[0], a.slope[1]))
    };
    let tangent = |deg: f32| {
        let (s, c) = og_core::math::sin_cos(deg.to_radians());
        s / c
    };
    let (tan, lean, repose) = (tangent(p.slope), tangent(p.batter), tangent(TALUS));
    // The stations: where each stands on the traced line, the face's way
    // out (down the ground's gradient, smoothed along the strike so
    // neighbours never cross), how steep the ground is there and its place
    // along the strike.
    let mut stations: Vec<([f32; 2], [f32; 2], f32, f32)> = Vec::with_capacity(n);
    for i in 0..n {
        let s = length * i as f32 / (n - 1) as f32;
        let k = along.partition_point(|&a| a < s).clamp(1, xz.len() - 1);
        let t = ((s - along[k - 1]) / (along[k] - along[k - 1]).max(1e-6)).clamp(0.0, 1.0);
        let o = [
            xz[k - 1][0] + (xz[k][0] - xz[k - 1][0]) * t,
            xz[k - 1][1] + (xz[k][1] - xz[k - 1][1]) * t,
        ];
        let (_, dx, dz) = natural(o[0], o[1])?;
        let g = (dx * dx + dz * dz).sqrt().max(1e-6);
        stations.push((o, [-dx / g, -dz / g], g, s));
    }
    for _ in 0..4 {
        let prev: Vec<[f32; 2]> = stations.iter().map(|st| st.1).collect();
        for (i, st) in stations.iter_mut().enumerate() {
            let (a, c) = (prev[i.saturating_sub(1)], prev[(i + 1).min(n - 1)]);
            let v = [
                a[0] + 2.0 * prev[i][0] + c[0],
                a[1] + 2.0 * prev[i][1] + c[1],
            ];
            let l = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-6);
            st.1 = [v[0] / l, v[1] / l];
        }
    }
    // Each station's foot and top (metres out along the fall line and the
    // ground's height there): the fall line walked down and up to where
    // the ground eases below half the slope, smoothed along the strike.
    let walk = |o: [f32; 2], out: [f32; 2], dir: f32| -> Option<[f32; 2]> {
        let mut d = 0.0f32;
        let mut y = natural(o[0], o[1])?.0;
        while d.abs() < REACH {
            let e = d + 0.25 * dir;
            let Some((ye, ax, az)) = natural(o[0] + out[0] * e, o[1] + out[1] * e) else {
                break;
            };
            // A sharp crest can reverse the slope without ever going flat.
            if (ye - y) * dir >= 0.0 {
                break;
            }
            (d, y) = (e, ye);
            if (ax * ax + az * az).sqrt() < 0.5 * tan && d.abs() > 1.0 {
                break;
            }
        }
        Some([d, y])
    };
    // Per station: [foot out, foot height, top out (negative), top height].
    let mut ends: Vec<[f32; 4]> = Vec::with_capacity(n);
    for &(o, out, _, _) in &stations {
        let [df, lo] = walk(o, out, 1.0)?;
        let [dt, hi] = walk(o, out, -1.0)?;
        ends.push([df, lo, dt, hi]);
    }
    for _ in 0..6 {
        let prev = ends.clone();
        for (i, e) in ends.iter_mut().enumerate() {
            let (a, c) = (prev[i.saturating_sub(1)], prev[(i + 1).min(n - 1)]);
            for j in 0..4 {
                e[j] = (a[j] + 2.0 * prev[i][j] + c[j]) * 0.25;
            }
        }
    }
    // How much of a scarp each station is: none at the ends, where the
    // ground is no cliff or where it drops too little.
    let weight: Vec<f32> = (0..n)
        .map(|i| {
            let (_, _, g, s) = stations[i];
            let [_, lo, _, hi] = ends[i];
            smooth(0.0, TAPER, s)
                * smooth(0.0, TAPER, length - s)
                * smooth(0.5 * tan, tan, g)
                * smooth(0.5 * p.height, p.height, hi - lo)
        })
        .collect();
    // A band nowhere half a scarp keeps its ground: eased part way, its face
    // would be a slab leaning out of the slope.
    if weight.iter().all(|&k| k < 0.5) {
        return None;
    }
    // The ground is read at the stations; the rock between them is cut as
    // finely as its joints need, or a block would be three posts wide.
    let split = ((p.step * BLOCK / p.joint).ceil() as usize)
        .min((MAX_STATIONS - 1) / (n - 1))
        .max(1);
    let n = (n - 1) * split + 1;
    let between = |i: usize| {
        let a = i / split;
        (
            a,
            (a + 1).min((n - 1) / split),
            (i % split) as f32 / split as f32,
        )
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    type Station = ([f32; 2], [f32; 2], f32, f32);
    let blend = |a: Station, b: Station, t: f32| -> Station {
        let v = [mix(a.1[0], b.1[0], t), mix(a.1[1], b.1[1], t)];
        let l = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-6);
        (
            [mix(a.0[0], b.0[0], t), mix(a.0[1], b.0[1], t)],
            [v[0] / l, v[1] / l],
            mix(a.2, b.2, t),
            mix(a.3, b.3, t),
        )
    };
    let stations: Vec<Station> = (0..n)
        .map(|i| {
            let (a, b, t) = between(i);
            blend(stations[a], stations[b], t)
        })
        .collect();
    let ends: Vec<[f32; 4]> = (0..n)
        .map(|i| {
            let (a, b, t) = between(i);
            let mut e: [f32; 4] = std::array::from_fn(|j| mix(ends[a][j], ends[b][j], t));
            // The crest has lost blocks here and there.
            let lost = crumble(p, salt ^ 0x6b, stations[i].3, 0.0);
            e[3] -= (1.2 * lost * p.bed).min(0.3 * (e[3] - e[1]).max(0.0));
            e
        })
        .collect();
    let weight: Vec<f32> = (0..n)
        .map(|i| {
            let (a, b, t) = between(i);
            mix(weight[a], weight[b], t)
        })
        .collect();
    let tallest_lo = (0..n).map(|i| ends[i][1]).fold(f32::MAX, f32::min);
    let tallest_hi = (0..n).map(|i| ends[i][3]).fold(f32::MIN, f32::max);
    let rock = Cliffs {
        step: p.step / split as f32,
        ..*p
    };
    let relief = bed_relief(&rock, salt, tallest_lo, tallest_hi, length);
    // The columns stand as far apart on the rock as it is drawn: evenly
    // along the strike, a joint's side would hang between two of them.
    let columns = spread(n, |i, t| {
        let (o, out, _, s) = stations[i];
        let y = mix(ends[i][1], ends[i][3], t);
        let [rock, section] = relief(y, s);
        let d = rock + section;
        [o[0] + out[0] * d, o[1] + out[1] * d]
    });
    let (stations, ends, weight): (Vec<Station>, Vec<[f32; 4]>, Vec<f32>) = {
        let next = |i: usize| (i + 1).min(n - 1);
        (
            columns
                .iter()
                .map(|&(i, t)| blend(stations[i], stations[next(i)], t))
                .collect(),
            columns
                .iter()
                .map(|&(i, t)| std::array::from_fn(|j| mix(ends[i][j], ends[next(i)][j], t)))
                .collect(),
            columns
                .iter()
                .map(|&(i, t)| mix(weight[i], weight[next(i)], t))
                .collect(),
        )
    };
    // The face's way out from its middle at height `y` of station `i`
    // (leaning back by the batter), its foot's and its top's.
    let mid = |i: usize| 0.5 * (ends[i][1] + ends[i][3]);
    let wall = |i: usize, y: f32| (mid(i) - y) * lean;

    // The ground: cut to the foot in front of the step, under the apron,
    // and filled to the top behind it. The step lies `back` behind the
    // traced line, so the lattice's ramp across it (a cell either way, on
    // a diagonal) stays behind the rock.
    let region = field.region;
    let (w, h) = (region.columns(), region.rows());
    let [sx, sz] = lattice.spacing;
    let cell = sx.max(sz) as f32;
    // How far the lip may break back.
    let broken = 0.9 * p.bed.min(1.5 * p.relief);
    // The lip leans into the hillside; on fine lattices its setback can
    // exceed the cell diagonal. Leave room for the recessed beds as well.
    let setback = |i: usize| 1.5 * cell + p.relief + broken - wall(i, ends[i][3]);
    let reach_of = |i: usize| {
        let [df, lo, dt, hi] = ends[i];
        let apron = p.talus * (hi - lo);
        let front = df.max(wall(i, lo) + apron / repose) + cell;
        let behind = dt.min(-setback(i)) - 2.0 * cell;
        (apron, front, behind)
    };
    let (mut min, mut max, mut margin) = ([f32::MAX; 2], [f32::MIN; 2], 0.0f32);
    for (i, st) in stations.iter().enumerate() {
        for k in 0..2 {
            min[k] = min[k].min(st.0[k]);
            max[k] = max[k].max(st.0[k]);
        }
        let (_, front, behind) = reach_of(i);
        margin = margin.max(front).max(-behind);
    }
    let first = lattice.position(region.index(0, 0));
    let span = |lo: f32, hi: f32, o: f64, s: f64, count: usize| {
        let a = ((f64::from(lo - margin) - o) / s).floor().max(0.0) as usize;
        let b = (((f64::from(hi + margin) - o) / s).ceil().max(0.0) as usize).min(count - 1);
        a..=b
    };
    for r in span(min[1], max[1], first[1], sz, h) {
        for c in span(min[0], max[0], first[0], sx, w) {
            let i = r * w + c;
            if owned[i] {
                continue;
            }
            let [x, z] = lattice.position(region.index(c, r));
            let q = [x as f32, z as f32];
            let k = (0..n)
                .min_by(|&a, &b| dist(q, stations[a].0).total_cmp(&dist(q, stations[b].0)))
                .unwrap_or(0);
            if weight[k] <= 0.0 {
                continue;
            }
            let (o, out, _, _) = stations[k];
            let d = (q[0] - o[0]) * out[0] + (q[1] - o[1]) * out[1];
            let [_, lo, _, hi] = ends[k];
            let (apron, front, behind) = reach_of(k);
            let back = setback(k);
            let now = field.data[i];
            if weight[k] >= 0.5 && d > -back - 2.0 * cell && d <= 0. {
                walls[i] = walls[i].max(0.0);
            }
            let to = if d > -back && d <= front {
                // Scree from the foot to the apron's toe, thinning out.
                let run = (front - wall(k, lo)).max(1e-3);
                let share = 1.0 - smooth(0.55, 1.0, (d - wall(k, lo)) / run);
                aprons[i] = aprons[i].max(weight[k] * share);
                now.min(lo + (apron - (d - wall(k, lo)).max(0.0) * repose).max(0.0))
            } else if d <= -back && d >= behind {
                now.max(hi)
            } else {
                continue;
            };
            field.data[i] = now + (to - now) * weight[k];
        }
    }
    let field: &Field<f32> = field;
    let ground = |x: f32, z: f32| {
        crate::ground::value(lattice, field, f64::from(x), f64::from(z)).map(|a| a.height)
    };

    // Ease the face into the original terrain at either end.
    let cross = |i: usize, y: f32, limit: f32| -> ([f32; 3], f32) {
        let (o, out, _, _) = stations[i];
        let at = |d: f32| natural(o[0] + out[0] * d, o[1] + out[1] * d).map(|g| g.0);
        let y0 = at(0.0).unwrap_or(y);
        let dir = if y0 > y { 1.0 } else { -1.0 };
        let mut d = 0.0f32;
        // A neighbouring station can pull the smoothed lip above this
        // crest. Never search across the valley for a matching elevation.
        let mut previous = y0;
        while d.abs() <= REACH {
            let Some(yd) = at(d + 0.25 * dir) else { break };
            if (yd - previous) * dir >= 0.0 {
                break;
            }
            previous = yd;
            d += 0.25 * dir;
            if (yd - y) * dir <= 0.0 {
                break;
            }
        }
        let d = d.min(limit);
        let g = at(d).unwrap_or(y);
        ([o[0] + out[0] * d, g - SUNK, o[1] + out[1] * d], d)
    };
    let tallest = (0..n).map(|i| ends[i][3] - ends[i][1]).fold(0.0, f32::max);
    let step = ROW
        .min(p.bed / BLOCK)
        .min(tallest / 3.)
        .max(tallest / (MAX_ROWS - 1) as f32);
    let mut m = CliffMesh {
        layer: p.layer,
        bed: p.bed,
        ..CliffMesh::default()
    };
    // Columns: a skirt under the foot, the face, the roll over the top
    // back into the filled ground.
    let mut previous = 0;
    let mut facing = 0.;
    let mut stands = Vec::new();
    let mut hold = Vec::new();
    for (i, &(o, out, _, s)) in stations.iter().enumerate() {
        let wk = weight[i];
        let [_, lo, _, hi] = ends[i];
        let place = |d: f32, y: f32| [o[0] + out[0] * d, y, o[1] + out[1] * d];
        let lerp = |a: [f32; 3], b: [f32; 3]| {
            [
                a[0] + (b[0] - a[0]) * wk,
                a[1] + (b[1] - a[1]) * wk,
                a[2] + (b[2] - a[2]) * wk,
            ]
        };
        // The face runs down into the ground as it stands. It returns to its
        // line at the lip: a deep recess there would fold the cap over it.
        let stand = |y: f32| {
            let [rock, section] = relief(y, s);
            let worn = |over: f32| smooth(0., over * p.relief + step, hi - y);
            // The broken lip steps back, never past the ground filled behind.
            let lost = p.bed * crumble(p, salt, s, hi - y);
            wall(i, y) + worn(0.8) * rock + worn(0.3) * section - lost.min(broken)
        };
        let mut col = Vec::with_capacity(MAX_ROWS + 5);
        let (foot, mut limit) = cross(i, lo, REACH);
        col.push(lerp(
            [
                foot[0] - out[0] * 0.3,
                foot[1] - 0.6,
                foot[2] - out[1] * 0.3,
            ],
            place(stand(lo) - 0.2, lo - 0.8),
        ));
        for y in elevations(lo, hi, 0., step) {
            let (q, d) = cross(i, y, limit);
            limit = d;
            col.push(lerp(q, place(stand(y), y)));
        }
        // Back over the top: its lip, then the filled ground, then into it.
        let top = stand(hi);
        let back = setback(i);
        for (by, lift) in [
            (top - 0.4, 0.05f32),
            (-(back + 1.0), 0.03),
            (-(back + 2.0), -0.5),
        ] {
            let nat = {
                let d = limit - (top - by).max(0.4);
                let q = place(d, 0.0);
                [
                    q[0],
                    natural(q[0], q[2]).map_or(hi, |g| g.0) - SUNK + lift.min(0.0),
                    q[2],
                ]
            };
            let q = place(by, 0.0);
            let y = if by > -back {
                hi + lift
            } else {
                ground(q[0], q[2]).unwrap_or(hi) + lift
            };
            col.push(lerp(nat, [q[0], y, q[2]]));
        }
        let start = m.positions.len() as u32;
        for (k, v) in col.iter().enumerate() {
            m.positions.push(*v);
            m.uvs.push([s, v[1]]);
            hold.push(if k == 0 || k + 3 >= col.len() {
                0.0
            } else {
                wk
            });
        }
        if i > 0 {
            m.indices.extend_from_slice(&[
                previous,
                start,
                previous + 1,
                previous + 1,
                start,
                start + 1,
            ]);
            let face = stitch(&mut m, previous + 1, start + 1, start - 4);
            for tri in m.indices[face.clone()].as_chunks::<3>().0 {
                let t = face_normal(&m, tri);
                facing += t[0] * out[0] + t[2] * out[1];
            }
            if weight[i - 1].min(wk) >= 0.5 {
                stands.push(face);
            }
        }
        previous = start;
    }
    // Outward winding: flip where the face's middle faces into the rock.
    if facing < 0.0 {
        for t in m.indices.chunks_mut(3) {
            t.swap(1, 2);
        }
    }
    weather(&mut m, &rock, salt, &hold);
    crease(&mut m);
    // The samples the face takes its material from have the rock's slope.
    for tri in stands
        .into_iter()
        .flat_map(|face| m.indices[face].as_chunks::<3>().0)
    {
        let cells = |axis: usize, count: usize| {
            let (mut low, mut high) = (f64::MAX, f64::MIN);
            for &v in tri {
                let at = (f64::from(m.positions[v as usize][2 * axis]) - first[axis])
                    / lattice.spacing[axis];
                let read = at + READ * f64::from(m.normals[v as usize][2 * axis]);
                low = low.min(at).min(read);
                high = high.max(at).max(read);
            }
            low.floor().max(0.) as usize..((high.ceil() + 1.).max(0.) as usize).min(count)
        };
        for r in cells(1, h) {
            for c in cells(0, w) {
                if !owned[r * w + c] {
                    walls[r * w + c] = 90.0 - p.batter;
                }
            }
        }
    }
    Some(m)
}

// Sample the same elevations across the scarp. Stretching a fixed row
// count between uneven banks saws teeth into every ledge.
fn elevations(foot: f32, top: f32, base: f32, step: f32) -> impl Iterator<Item = f32> {
    let first = ((foot - base) / step + 0.35).ceil();
    let interior = (0..MAX_ROWS - 1)
        .map(move |k| base + (first + k as f32) * step)
        .take_while(move |&y| y < top - 0.35 * step);
    [foot].into_iter().chain(interior).chain([top])
}

// Zip adjacent profiles up to their crests, then join the three return
// strips. Only the upright part determines the cliff's outward winding.
fn stitch(m: &mut CliffMesh, mut l: u32, mut r: u32, left_top: u32) -> std::ops::Range<usize> {
    let right_top = m.positions.len() as u32 - 4;
    let start = m.indices.len();
    while l < left_top || r < right_top {
        let advance_left = r == right_top
            || (l < left_top && m.positions[l as usize + 1][1] <= m.positions[r as usize + 1][1]);
        if advance_left {
            m.indices.extend_from_slice(&[l, r, l + 1]);
            l += 1;
        } else {
            m.indices.extend_from_slice(&[l, r, r + 1]);
            r += 1;
        }
    }
    let face = start..m.indices.len();
    for _ in 0..3 {
        m.indices.extend_from_slice(&[l, r, l + 1, l + 1, r, r + 1]);
        l += 1;
        r += 1;
    }
    face
}

fn face_normal(m: &CliffMesh, t: &[u32]) -> og_core::glam::Vec3 {
    let [a, b, c] = [t[0], t[1], t[2]].map(|i| og_core::glam::Vec3::from(m.positions[i as usize]));
    (b - a).cross(c - a)
}

fn normals(m: &mut CliffMesh) {
    let mut normals = vec![[0.0f32; 3]; m.positions.len()];
    for t in m.indices.chunks(3) {
        let nn = face_normal(m, t);
        for &i in t {
            for j in 0..3 {
                normals[i as usize][j] += nn[j];
            }
        }
    }
    m.normals = normals
        .into_iter()
        .map(|v| {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
            [v[0] / l, v[1] / l, v[2] / l]
        })
        .collect();
}

/// The eroded headwall behind a waterfall. The wings follow the banks
/// downstream; the centre retreats under the jet. A resistant spur runs
/// back across the lip into the channel, dividing the approach flow.
pub fn headwall(
    a: &crate::terrain::RiverPoint,
    b: &crate::terrain::RiverPoint,
    layer: u32,
    seed: u32,
    ground: impl Fn(og_core::glam::Vec2) -> f32,
) -> CliffMesh {
    use og_core::glam::Vec2;
    let delta = Vec2::new(b.x - a.x, b.z - a.z);
    let flow = delta.normalize_or(Vec2::X);
    let along = Vec2::new(flow.y, -flow.x);
    let half = a.width * 0.5;
    let core = half + WATER_CLEAR + 0.8;
    let reach = core + (a.bank() + a.level - b.level).clamp(0., 11.);
    let run = delta.length().min(3.);
    let base = b.level - b.depth - 0.3;
    let height = (a.level - base).max(0.2);
    let salt = mix64(u64::from(seed));
    let spur = half * (unit24_of64(salt) - 0.5) * 0.65;
    let p = Cliffs {
        bed: 0.58,
        hard: 0.72,
        joint: 1.15,
        relief: 0.52,
        step: 0.07,
        seed,
        layer: Some(layer),
        slope: 0.,
        height: 0.,
        batter: 0.,
        talus: 0.,
        apron: None,
    };
    let mut m = CliffMesh {
        layer: p.layer,
        bed: p.bed,
        ..Default::default()
    };
    let columns = ((2. * reach / p.step).ceil() as usize)
        .clamp(32, MAX_STATIONS)
        .next_multiple_of(2);
    // Two scours under the divided flow. Their depth is limited by the
    // plunge and channel width, so a small step cannot hollow out its banks.
    let scour = (a.level - b.level).max(0.).min(half * 3.) * 0.16;
    let station = |i: usize| 2. * reach * (i as f32 / columns as f32) - reach;
    // Trace a single contour across the channel and both banks. The
    // downstream toe can stand well past the pool on a winding scarp.
    let mut profile = Vec::with_capacity(columns + 1);
    for i in 0..=columns {
        let x = station(i);
        let origin = Vec2::new(a.x, a.z) + along * x;
        let mut back = -run.max(1.);
        let mut far = run + WATER_CLEAR + a.bank().min(4.) + (x.abs() - core).max(0.) * 0.6;
        let high = ground(origin + flow * back);
        // Beyond the channel the entire scarp may stand above pool level.
        let mid =
            0.5 * (a.level + b.level) + smooth(half, core, x.abs()) * (high - a.level).max(0.);
        // Stop at the first descent, not a second ridge across the ravine.
        let mut low = high;
        let mut d = back;
        while d < far {
            d = (d + 0.25).min(far);
            let h = ground(origin + flow * d);
            if h < low {
                low = h;
                if low < mid - 0.6 {
                    far = d;
                    break;
                }
            }
        }
        let overlap = (high - mid).min(mid - low);
        let edge = 1. - smooth(0., 1.8, reach - x.abs()) * smooth(0., 0.6, overlap);
        if overlap > 0. {
            for _ in 0..10 {
                let d = 0.5 * (back + far);
                if ground(origin + flow * d) > mid {
                    back = d;
                } else {
                    far = d;
                }
            }
        }
        profile.push([back, high, low, edge]);
    }
    // Round short re-entrants across a joint's width. Averaging alone
    // buries the face at a projecting bank, so retain its outer envelope.
    let radius = (2. * p.joint * columns as f32 / (2. * reach)).ceil() as usize;
    let mut rounded: Vec<[f32; 6]> = Vec::with_capacity(columns + 1);
    for i in 0..=columns {
        let mut mean = [0.; 4];
        let mut weight = 0.;
        let mut outer = -run.max(1.);
        let mut rubble = f32::MIN;
        // Each bank is rounded on its own side of the channel.
        let (first, last) = if i < columns / 2 {
            (0, columns / 2)
        } else {
            (columns / 2, columns)
        };
        let start = i.saturating_sub(radius).max(first);
        let end = (i + radius).min(last);
        for (j, &sample) in profile.iter().enumerate().take(end + 1).skip(start) {
            let t = i.abs_diff(j) as f32 / radius as f32;
            let w = 1. - smooth(0., 1., t);
            for (sum, v) in mean.iter_mut().zip(sample) {
                *sum += w * v;
            }
            weight += w;
            outer = outer.max(sample[0] - t * t * p.joint);
            rubble = rubble.max(sample[2]);
        }
        let [back, high, low, edge] = mean.map(|v| v / weight);
        // The envelope must clear the unsmoothed terrain at convex bends.
        let shoulder = (0.5 * (back + outer)).max(profile[i][0] - 0.08) + 0.44;
        let flank = shoulder * (1. - edge) - edge * run.max(1.);
        rounded.push([high, low, edge, rubble, flank, core]);
    }
    // The strike runs along the wall as it turns: across the channel alone,
    // a bank that follows the water would draw out its rock. It is measured
    // from the middle of the channel, so neither bank moves the other's beds.
    let turned = |i: usize, from: f32, to: f32| {
        let bank = smooth(half, half + p.joint, station(i).abs());
        Vec2::new(2. * reach / columns as f32, bank * (to - from)).length()
    };
    for i in columns / 2 + 1..=columns {
        let run = turned(i, rounded[i - 1][4], rounded[i][4]);
        rounded[i][5] = rounded[i - 1][5] + run;
    }
    for i in (0..columns / 2).rev() {
        let run = turned(i, rounded[i + 1][4], rounded[i][4]);
        rounded[i][5] = rounded[i + 1][5] - run;
    }
    let read = |at: f32| -> [f32; 6] {
        let at = at.clamp(0., columns as f32);
        let i = (at as usize).min(columns - 1);
        let t = at - i as f32;
        std::array::from_fn(|k| rounded[i][k] + (rounded[i + 1][k] - rounded[i][k]) * t)
    };
    // The beds run up through the banks, however far above the lip they stand.
    let crown = profile.iter().map(|v| v[1] - a.level).fold(1., f32::max);
    let relief = bed_relief(
        &p,
        salt,
        -height.min(512.),
        crown.min(512.),
        rounded[columns][5],
    );
    let surface = |i: usize, t: f32| {
        let [high, low, .., flank, s] = rounded[i];
        let x = station(i);
        let bank = smooth(half, half + p.joint, x.abs());
        let [rock, section] = relief(low + (high - low) * t - a.level, s);
        [x, bank * (flank + rock + section)]
    };
    // The channel keeps its columns; each wing spaces its own.
    let right = (0..=columns)
        .find(|&i| station(i) >= half)
        .unwrap_or(columns);
    let left = columns - right;
    let mut places = spread(left + 1, surface);
    places.extend((left + 1..right).map(|i| (i, 0.)));
    places.extend(
        spread(columns - right + 1, |i, t| surface(right + i, t))
            .into_iter()
            .map(|(i, t)| (right + i, t)),
    );
    let mut hold = Vec::new();
    let mut previous = 0;
    for (i, &(at, t)) in places.iter().enumerate() {
        let at = at as f32 + t;
        let x = 2. * reach * at / columns as f32 - reach;
        let origin = Vec2::new(a.x, a.z) + along * x;
        let [high, low, edge, rubble, flank, s] = read(at);
        // The upstream section sets the crest. Only blend in the scarp
        // beyond the waterline, even when a high bank stands beside it.
        let bank = smooth(half, half + p.joint, x.abs());
        let rim = smooth(0.72 * half, 1.18 * half, x.abs());
        let rib = 1. - smooth(0.12, 0.46, (x - spur).abs() / half);
        let lip =
            a.level + a.depth * (-0.97 + 1.08 * rib + 0.84 * rim + 0.13 * value(s * 2., 0., salt));
        // Hard caps leave shelves across the approach rather than one
        // inclined plane from the stream bed to the rim.
        let cap = 0.62 * bank + 0.38 * smooth(0.35, 0.57, bank);
        let top = lip + cap * (high - lip - 0.2 - edge);
        let foot = base + bank * (low.min(top - 0.2) - 1.65 - base);
        let place = |d: f32, y: f32, inset: f32| {
            let q = origin + flow * d - along * (x.signum() * inset);
            [q.x, y, q.y]
        };
        let mut crest = 0.;
        let mut crest_inset = 0.;
        let start = m.positions.len() as u32;
        let foot = foot.min(top - 0.1);
        let step = (height / 8.)
            .min(0.065)
            .max((top - foot) / (MAX_ROWS - 1) as f32);
        let strike = |y: f32| s + 0.09 * (y - a.level) + 0.05 * value(s, y, salt ^ 71);
        // Rubble keeps the weather off a wall's toe: no bed there lies
        // hollowed out behind the rock it carries. The channel has none.
        let carried = rubble + 1.3;
        let load = relief(carried - a.level, strike(carried));
        for y in elevations(foot, top, base, step) {
            let t = (y - foot) / (top - foot);
            let below = top - y;
            let meander = 0.09 * value(s * 1.4, below * 0.65, salt ^ 71);
            let joint = strike(y);
            let channel = (x - spur + meander) / half.max(0.01);
            let thalweg = if channel < 0. { -0.51 } else { 0.43 };
            let chute = 1. - smooth(0.05, 0.43, (channel - thalweg).abs());
            let splash = 1. - smooth(0., b.depth.max(0.35), (y - b.level).abs());
            let erosion = smooth(0., 0.38, below) * (1. - bank);
            let cut = scour * erosion * (0.57 * chute + splash * (0.46 + 0.55 * chute));
            // Keep bedding continuous around the turn. On a steep bank
            // the exposed face points into the channel, not downstream.
            let wear = bank * (1. - smooth(half, core, x.abs()));
            let toe = bank * (1. - smooth(rubble + 0.4, carried, y));
            let [rock, section] = relief(y - a.level, joint);
            let rock = rock + toe * (load[0] - 0.12 - rock).max(0.);
            let section = section + toe * (load[1] - section).max(0.);
            let [side, _] = relief(y - a.level, core + x.signum() * half);
            let inset = (wear * (0.08 + side).clamp(0., 0.45) * 0.44).min((x.abs() - half).max(0.));
            let rough = rock + 0.025 * value(joint * 2., y * 8., salt ^ 51);
            // Pin the spill crest, then expose the same beds under the jet
            // as on the banks. The return at the ends sinks below ground.
            // Water undercuts the turn at the weaker beds. At the foot,
            // spread the turn over the bank instead of extruding the lip.
            let turn = bank * (1. - bank) * smooth(0., 0.8, below);
            let bend = bank - turn * (0.4 + 0.35 * value(x, y * 0.84, salt ^ 83));
            let sill = run * (0.03 + rim * (0.73 + 0.18 * value(s, 0., salt)))
                + rough * (0.36 + rim + erosion * (0.26 - 0.34 * chute))
                + (1. - t) * run * (0.54 - 0.25 * rim)
                - cut;
            // The sections of the wall stand clear of the channel's course.
            let wing = flank
                + (1. - edge)
                    * ((1.16 - 0.42 * wear) * rough
                        + (1. - wear) * section
                        + (1. - t) * run * 0.25);
            let lost = bank * (1. - edge) * p.bed * crumble(&p, salt, s, below);
            let d = (1. - bend) * sill + bend * wing - lost.min(0.6);
            crest = d;
            crest_inset = inset;
            m.positions.push(place(d, y, inset));
            m.uvs.push([s, y]);
            // The water has worn its own channel smooth.
            hold.push(bank * (1. - edge));
        }
        for (back, lower) in [(0.32, 0.04), (0.8, 0.52), (1.4, 1.55)] {
            m.positions.push(place(
                crest - back,
                top - lower * a.depth,
                crest_inset * (1. - back / 1.4),
            ));
            m.uvs.push([s, top + back]);
            hold.push(0.);
        }
        if i > 0 {
            stitch(&mut m, previous, start, start - 4);
        }
        previous = start;
    }
    weather(&mut m, &p, salt, &hold);
    crease(&mut m);
    m
}

/// The places of `n` columns, as `(sample, share of the way to the next)`,
/// about evenly far apart over the rock `at` gives at each sample and share
/// of its height. Half the spacing stays even, so no plain wall goes bare.
fn spread(n: usize, at: impl Fn(usize, f32) -> [f32; 2]) -> Vec<(usize, f32)> {
    const LEVELS: usize = 8;
    let mut run = vec![0.0f32; n];
    for level in 0..LEVELS {
        let t = (level as f32 + 0.5) / LEVELS as f32;
        let mut last = at(0, t);
        for (i, sum) in run.iter_mut().enumerate().skip(1) {
            let p = at(i, t);
            *sum += og_core::glam::Vec2::from(p).distance(last.into());
            last = p;
        }
    }
    let even = run.iter().sum::<f32>() / (n - 1) as f32;
    for i in 1..n {
        run[i] = run[i - 1] + run[i] + even;
    }
    let total = run[n - 1].max(1e-6);
    (0..n)
        .map(|k| {
            let want = total * k as f32 / (n - 1) as f32;
            let i = run.partition_point(|&v| v <= want).clamp(1, n - 1) - 1;
            let t = (want - run[i]) / (run[i + 1] - run[i]).max(1e-9);
            (i, t.clamp(0.0, 1.0))
        })
        .collect()
}

/// How far a wall's lip has broken back `below` metres under its top at `s`
/// along the strike, in beds: whole blocks are gone from it, each stepping
/// back bed by bed.
fn crumble(p: &Cliffs, salt: u64, s: f32, below: f32) -> f32 {
    let hash = |a: i64, b: i64| {
        unit24_of64(mix64(
            (a as u64) << 32 ^ (b as u64 & 0xffff_ffff) ^ mix64(salt ^ u64::from(p.seed) ^ 0x51),
        ))
    };
    let u = s / (0.8 * p.joint);
    let k = u.floor() as i64;
    let k = if u - (k as f32) < 0.5 * hash(k, 0) {
        k - 1
    } else {
        k
    };
    let step = 0.45 * p.bed;
    let bed = (below / step + hash(k, 1)).floor();
    let deep = 0.25 + 1.5 * hash(k, 2);
    (deep - 0.4 * bed).max(0.0) * (0.5 + 0.5 * hash(k, 4 + bed as i64))
}

/// Breaks a wall's surface where it stands: slabs half a joint across
/// have come off along its joints, and cracks part those that have not.
/// It is cut in space, not along the strike, so the rock is broken alike
/// whichever way it faces. `hold` is how much of it each vertex takes.
fn weather(m: &mut CliffMesh, p: &Cliffs, salt: u64, hold: &[f32]) {
    use og_core::glam::{Vec2, Vec3};
    normals(m);
    // It comes off the wall square to the wall, not to each ledge and joint
    // on it, or the sides of a corner would be driven through each other.
    let mut out: Vec<Vec3> = m.normals.iter().map(|&n| n.into()).collect();
    for _ in 0..6 {
        let mut sums = out.clone();
        for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| i as usize);
            let sum = out[a] + out[b] + out[c];
            for i in [a, b, c] {
                sums[i] += sum;
            }
        }
        for (n, sum) in out.iter_mut().zip(sums) {
            *n = sum.normalize_or(*n);
        }
    }
    // Level, so every bed keeps its height along the wall.
    for n in &mut out {
        *n = Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
    }
    let salt = mix64(salt ^ u64::from(p.seed) ^ 0x77);
    let size = (0.5 * p.joint).max(3.5 * p.step);
    let (turn_s, turn_c) = og_core::math::sin_cos(unit24_of64(salt) * 1.5);
    let turn = Vec2::new(turn_c, turn_s);
    let scars = |at: Vec3, size: f32, salt: u64| {
        let q = turn.rotate(Vec2::new(at.x, at.z));
        // Slabs lie along the beds, wider than they are thick.
        let q = Vec3::new(q.x, at.y * 1.5, q.y) / size;
        let base = q.floor();
        let mut near = (f32::MAX, 0u64, Vec3::ZERO);
        let mut next = near;
        for k in 0..27 {
            let cell = base + Vec3::new((k % 3) as f32, (k / 3 % 3) as f32, (k / 9) as f32) - 1.0;
            let [x, y, z] = cell.to_array().map(|v| v as i64 as u64 & 0x1f_ffff);
            let id = mix64(x << 42 ^ y << 21 ^ z ^ salt);
            let jitter = |n: u64| unit24_of64(mix64(id ^ n));
            let d = q - cell - Vec3::new(jitter(1), jitter(2), jitter(3));
            // Flat sides, as joints leave.
            let far = d.abs().max_element() + 0.25 * d.length();
            if far < near.0 {
                next = near;
                near = (far, id, d);
            } else if far < next.0 {
                next = (far, id, d);
            }
        }
        let depth = |(_, id, d): (f32, u64, Vec3)| {
            let unit = |n: u64| unit24_of64(mix64(id ^ n));
            let lean = Vec3::new(unit(5), unit(6), unit(7)) - 0.5;
            // Most of a sound face still stands; what has gone left a flat scar.
            smooth(0.45, 0.6, unit(4)) * (0.45 + 0.55 * unit(8)) + 0.6 * lean.dot(d)
        };
        // A scar's side slopes over a column or two: any steeper, the mesh
        // would tear it into teeth.
        let gap = next.0 - near.0;
        let share = 0.5 + 0.5 * smooth(0.0, 0.3, gap);
        depth(near) * share + depth(next) * (1.0 - share) + 0.2 * (1.0 - smooth(0.0, 0.24, gap))
    };
    let depth = 0.42 * p.relief;
    for ((v, n), &hold) in m.positions.iter_mut().zip(&out).zip(hold) {
        if hold <= 0.0 {
            continue;
        }
        let at = Vec3::from(*v);
        // Some of a wall is sound, some shattered.
        let sound = value((at.x + at.z) / 2.3, at.y / 1.9, salt ^ 3)
            + 0.6 * value((at.x - at.z) / 1.1, at.y / 0.9, salt ^ 4);
        let broken = 0.35 + 0.65 * smooth(-0.3, 0.5, sound);
        let cut =
            scars(at, size, salt) + 0.3 * smooth(0.0, 0.6, sound) * scars(at, 0.5 * size, salt ^ 9);
        *v = (at - *n * (hold * broken * depth * cut)).to_array();
    }
}

fn crease(m: &mut CliffMesh) {
    // Hard breaks split shading only. A smooth turn across the shoulder
    // still shares its normal, and both sides retain the same position.
    use og_core::math::crease::{crease_cos, crease_groups};
    let tris = m.indices.as_chunks::<3>().0;
    let faces: Vec<_> = tris.iter().map(|t| face_normal(m, t).as_dvec3()).collect();
    let groups = crease_groups(
        tris,
        &faces,
        &vec![[0; 3]; tris.len()],
        m.positions.len(),
        crease_cos(0.84),
    );
    let count = groups.iter().flatten().copied().max().unwrap_or(0) as usize + 1;
    let mut positions = vec![[0.; 3]; count];
    let mut uvs = vec![[0.; 2]; count];
    for (group, &source) in groups.iter().flatten().zip(&m.indices) {
        positions[*group as usize] = m.positions[source as usize];
        uvs[*group as usize] = m.uvs[source as usize];
    }
    m.positions = positions;
    m.uvs = uvs;
    m.indices = groups.into_iter().flatten().collect();
    normals(m);
}

/// The joints of a wall `length` metres long, as `(place, bounds a section)`.
/// Faults some 2 to 6 joints apart part it into sections, and joints of
/// log-normal spacing part a section into panels. One list holds both, so no
/// joint falls beside another and cuts the rock between them to a blade.
fn joints(p: &Cliffs, length: f32, unit: impl Fn(i64, i64) -> f32) -> Vec<(f32, bool)> {
    let margin = 16.0 * p.joint;
    let mut at = -margin - unit(0, -12) * p.joint;
    let mut joints = Vec::new();
    while at < length + margin {
        let k = joints.len() as i64;
        let end = at + p.joint * (1.8 + 4.2 * unit(k, -11));
        joints.push((at, true));
        loop {
            let k = joints.len() as i64;
            at += p.joint * og_core::math::exp(1.5 * unit(k, -15));
            if at > end - p.joint {
                break;
            }
            joints.push((at, false));
        }
        at = end;
    }
    joints.push((at, true));
    joints
}

/// How far the rock of a wall `length` metres long stands out (m), from its
/// height and its place along the strike: the blocks and beds, then the
/// section of wall they belong to.
///
/// A wall parts at three scales, each inside the last. Sections between
/// faults step forward and back, and some have lost their front down to a
/// bedding plane. Panels between the joints open in a package of beds turn
/// their own faces. Blocks part a panel bed by bed.
fn bed_relief(
    p: &Cliffs,
    salt: u64,
    tallest_lo: f32,
    tallest_hi: f32,
    length: f32,
) -> impl Fn(f32, f32) -> [f32; 2] + '_ {
    let strata = Strata::new(
        p,
        tallest_lo - 4.0 * p.bed - 2.0,
        tallest_hi + 4.0 * p.bed + 2.0,
    );
    let hash = move |a: i64, b: i64| {
        unit24_of64(mix64(
            (a as u64) << 32 ^ (b as u64 & 0xffff_ffff) ^ mix64(salt ^ u64::from(p.seed)),
        ))
    };
    let joints = joints(p, length, hash);
    // The bed lines wave along the strike: a bed is never a ruled line.
    let wave_amp = 0.35 * p.bed;
    let lean = (hash(0, -17) - 0.5) * 0.3;
    move |y: f32, s: f32| {
        // Joints lean together and wander up the face.
        let u = s + lean * y + 0.16 * p.joint * value(s / 3.1, y / 1.7, salt ^ 41);
        let last = joints.len() - 1;
        let k = joints.partition_point(|j| j.0 <= u).clamp(1, last) - 1;
        let start = (0..=k).rev().find(|&j| joints[j].1).unwrap_or(0);
        let end = (k + 1..last).find(|&j| joints[j].1).unwrap_or(last);
        // The beds of two sections step up or down across their fault by up
        // to a bed's thickness, sheared over a few decimetres.
        let into = (u - joints[start].0).min(joints[end].0 - u);
        let other = if u - joints[start].0 < joints[end].0 - u {
            (0..start).rev().find(|&j| joints[j].1).unwrap_or(0)
        } else {
            end
        };
        let across = 0.5 * (1.0 - smooth(0.0, 0.18, into));
        let throw = |k: usize| (hash(k as i64, -13) - 0.5) * 2.0 * p.bed;
        let lift = throw(start) + (throw(other) - throw(start)) * across;
        let yw = y
            + lift
            + wave_amp
                * (0.65 * value(s / 13.0, 0.5, salt ^ 21) + 0.35 * value(s / 4.7, 1.5, salt ^ 22));
        let (bed, f, thick, hard_share, stand_bed) = strata.at(yw);
        // Each bed's own boundary wanders a little along the strike, so its
        // underside is never one ruled line.
        let f =
            (f + 0.12 * value(s / 5.3, bed as f32 * 0.37, salt ^ 31) * (p.bed / thick).min(2.0))
                .clamp(0.0, 1.0);
        // Joints pass through a package of one to four beds and stop.
        let package = (bed - 3..=bed)
            .rev()
            .find(|&b| hash(b, -30) < 0.45)
            .unwrap_or(bed - 3);
        let section = |k: usize| {
            // One section forward, the next back, none as far as another.
            let ahead = joints[..k].iter().filter(|j| j.1).count() % 2 == 0;
            let front = hash(k as i64, -14) + if ahead { 1.7 } else { 0.0 };
            // The front of a section falls away between two bedding planes.
            let gone = hash(k as i64, bed.div_euclid(5) ^ -31) < 0.3;
            if gone { (front - 1.5).max(-0.4) } else { front }
        };
        let stands = section(start) + (section(other) - section(start)) * across;

        // The panel: the rock between the nearest joints open in its package.
        let open = |j: usize| {
            joints[j].1 || hash(j as i64, package ^ -23) < 0.3 + 0.6 * hash(j as i64, -24)
        };
        let left = (start..=k).rev().find(|&j| open(j)).unwrap_or(start);
        let right = (k + 1..=end).find(|&j| open(j)).unwrap_or(end);
        // It stands and turns as one, whatever beds it holds.
        let facet = |left: usize, right: usize, u: f32| {
            let id = left as i64;
            let middle = 0.5 * (joints[left].0 + joints[right].0);
            let turn = (hash(id, package ^ -20) - 0.5) * 0.9 * (u - middle) / p.joint;
            0.1 + 0.9 * hash(id, package ^ -19) + turn.clamp(-0.5, 0.5)
        };
        let (from, to) = (joints[left].0, joints[right].0);
        let near_left = u - from < to - u;
        let distance = (u - from).min(to - u);
        // The panel over the nearer joint. One open joint further decides it.
        let beyond = if near_left {
            let l = (0..left).rev().find(|&j| open(j)).unwrap_or(0);
            facet(l, left, from)
        } else {
            let r = (right + 1..=last).find(|&j| open(j)).unwrap_or(last);
            facet(right, r, to)
        };
        let joint = if near_left { left } else { right } as i64;
        let edge = if near_left { from } else { to };
        // A joint lies behind both its panels: one that stood out past the
        // farther would edge it with a fin.
        let depth = 0.12 + 0.5 * hash(joint, package ^ -26) * smooth(0.0, 0.5, f + 0.3);
        let seam = facet(left, right, edge).min(beyond) - depth;
        // Under two columns, a joint leaning across them would tear into teeth.
        let least = 2.0 * p.step;
        let width = least.max(0.05 + 0.16 * hash(joint, package ^ -22));
        let rim = smooth(0.0, width, distance);
        let mass = seam + (facet(left, right, u) - seam) * rim;

        // The blocks of a bed share its panel's joints and part it evenly
        // enough to leave none narrower than half its spacing.
        let spacing = p.joint * (0.8 + 0.9 * hash(bed, -8) + 0.4 * (thick / p.bed).min(2.0));
        let count = ((to - from) / spacing).round().max(1.0);
        let at = (u - from) / (to - from) * count;
        let id = bed ^ (left as i64) << 16;
        let cut = |i: f32| {
            if i <= 0.0 || i >= count {
                i.clamp(0.0, count)
            } else {
                i + 0.5 * (hash(id, i as i64 ^ 0x2f) - 0.5)
            }
        };
        let near = at.round();
        let block = (if at < cut(near) { near - 1.0 } else { near }).clamp(0.0, count - 1.0);
        let (lo, hi) = (cut(block), cut(block + 1.0));
        let jf = (at - lo) / (hi - lo);
        // Weak beds break along flat, turned faces as strong ones do, only
        // shallower.
        let face_of = |i: f32, jf: f32| {
            let turn = |salt: i64| hash(id ^ salt << 40, i as i64) - 0.5;
            0.5 * turn(1) + 0.4 * turn(2) * (jf - 0.5) + 0.35 * turn(3) * (f - 0.5)
        };
        let parted = |i: f32| {
            if i <= 0.0 || i >= count {
                face_of(block, jf)
            } else {
                face_of(i - 1.0, 1.0).min(face_of(i, 0.0)) - 0.2
            }
        };
        let i = if jf < 0.5 { block } else { block + 1.0 };
        let metres = jf.min(1.0 - jf) * (hi - lo) * (to - from) / count;
        let gap = if i <= 0.0 || i >= count {
            0.0
        } else {
            1.0 - smooth(0.0, least.max(0.09), metres)
        };
        let broken = face_of(block, jf) * (1.0 - gap) + parted(i) * gap;
        // Now and then a block has broken out from under its nose.
        let fallen = if hash(id, block as i64 ^ 0x51) < 0.14 {
            0.3
        } else {
            1.0
        };

        // A hard bed pinches out along the strike: over tens of metres its
        // resistant share thins to nothing and its ledge dies into the face.
        let pinch = smooth(
            -0.35,
            0.25,
            value(
                s / (18.0 + 30.0 * hash(bed, -5)),
                bed as f32 * 0.61,
                salt ^ 33,
            ),
        );
        let hard_share = hard_share * pinch;
        // The hard upper share stands out with a weathered, rounded nose
        // (its corners worn back over some 0.3 m, more on thin beds) and a
        // slight undercut; the soft rock under it is recessed.
        let edge = (0.3 / thick).clamp(0.08, 0.35);
        let lo_edge = 1.0 - hard_share;
        let nose = smooth(lo_edge - edge, lo_edge + edge, f);
        let round = {
            // A quarter circle into the top: the bed's last `edge` of height
            // rolls back rather than ending square.
            let t = ((f - (1.0 - edge)) / edge).clamp(0.0, 1.0);
            (1.0 - t * t).sqrt()
        };
        let hard = nose * (0.75 + 0.25 * round) * (1.0 - 0.25 * smooth(1.0 - edge, 1.0, f));
        let stand = 0.45 + 0.55 * hash(id, block as i64);
        // The soft beds recess as far as they are weak, each its own.
        let recess = 1. - smooth(0., 0.24, f);
        let soft = -(0.13 + 0.32 * recess) * (1.0 - hard) * (0.35 + hash(bed, -9));
        // Weather has yet to open the beds of a massive panel, so no ledge
        // runs the length of a wall.
        let opened = smooth(0.15, 0.75, hash(left as i64, package ^ -32));
        let opened = 1.0 + (0.45 + 0.55 * opened - 1.0) * rim;
        let bedding = opened * (stand_bed * hard * stand * fallen * (1.0 - 0.45 * gap) + soft);
        // Buttresses and gullies metres wide, so the wall's line wanders.
        let broad =
            value(s / 7.0, y / 9.0, salt ^ 3) * 0.35 + value(s / 19.0, y / 23.0, salt ^ 5) * 0.25;
        // Fine roughness, a weathered surface rather than a cast one.
        let fine = value(s * 1.7, y * 1.9, salt) * 0.08
            + value(s * 4.3, y * 3.7, salt ^ 9) * 0.04
            + value(s * 11.0, y * 9.0, salt ^ 13) * 0.015;
        let out = 0.9 * bedding + mass + broken * rim + broad;
        // A block hung far past the bed under it breaks off.
        let out = out.min(1.0 + 0.3 * (out - 1.0));
        [p.relief * out + fine * p.relief.max(0.2), p.relief * stands]
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise in [-1, 1].
fn value(x: f32, y: f32, salt: u64) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let l = |i: f32, j: f32| {
        unit24_of64(mix64(
            ((i as i64 as u64) << 32 ^ (j as i64 as u64 & 0xffff_ffff)) ^ salt,
        )) * 2.0
            - 1.0
    };
    let a = l(x0, y0) + (l(x0 + 1.0, y0) - l(x0, y0)) * sx;
    let b = l(x0, y0 + 1.0) + (l(x0 + 1.0, y0 + 1.0) - l(x0, y0 + 1.0)) * sx;
    a + (b - a) * sy
}
