//! A rock as stone breaks: [`rock`] cuts a block out of bedrock with the
//! exact plane cuts of [`crate::boolean::fracture`], then roughens it along
//! its bedding, so its faces are planes and its edges stay edges.
//!
//! 1. Base polyhedron: an ellipsoid of `size`, as the half-spaces tangent
//!    to it in fifty evenly spread directions (a faceted, convex blank);
//!    `jointed` moves them out towards the box two sets of joints and the
//!    bedding bound, and cuts it to those joints.
//! 2. Anisotropic Voronoi: the blank cut to the Voronoi cell of its centre
//!    among `facets` seeds spread round it, under a metric that stretches
//!    the cells across the bedding, so joints run long across the layers
//!    and short through them (as rock splits along its bedding planes).
//! 3. Cleavage and chipping: cut the top and bottom along bedding planes,
//!    then slice off convex corners with oblique planes.
//! 4. Take `ledges` notches out of the upper layers, each a bedding
//!    plane and a joint face, each retreating further than the one below:
//!    stepped ledges.
//! 5. Bedding noise: the block tessellated linearly (its facets stay put)
//!    and each point moved along the blank's normal by noise squeezed
//!    across the bedding, so the faces carry fine layering, not lumps.
//!
//! In a style ([`Rock::form`]) fewer planes, ledges and chips cut it, its
//! belly stands out over its bed, and with any roundness step 5 gives way
//! to [`round`]: the planes stay flat and their edges are rolled over.
//!
//! Normals split at creases (`crease`, three.js `toCreasedNormals`): the
//! facets shade flat and sharp, the noise's undulation within one smooth.
//! uvs use the dominant projection of each original facet, in metres.
//!
//! Every step is f64 `+ - * /` and `sqrt`, Shewchuk's predicates in the
//! cuts, og-core's noise and its `double` trigonometry: the same bytes on
//! every host.

use std::collections::BTreeMap;

mod round;

use glam::DVec3;
use og_core::Rng;
use og_core::form::Form;
use og_core::math::crease::{crease_cos, crease_groups};
use og_core::math::double;

use crate::boolean::csg::{CsgOp, csg};
use crate::boolean::fracture::{self, BOUNDS, Plane, box_uv};
use crate::generators::{Mesh, Placement};
use crate::tessellate::tessellate_mesh;

/// What [`rock`] makes. Sizes are metres; shares are of the rock's size.
#[derive(Clone, Debug, PartialEq)]
pub struct Rock {
    /// The ellipsoid the blank is cut from: full width, height and depth.
    pub size: DVec3,
    pub seed: u32,
    /// How square two sets of joints have cut it, 0..1: 0 the ellipsoid, 1
    /// a box whose sides stand on the bedding.
    pub jointed: f64,
    /// Voronoi neighbours round the centre (each a candidate joint face).
    pub facets: u32,
    /// How much shorter the cells are through the bedding than across it,
    /// 0..1: 0 is isotropic, 0.8 slabby.
    pub anisotropy: f64,
    /// The bedding's tilt against the blank's axes, radians, and its
    /// azimuth (the rock rests on its bottom bed, the bedding level).
    pub dip: f64,
    pub strike: f64,
    /// Stepped ledges in the upper layers.
    pub ledges: u32,
    /// How far the deepest ledge cuts in, as a share of the rock's width.
    pub ledge_depth: f64,
    /// Chips taken off its edges and corners.
    pub chips: u32,
    /// The largest chip's size, as a share of the rock's least size.
    pub chip_size: f64,
    /// The bedding noise's height, as a share of the rock's least size.
    pub relief: f64,
    /// Linear tessellation levels before the noise (four times the
    /// triangles each).
    pub detail: u32,
    /// Normals split where faces meet at more than this, radians.
    pub crease: f64,
    /// The style it is drawn in; [`Form::LIFE`]: as the rest says.
    pub form: Form,
}

impl Default for Rock {
    fn default() -> Self {
        Rock {
            size: DVec3::new(1.0, 0.7, 0.9),
            seed: 1,
            jointed: 0.0,
            facets: 14,
            anisotropy: 0.5,
            dip: 0.15,
            strike: 0.0,
            ledges: 2,
            ledge_depth: 0.3,
            chips: 10,
            chip_size: 0.18,
            relief: 0.025,
            detail: 3,
            crease: 0.6,
            form: Form::LIFE,
        }
    }
}

/// The most of each count [`rock`] takes.
pub const MAX_FACETS: u32 = 64;
pub const MAX_LEDGES: u32 = 8;
pub const MAX_CHIPS: u32 = 64;
pub const MAX_DETAIL: u32 = 5;

/// A rock as [`Rock`] says, centred on the origin, resting at y 0 on its
/// bottom bed (the bedding level; `dip` and `strike` turn the blank, its
/// joints and its ledges against it). Refused for a size that is not positive, a count
/// past its limit or shares outside 0..1.
pub fn rock(r: &Rock) -> Result<Mesh, String> {
    if !(r.size.is_finite() && r.size.min_element() > 0.0) {
        return Err(format!("size must be positive, got {}", r.size));
    }
    let share = |v: f64, what: &str| {
        if (0.0..=1.0).contains(&v) {
            Ok(())
        } else {
            Err(format!("{what} is a share, 0..1; got {v}"))
        }
    };
    share(r.jointed, "jointed")?;
    share(r.anisotropy, "anisotropy")?;
    share(r.ledge_depth, "ledgeDepth")?;
    share(r.chip_size, "chipSize")?;
    share(r.relief, "relief")?;
    if r.facets > MAX_FACETS
        || r.ledges > MAX_LEDGES
        || r.chips > MAX_CHIPS
        || r.detail > MAX_DETAIL
    {
        return Err(format!(
            "a rock takes at most {MAX_FACETS} facets, {MAX_LEDGES} ledges, {MAX_CHIPS} chips and detail {MAX_DETAIL}"
        ));
    }
    if !(r.dip.is_finite() && r.strike.is_finite() && r.crease.is_finite() && r.crease >= 0.0) {
        return Err("dip, strike and crease must be finite (crease 0 or more)".into());
    }
    let form = r.form;
    // A plane more or less reads from afar: these go sooner than the rest.
    let few = |n, least| form.count(form.count(n, least), least);
    let styled = Rock {
        facets: few(r.facets, 5),
        ledges: form.count(r.ledges, 1),
        chips: form.count(r.chips, 2),
        relief: r.relief * (1.0 - form.simplicity),
        detail: form.count(r.detail, 0),
        ..r.clone()
    };
    let r = &styled;
    let mut rng = Rng::new(r.seed);
    let mut f = move || rng.next_f64();
    let half = r.size * 0.5;
    let least = r.size.min_element();
    // The bedding frame: `up` through the layers, `along` and `across` in them.
    let (ds, dc) = double::sin_cos(r.dip);
    let (ss, sc) = double::sin_cos(r.strike);
    let up = DVec3::new(ds * sc, dc, ds * ss).normalize();
    let along = DVec3::new(-ss, 0.0, sc).cross(up).normalize();
    let across = up.cross(along);
    let (lo, hi) = (-r.size * 1.5, r.size * 1.5);
    // The joints' own frame: the size's level axes, square to the bedding.
    let wide = (DVec3::X - up * up.x).normalize();
    let deep = wide.cross(up);
    // How much further out than the ellipsoid's its plane facing `n` lies.
    let square = |n: DVec3| {
        if r.jointed == 0.0 {
            return 1.0;
        }
        let sides = DVec3::new(n.dot(wide), n.dot(up), n.dot(deep)).abs();
        1.0 + r.jointed * (sides.dot(half) / (n * half).length() - 1.0)
    };

    // 1. The blank: planes tangent to the ellipsoid, in a Fibonacci spread
    // of directions, each pushed in by up to a tenth for irregular facets.
    let mut planes: Vec<Plane> = Vec::new();
    let blank = few(50, 8);
    for k in 0..blank {
        let y = 1.0 - 2.0 * (f64::from(k) + 0.5) / f64::from(blank);
        let ring = (1.0 - y * y).max(0.0).sqrt();
        let (s, c) = double::sin_cos(f64::from(k) * 2.399_963_229_728_653);
        let d = DVec3::new(c * ring, y, s * ring);
        // The tangent plane of the ellipsoid where its normal is d.
        let n = (d * half).normalize();
        let reach = (n * half).length() * square(n);
        planes.push(Plane {
            normal: n,
            d: reach * (0.9 + 0.1 * f()),
            tag: BOUNDS,
        });
    }
    // 2. The centre's anisotropic Voronoi cell: neighbours on a shell, the
    // metric short through the bedding.
    let metric_up = 1.0 + 2.0 * r.anisotropy;
    for _ in 0..r.facets {
        let d = loop {
            let v = DVec3::new(f() * 2.0 - 1.0, f() * 2.0 - 1.0, f() * 2.0 - 1.0);
            let l = v.length_squared();
            if l > 1e-3 && l <= 1.0 {
                break v / l.sqrt();
            }
        };
        let seed = d * half * (1.3 + 0.7 * f());
        // Bisector of 0 and seed under M = diag(across, up · metric, along)
        // in the bedding frame: x · M²s <= |Ms|² / 2.
        let w = |v: DVec3| {
            across * v.dot(across) + up * (v.dot(up) * metric_up * metric_up) + along * v.dot(along)
        };
        let n = w(seed);
        planes.push(Plane {
            normal: n.normalize(),
            d: 0.5 * seed.dot(n) / n.length() * square(n.normalize()),
            tag: BOUNDS,
        });
    }
    // Its joints: each side a few degrees off square, by a stream of its own.
    if r.jointed > 0.0 {
        let mut rng = Rng::new(r.seed ^ 0x2f6b_90c5);
        let mut off = |by: f64| by * (2.0 * rng.next_f64() - 1.0);
        for (side, reach) in [(wide, half.x), (deep, half.z)] {
            for side in [side, -side] {
                let n = side + up * off(0.08) + up.cross(side) * off(0.12);
                planes.push(Plane {
                    normal: n.normalize(),
                    d: reach * (0.93 + off(0.07)),
                    tag: BOUNDS,
                });
            }
        }
    }
    // A pushed one stands on its belly: what would turn in under it goes out.
    for p in &mut planes {
        let under = (-p.normal.dot(up)).max(0.0);
        p.d *= 1.0 + form.push(0.0, 1.5) * under;
    }
    if form.exaggeration > 0.0 {
        for (side, reach) in [(DVec3::X, half.x), (DVec3::Z, half.z)] {
            planes.extend([side, -side].map(|normal| Plane {
                normal,
                d: reach,
                tag: BOUNDS,
            }));
        }
    }
    // 3. Cleavage: flat beds top and bottom.
    let extent = |n: DVec3| (n * half).length();
    let top = extent(up) * (0.72 + 0.12 * f());
    let bottom = extent(up) * (0.8 + 0.12 * f());
    planes.push(Plane::through(up * top, up, BOUNDS));
    planes.push(Plane::through(-up * bottom, -up, BOUNDS));
    let mut m = fracture::convex(&planes, lo, hi, 1.0)
        .ok_or("the rock's planes keep nothing: give it a larger size or fewer facets")?;
    if r.chips > 0 && r.chip_size > 0.0 {
        chip_corners(&m, &mut planes, r, least);
        m = fracture::convex(&planes, lo, hi, 1.0).ok_or("chips removed the entire rock")?;
    }
    // Ledges: each a bedding plane higher than the last and a joint face
    // retreating further, the notch above and outside both removed.
    let face = {
        let (s, c) = double::sin_cos(f() * core::f64::consts::TAU);
        (across * c + along * s).normalize()
    };
    let width = extent(face);
    let mut notches = Vec::new();
    for k in 0..r.ledges {
        let t = (f64::from(k) + 0.5 + 0.4 * (f() - 0.5)) / f64::from(r.ledges);
        let level = -bottom + (top + bottom) * (0.35 + 0.55 * t);
        let back = width * (1.0 - r.ledge_depth * (f64::from(k) + 1.0) / f64::from(r.ledges));
        // The joint face leans a little from the face direction.
        let n = (face + up * (0.3 * (f() - 0.5)) + across.cross(face) * (0.3 * (f() - 0.5)))
            .normalize();
        let notch = [
            Plane::through(up * level, -up, BOUNDS),
            Plane::through(n * back, -n, BOUNDS),
        ];
        if form.roundness > 0.0 {
            notches.push(notch);
            continue;
        }
        if let Some(cut) = fracture::convex(&notch, lo, hi, 1.0) {
            m = subtract(&m, &cut)?;
        }
    }
    if form.roundness > 0.0 {
        return round::worn(&planes, &notches, (half, up), form)
            .ok_or_else(|| "the rock's planes keep nothing: give it a larger size".into());
    }
    // 5. Bedding noise over the tessellated block.
    let mut welded = weld(&m);
    let mut fine = if r.detail > 0 && r.relief > 0.0 {
        balance_facets(&mut welded);
        // Wear at the first split so increasing detail refines the same
        // shoulders instead of making the bevel narrower each time.
        let mut coarse = tessellate_mesh(&welded, 1);
        wear(&mut coarse, least * r.relief.min(0.07));
        tessellate_mesh(&coarse, r.detail - 1)
    } else {
        tessellate_mesh(&welded, r.detail)
    };
    let amount = least * r.relief;
    let squeeze = DVec3::new(2.5, 9.0, 2.5) / least;
    for p in &mut fine.positions {
        let q = DVec3::from(p.map(f64::from));
        // On a thin chip the two faces can be closer than the relief.
        // A continuous direction field keeps them moving together.
        let n = (q / (half * half)).normalize_or_zero();
        let b = DVec3::new(q.dot(across), q.dot(up), q.dot(along)) * squeeze;
        let mut h = 0.0;
        let mut w = 1.0;
        let mut freq = 1.0;
        for o in 0..4u32 {
            let s = r.seed.wrapping_mul(0x9e37_79b9).wrapping_add(o);
            h += w * f64::from(og_core::noise::perlin3(
                s,
                (b.x * freq) as f32,
                (b.y * freq) as f32,
                (b.z * freq) as f32,
            ));
            w *= 0.35;
            freq *= 2.07;
        }
        *p = (q + n * (amount * h)).as_vec3().to_array();
    }
    rest(&mut fine, up);
    Ok(shade(&fine, r.crease, r.detail))
}

/// Turns `m`, whose bedding faces `up`, to lie level, its bottom bed at y 0.
fn rest(m: &mut Mesh, up: DVec3) {
    // Rest it on its bottom bed, the broadest flat face it has: turned so
    // the bed faces straight down, then stood on it. Stood on its lowest
    // point instead, a dipped bed left the rest of the base in the air
    // (the cliff-block slab hovered a hand's width off the meadow at its
    // up-dip end).
    let turn = glam::DQuat::from_rotation_arc(up, DVec3::Y);
    for p in &mut m.positions {
        *p = (turn * DVec3::from(p.map(f64::from))).as_vec3().to_array();
    }
    let base = m
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::INFINITY, f32::min);
    for p in &mut m.positions {
        p[1] -= base;
    }
}

fn subtract(a: &Mesh, b: &Mesh) -> Result<Mesh, String> {
    csg(
        a,
        Placement::default(),
        b,
        Placement::default(),
        CsgOp::Subtract,
    )
}

/// Slice the convex blank before cutting ledges, so a chip cannot cross a
/// recess and hit another wall. The ledges keep their own random stream.
fn chip_corners(m: &Mesh, planes: &mut Vec<Plane>, r: &Rock, least: f64) {
    let mut rng = Rng::new(r.seed ^ 0x68bc_21eb);
    let mut corners = BTreeMap::new();
    for (p, n) in m.positions.iter().zip(&m.normals) {
        // Positive weights jitter the bisector inside the normal cone.
        let normal = corners.entry(p.map(f32::to_bits)).or_insert(DVec3::ZERO);
        *normal += DVec3::from(n.map(f64::from)) * (0.6 + 0.8 * rng.next_f64());
    }
    let mut candidates: Vec<_> = corners.into_iter().collect();
    for _ in 0..(r.chips as usize).min(candidates.len()) {
        let index = rng.next_u32() as usize % candidates.len();
        let (bits, normal) = candidates.swap_remove(index);
        let at = DVec3::from(bits.map(f32::from_bits).map(f64::from));
        let n = normal.normalize_or_zero();
        // For every point q of the convex hull, n·(at-q) >= slope*|at-q|:
        // it holds at the vertices and extends by the triangle inequality.
        // Thus the entire removed cap fits inside a ball, with no box faces.
        let slope = m.positions.iter().fold(1.0_f64, |s, p| {
            let delta = at - DVec3::from(p.map(f64::from));
            if delta == DVec3::ZERO {
                s
            } else {
                s.min(n.dot(delta.normalize()))
            }
        });
        let radius = least * r.chip_size * (0.125 + 0.375 * rng.next_f64() * rng.next_f64());
        let depth = (radius * slope).min(0.5 * n.dot(at));
        if depth > least * 1e-6 {
            planes.push(Plane::through(at - depth * n, n, BOUNDS));
        }
    }
}

/// One vertex per distinct position (the cuts leave one per face).
fn weld(m: &Mesh) -> Mesh {
    let mut ids: BTreeMap<[u32; 3], u32> = BTreeMap::new();
    let mut out = Mesh::default();
    for &i in &m.indices {
        let p = m.positions[i as usize];
        let next = out.positions.len() as u32;
        let id = *ids.entry(p.map(f32::to_bits)).or_insert_with(|| {
            out.positions.push(p);
            next
        });
        out.indices.push(id);
    }
    out
}

/// A fan from a chipped corner leaves long, thin triangles. Their midpoint
/// samples turn even smooth relief into stripes. Shorten only interior
/// diagonals of convex, planar quads, leaving every joint edge intact.
fn balance_facets(mesh: &mut Mesh) {
    let at = |i: u32| DVec3::from(mesh.positions[i as usize].map(f64::from));
    let tris = mesh.indices.as_chunks_mut::<3>().0;
    for _ in 0..8 {
        let mut edges = BTreeMap::new();
        let mut changed = false;
        for i in 0..tris.len() {
            let [a, b, c] = tris[i];
            for (u, v, p) in [(a, b, c), (b, c, a), (c, a, b)] {
                if let Some((j, q)) = edges.remove(&(v, u)) {
                    let [x, y, z, w] = [u, v, p, q].map(at);
                    if z.distance_squared(w) >= x.distance_squared(y) {
                        continue;
                    }
                    let n = (y - x).cross(z - x).normalize_or_zero();
                    let other = (x - y).cross(w - y).normalize_or_zero();
                    if n.dot(other) < 0.999999
                        || (w - z).cross(y - z).dot(n) <= 0.
                        || (z - w).cross(x - w).dot(n) <= 0.
                    {
                        continue;
                    }
                    // Discard stale edges after changing either triangle.
                    for k in [i, j] {
                        let [a, b, c] = tris[k];
                        for e in [(a, b), (b, c), (c, a)] {
                            edges.remove(&e);
                        }
                    }
                    tris[i] = [p, q, v];
                    tris[j] = [q, p, u];
                    changed = true;
                    break;
                }
                edges.insert((u, v), (i, p));
            }
        }
        if !changed {
            break;
        }
    }
}

/// Remove positive curvature only. Projecting the one-ring displacement
/// onto the normal leaves flat beds and recessed joint floors in place.
fn wear(mesh: &mut Mesh, limit: f64) {
    let normals = smooth_normals(mesh);
    let mut ring = vec![(DVec3::ZERO, 0u32, limit); mesh.positions.len()];
    for tri in mesh.indices.as_chunks::<3>().0 {
        // Boolean cuts leave slivers. Keep each corner within a quarter
        // of the shortest altitude so wear cannot invert a triangle.
        let [a, b, c] = tri.map(|i| DVec3::from(mesh.positions[i as usize].map(f64::from)));
        let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
        let altitude = (b - a).cross(c - a).length() / longest;
        for i in 0..3 {
            let (sum, count, cap) = &mut ring[tri[i] as usize];
            *sum += DVec3::from(mesh.positions[tri[(i + 1) % 3] as usize].map(f64::from));
            *count += 1;
            *cap = cap.min(0.25 * altitude);
        }
    }
    for ((p, n), (sum, count, cap)) in mesh.positions.iter_mut().zip(normals).zip(ring) {
        let q = DVec3::from(p.map(f64::from));
        let depth = (q - sum / f64::from(count)).dot(n);
        *p = (q - n * (0.7 * depth).clamp(0.0, cap)).as_vec3().to_array();
    }
}

/// Each vertex's area-weighted normal.
fn smooth_normals(m: &Mesh) -> Vec<DVec3> {
    let at = |i: u32| DVec3::from(m.positions[i as usize].map(f64::from));
    let mut sum = vec![DVec3::ZERO; m.positions.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let n = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0]));
        for &v in t {
            sum[v as usize] += n;
        }
    }
    sum.into_iter().map(|n| n.normalize_or_zero()).collect()
}

/// The welded mesh split at creases and box-projection seams: per corner
/// its crease group's normal and its face's projected uv.
fn shade(m: &Mesh, crease: f64, detail: u32) -> Mesh {
    let tris: Vec<[u32; 3]> = m.indices.as_chunks::<3>().0.to_vec();
    let at = |i: u32| DVec3::from(m.positions[i as usize].map(f64::from));
    let face: Vec<DVec3> = tris
        .iter()
        .map(|t| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])))
        .collect();
    // Corners projecting along different axes never share a vertex.
    let axis = |n: DVec3| {
        let a = n.abs();
        if a.x >= a.y && a.x >= a.z {
            0
        } else if a.y >= a.z {
            1
        } else {
            2
        }
    };
    // Midpoint splits keep a facet's descendants together. Choose one
    // chart for the whole facet so bedding relief cannot alternate UVs
    // on adjacent slivers. Reproject only where it would stretch > 2x.
    let mut keys = Vec::with_capacity(face.len());
    for patch in face.chunks(1 << (2 * detail)) {
        let chart = axis(patch.iter().copied().sum());
        for &n in patch {
            let projected = n[chart];
            let key = if 4.0 * projected * projected < n.length_squared() {
                axis(n)
            } else {
                chart
            };
            keys.push([key as u32; 3]);
        }
    }
    let groups = crease_groups(&tris, &face, &keys, m.positions.len(), crease_cos(crease));
    let count = groups
        .iter()
        .flatten()
        .map(|&g| g as usize + 1)
        .max()
        .unwrap_or(0);
    let mut sum = vec![DVec3::ZERO; count];
    let mut source = vec![0u32; count];
    let mut dir = vec![DVec3::Y; count];
    for (((t, g), n), key) in tris.iter().zip(&groups).zip(&face).zip(keys) {
        for k in 0..3 {
            sum[g[k] as usize] += *n;
            source[g[k] as usize] = t[k];
            dir[g[k] as usize] = DVec3::AXES[key[k] as usize];
        }
    }
    let mut out = Mesh::default();
    for g in 0..count {
        let p = at(source[g]);
        out.positions.push(p.as_vec3().to_array());
        let n = sum[g].normalize_or(DVec3::Y);
        out.normals.push(n.as_vec3().to_array());
        out.uvs.push(box_uv(p, dir[g], 1.0));
    }
    out.indices = groups.iter().flatten().copied().collect();
    out
}
