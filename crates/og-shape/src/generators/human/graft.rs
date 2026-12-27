//! Fit a moving inner face to a textured head. Coordinates are metres about
//! the nose, +Z towards the viewer. Keep the source's outer silhouette.
use super::{Model, Part, contact, parts};
use crate::mesh::tree::closest_on_triangle;
use glam::{DVec2, DVec3};
use og_core::math::double::{exp, sin};
use std::collections::{BTreeMap, BTreeSet};

/// Radius of the painted iris in the spherical eye UV map.
pub const IRIS_RADIUS: f64 = 0.151;

/// Bind-pose surface of the source primitive.
pub struct Surface {
    /// Relative to the bridge's reference frame.
    pub points: Vec<DVec3>,
    /// Original vertex order, including UV seams.
    pub triangles: Vec<[u32; 3]>,
    /// Original UVs.
    pub uv: Vec<[f64; 2]>,
    /// Original joint palette indices.
    pub joints: Vec<[u16; 4]>,
    /// Original weights.
    pub weights: Vec<[f32; 4]>,
    /// Head joint, followed by the two new palette entries.
    pub bones: [u16; 3],
}

/// Lids (outside, inside, top, bottom per eye), nose, lips (ends and seal), chin.
pub type Marks = [DVec2; 13];

/// A replacement for one primitive. Outer skin keeps the old material.
pub struct Patch {
    /// New surfaces, in the same frame as the input.
    pub parts: Vec<Part>,
    /// Names shared by all surfaces.
    pub names: Vec<String>,
    /// Left and right eye pivots.
    pub eyes: [DVec3; 2],
    /// Measured on the two lids at rest and closed, metres.
    pub clearance: f64,
}

fn sq(x: f64) -> f64 {
    x * x
}

/// Project an input point onto the common front texture.
pub fn uv(p: DVec3) -> [f64; 2] {
    [0.5 + p.x / 0.256, 0.5 - p.y / 0.256]
}

// Frontmost edge at half-millimetre intervals in the side view. A frontal
// projection alone cannot recover how far the original lips protrude.
fn profile(points: &[DVec3], triangles: &[[u32; 3]]) -> [f64; 513] {
    let mut front = [f64::NEG_INFINITY; 513];
    for &[a, b, c] in triangles {
        for [i, j] in [[a, b], [b, c], [c, a]] {
            let [p, q] = [i, j].map(|k| points[k as usize]);
            let [lo, hi] = [p.y.min(q.y), p.y.max(q.y)]
                .map(|y| (y * 2000. + 256.).ceil().clamp(0., 513.) as usize);
            for (k, z) in front[lo..hi].iter_mut().enumerate() {
                let y = ((lo + k) as f64 - 256.) / 2000.;
                *z = z.max(p.z + (q.z - p.z) * (y - p.y) / (q.y - p.y));
            }
        }
    }
    front
}

fn boundary(ts: &[[u32; 3]]) -> BTreeSet<[u32; 2]> {
    let mut edges = BTreeSet::new();
    for &[a, b, c] in ts {
        for [i, j] in [[a, b], [b, c], [c, a]] {
            let e = [i.min(j), i.max(j)];
            if !edges.insert(e) {
                edges.remove(&e);
            }
        }
    }
    edges
}

fn inside(p: &[DVec3], edges: &BTreeSet<[u32; 2]>, q: DVec3) -> bool {
    edges
        .iter()
        .filter(|&&[i, j]| {
            let (a, b) = (p[i as usize], p[j as usize]);
            (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y)
        })
        .count()
        % 2
        == 1
}

// Constrain both contours. Parity, rather than a radius test, keeps concave
// corners of the source cut and leaves the sockets and lips alone.
fn join(
    p: &[DVec3],
    edges: &BTreeSet<[u32; 2]>,
    source_start: usize,
) -> Result<Vec<[u32; 3]>, String> {
    use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
    let mut mesh = ConstrainedDelaunayTriangulation::<Point2<f64>>::new();
    let mut ids = Vec::new();
    let mut handles = BTreeMap::new();
    for &i in edges.iter().flatten() {
        if handles.contains_key(&i) {
            continue;
        }
        let q = p[i as usize];
        let h = mesh
            .insert(Point2::new(q.x, q.y))
            .map_err(|_| "invalid seam vertex")?;
        if h.index() != ids.len() {
            return Err("overlapping face cut; remove occlusion or check landmarks".into());
        }
        ids.push(i);
        handles.insert(i, h);
    }
    for &[i, j] in edges {
        if mesh.try_add_constraint(handles[&i], handles[&j]).len() != 1 {
            let region = if (i as usize) < source_start {
                "fitted rim"
            } else {
                "source cut"
            };
            let [x, y] = uv(p[i as usize]).map(|v| (v * 768.).round() as i32);
            return Err(format!(
                "crossing face contours on {region} near front pixel ({x},{y}); the seam must be a single loop in front view. Check landmarks and remove occlusion or overlapping depth layers at the cut"
            ));
        }
    }
    let mut bridge = Vec::new();
    for f in mesh.inner_faces() {
        let t = f.vertices().map(|v| ids[v.index()]);
        let q = t.map(|i| p[i as usize]).iter().sum::<DVec3>() / 3.;
        if inside(p, edges, q) {
            bridge.push(t)
        }
    }
    if bridge.is_empty() || boundary(&bridge) != *edges {
        return Err("face seam is not closed".into());
    }
    Ok(bridge)
}

/// Fit the model to the supplied frontal landmarks and depth samples. The
/// change in depth at a lip also moves what lies behind it, never projecting
/// the teeth themselves onto the skin.
pub fn fit(
    m: &Model,
    s: &Surface,
    a: Marks,
    visible_iris: [f64; 2],
    depth: impl Fn(DVec3) -> f64,
) -> Result<Patch, String> {
    let centre = a[8];
    let lip = a[11];
    let eye = [(a[2] + a[3]) * 0.5, (a[6] + a[7]) * 0.5];
    let width = eye[1].x - eye[0].x;
    let height = (eye[0].y + eye[1].y) * 0.5 - lip.y;
    if !(0.042..0.09).contains(&width)
        || !(0.043..0.095).contains(&height)
        || !(0.025..0.081).contains(&(a[10].x - a[9].x))
        || !(0.02..0.065).contains(&(lip.y - a[12].y))
        || a.iter().any(|p| !depth(p.extend(0.)).is_finite())
    {
        return Err("uncovered or inconsistent landmarks: check eyes, lip seal and chin against the front view".into());
    }
    for i in [0, 4] {
        if !(0.002..0.021).contains(&(a[i + 2].y - a[i + 3].y))
            || !(0.015..0.045).contains(&(a[i].x - a[i + 1].x).abs())
        {
            return Err("eye landmarks require two open, unobscured lids".into());
        }
    }
    let scale = DVec3::new(
        width / 0.062,
        height / 0.070,
        (width / 0.062).clamp(0.8, 1.15),
    );
    let bits = &m.head_groups.bits;
    let mask = |n| m.head_groups.mask(n);
    let nose = m
        .head
        .iter()
        .enumerate()
        .filter(|(i, _)| bits[*i] & mask("nose_region") != 0)
        .map(|(_, i)| m.template[*i as usize])
        .max_by(|a, b| a.z.total_cmp(&b.z))
        .ok_or("missing nose")?;
    let template: Vec<_> = m
        .head
        .iter()
        .map(|&i| m.template[i as usize] - nose)
        .collect();
    let mut face = contact::Face {
        model: m,
        at: vec![],
        expressions: m.expressions(),
        names: m.shape_names.clone(),
    };
    let index = |n: &str| {
        m.shape_names
            .iter()
            .position(|s| s == n)
            .ok_or_else(|| format!("missing {n}"))
    };
    let jaw = index("jaw_drop")?;
    let lift = [index("upper_lip_raiser_l")?, index("upper_lip_raiser_r")?];
    for by in &mut face.expressions {
        for v in by {
            *v *= scale
        }
    }
    let socket = mask("eye_sockets");
    let exterior = mask("skin_exterior");
    let ball = mask("eye_exteriors");
    let muscle = mask("tongue");
    let sx = scale.x;
    let sy = scale.y;
    for (i, &p) in template.iter().enumerate() {
        let side = usize::from(p.x > 0.);
        let e = eye[side];
        let k = side * 4;
        let mut q = p * scale + centre.extend(0.);
        let dx = p.x.signum() * (p.x.abs() - 0.031);
        let dy = p.y - 0.037;
        let orbit = exp(-sq(dx / 0.025) - sq(dy / 0.019));
        let mouth = exp(-sq(p.x / 0.041) - sq((p.y + 0.033) / 0.023));
        let lobe = if bits[i] & socket != 0 { 1. } else { orbit };
        let half = (a[k].x - a[k + 1].x).abs() / 0.023;
        q.x += lobe * (e.x - centre.x - p.x.signum() * 0.031 * sx + dx * (half - sx));
        q.y +=
            lobe * (e.y - centre.y - 0.034 * sy + dy * ((a[k + 2].y - a[k + 3].y) / 0.0095 - sy));
        q.x += mouth * (lip.x - centre.x + p.x * ((a[10].x - a[9].x) / 0.048 - sx));
        q.y += mouth
            * (lip.y - centre.y
                + 0.033 * sy
                + sq(p.x / 0.024) * ((a[9].y + a[10].y) * 0.5 - lip.y));
        q.y += exp(-sq((p.y + 0.083) / 0.023)) * (a[12].y - centre.y + 0.083 * sy);
        let z = depth(q);
        if z.is_finite() && p.z > -0.08 {
            let direct = if bits[i] & exterior != 0 {
                (1. - 0.92 * orbit).min(1. - 0.95 * mouth)
            } else {
                0.
            };
            let baseline = depth(e.extend(0.)) + 0.032 * scale.z;
            let lip_z = depth(lip.extend(0.)) + 0.012 * scale.z;
            let offset = (baseline * orbit + lip_z * mouth).clamp(-0.015, 0.015);
            q.z += direct * (z - q.z).clamp(-0.014, 0.014) + (1. - direct) * offset;
        }
        if bits[i] & mask("upper_teeth_and_gums") != 0 {
            q.y -= 0.00265 * sy;
        }
        if bits[i] & (mask("lower_teeth_and_gums") | muscle) != 0 {
            q.y -= 0.0035 * sy;
            q.z -= 0.0012 * sx;
        }
        let rise = (face.expressions[lift[0]][i] + face.expressions[lift[1]][i]) * 0.6;
        face.expressions[jaw][i] += rise;
        face.at.push(q);
    }
    let mut eyes = [DVec3::ZERO; 2];
    let mut radii = [0.; 2];
    let mut eye_uv = vec![[0.; 2]; template.len()];
    for (side, name) in ["left_eye", "right_eye"].into_iter().enumerate() {
        let group = mask(name);
        let selected = |g| {
            (0..bits.len())
                .filter(|&i| bits[i] & group != 0 && bits[i] & g != 0)
                .collect::<Vec<_>>()
        };
        let eye_ids = selected(ball);
        let iris = selected(mask("irises"));
        let center = contact::sphere(&eye_ids.iter().map(|&i| template[i]).collect::<Vec<_>>());
        let radius = eye_ids
            .iter()
            .map(|&i| template[i].distance(center))
            .sum::<f64>()
            / eye_ids.len() as f64
            * sx
            * 0.98;
        let e = eye[1 - side];
        // Centre the iris just above the middle of the visible opening.
        let pivot = e.extend(depth(e.extend(0.)) - radius - 0.0013) + DVec3::Y * (0.001 * sy);
        eyes[side] = pivot;
        radii[side] = radius;
        for i in selected(ball | mask("irises")) {
            face.at[i] = pivot + (template[i] - center).normalize_or_zero() * radius;
        }
        let coords = parts::eye_uvs(&face.at, &eye_ids, &iris);
        for i in eye_ids {
            eye_uv[i] = coords[i]
        }
    }
    let mut liner = [Vec::new(), Vec::new()];
    for (side, name) in ["eyes_closed_l", "eyes_closed_r"].into_iter().enumerate() {
        let [upper, lower] = super::lashes::lids(m, &face.at, if side == 0 { 1. } else { -1. });
        let central = |line: &[usize]| {
            line.iter()
                .copied()
                .min_by(|&a, &b| {
                    let dist = |i: usize| (face.at[i].x - eyes[side].x).abs();
                    dist(a).total_cmp(&dist(b))
                })
                .ok_or("missing lid margin")
        };
        let (u, l) = (central(&upper)?, central(&lower)?);
        let blink = &face.expressions[index(name)?];
        let gap = face.at[u].y - face.at[l].y;
        // Orthographic diameter of the painted iris on the spherical eye.
        let diameter = 2. * radii[side] * sin(std::f64::consts::PI * IRIS_RADIUS);
        let target = diameter * visible_iris[1 - side];
        let close = ((gap - target) / (blink[l].y - blink[u].y).max(0.001)).clamp(-0.3, 0.65);
        for (p, v) in face.at.iter_mut().zip(&mut face.expressions[index(name)?]) {
            *p += *v * close;
            *v *= 1. - close;
        }
        // The socket border is two rings deep. Follow the front of the
        // lid rather than burying the roots in the inner wet margin.
        liner[side] = upper;
        liner[side].sort_by(|&i, &j| face.at[i].x.abs().total_cmp(&face.at[j].x.abs()));
        liner[side].dedup_by(|i, j| {
            if (face.at[*i].x - face.at[*j].x).abs() > 0.00045 {
                return false;
            }
            if face.at[*i].z > face.at[*j].z {
                *j = *i;
            }
            true
        });
    }
    face.part();
    let mut clearance = f64::INFINITY;
    for (i, p) in face.at.iter_mut().enumerate() {
        if bits[i] & muscle != 0 {
            let dome = exp(-sq((template[i].z + 0.047) / 0.019) - sq(template[i].x / 0.023));
            p.y += 0.0034 * dome * sy;
            face.expressions[jaw][i].y += 0.014 * dome * sy;
        }
    }
    for &t in &m.head_triangles {
        if !t.iter().all(|&i| bits[i as usize] & exterior != 0) {
            continue;
        }
        for (j, &c) in eyes.iter().enumerate() {
            for w in [0., 0.5, 1.] {
                let tri = t.map(|i| face.at[i as usize] + face.expressions[j][i as usize] * w);
                clearance = clearance.min(closest_on_triangle(c, tri).distance(c) - radii[j]);
            }
        }
    }
    if !clearance.is_finite() || clearance < -1e-6 {
        return Err(format!(
            "eyeball penetrates skin by {:.3} mm",
            -clearance * 1000.
        ));
    }
    let mut parts = vec![parts::brush(
        m,
        &face.expressions,
        &face.at,
        s.bones[0],
        0.65,
    )];
    // A strip at the lash roots follows the lid without stretching a painted
    // line over the entire closed eye when the front UVs collapse.
    let mut roots = vec![];
    let mut triangles = vec![];
    for line in &liner {
        for (i, &id) in line.iter().enumerate() {
            let t = i as f64 / (line.len() - 1) as f64;
            let width = 0.00145 * (t * 5.).min((1. - t) * 8.).clamp(0.04, 1.);
            let mut p = face.at[id];
            let front = face
                .at
                .iter()
                .enumerate()
                .filter(|(i, q)| {
                    bits[*i] & exterior != 0
                        && (q.truncate() - p.truncate()).length_squared() < sq(0.0015)
                })
                .map(|(_, q)| q.z)
                .fold(p.z, f64::max);
            p.z = front + 0.0005;
            let j = roots.len() as u32;
            roots.extend([p - DVec3::Y * width * 0.58, p + DVec3::Y * width * 0.42]);
            if i > 0 {
                let mut pair = [[j - 2, j, j + 1], [j - 2, j + 1, j - 1]];
                if p.x < roots[j as usize - 2].x {
                    for t in &mut pair {
                        t.swap(0, 1);
                    }
                }
                triangles.extend(pair);
            }
        }
    }
    let strokes = parts::Cloud {
        rest: &roots,
        expressions: face
            .expressions
            .iter()
            .map(|by| liner.iter().flatten().flat_map(|&i| [by[i]; 2]).collect())
            .collect(),
        normals: None,
        whole: None,
    };
    let liner_uv = vec![[0.; 2]; triangles.len() * 3];
    parts.push(parts::part(
        "liner",
        &strokes,
        &triangles,
        Some(&liner_uv),
        |_| ([s.bones[0], 0, 0, 0], [1., 0., 0., 0.]),
    ));
    let n = face.at.len();
    let mut pos = face.at;
    pos.extend(&s.points);
    let radius = |q: DVec3| {
        let p = q.truncate() - centre;
        sq(p.x / (sx * (0.057 + 0.006 * exp(-sq((p.y - 0.029) / 0.017)))))
            + sq((p.y - 0.004) / (sy * 0.076))
    };
    let middle = |t: [u32; 3]| t.map(|i| pos[i as usize]).iter().sum::<DVec3>() / 3.;
    let mut weld = BTreeMap::new();
    let unique: Vec<_> = s
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            *weld
                .entry(p.to_array().map(|x| (x * 1e6).round() as i64))
                .or_insert((i + n) as u32)
        })
        .collect();
    let mut inner = vec![];
    let mut organs: BTreeMap<&str, Vec<_>> = BTreeMap::new();
    let (skin, sock, teeth, upper, lower) = (
        mask("skin"),
        mask("mouth_sock"),
        mask("teeth"),
        mask("upper_teeth_and_gums"),
        mask("lower_teeth_and_gums"),
    );
    for &t in &m.head_triangles {
        let all = |g| t.iter().all(|&i| bits[i as usize] & g != 0);
        let q = middle(t);
        let name = if all(sock) {
            "lining"
        } else if all(skin) {
            if (radius(q) < 0.72 && q.z > -0.061 * sx)
                || t.iter().any(|&i| bits[i as usize] & (sock | socket) != 0)
            {
                inner.push(t)
            }
            continue;
        } else if all(ball) {
            "eyes"
        } else if all(muscle) {
            "tongue"
        } else if all(upper | lower) {
            if !all(teeth) {
                "gums"
            } else if all(upper) {
                "upper"
            } else {
                "lower"
            }
        } else {
            continue;
        };
        organs.entry(name).or_default().push(t);
    }
    // A fringe may be part of the skin mesh. If the forehead folds back
    // over itself, keep the original forehead and join closer to the brows.
    let mut outer = vec![];
    let mut outer_uv = vec![];
    let mut cut = vec![];
    let mut bridge = Err("missing face contour".to_string());
    for (brow, limit) in [(0., 1.08), (0.83, 1.14)] {
        let contour =
            |q: DVec3| radius(q + DVec3::Y * ((q.y - centre.y - 0.032 * sy).max(0.) * brow));
        outer.clear();
        outer_uv.clear();
        cut.clear();
        for &t in &s.triangles {
            let f = t.map(|i| unique[i as usize]);
            let q = middle(f);
            if contour(q) < limit && q.z > -0.071 * sx {
                cut.push(f)
            } else {
                outer.push(f);
                outer_uv.extend(t.map(|i| s.uv[i as usize]));
            }
        }
        let mut edges = boundary(&cut);
        if brow > 0. {
            let fits: Vec<_> = pos[..n]
                .iter()
                .map(|&q| {
                    inside(&pos, &edges, q)
                        && edges.iter().all(|&[i, j]| {
                            let a = pos[i as usize].truncate();
                            let d = pos[j as usize].truncate() - a;
                            let v = q.truncate() - a;
                            (v - d * (v.dot(d) / d.length_squared()).clamp(0., 1.)).length_squared()
                                > sq(0.002)
                        })
                })
                .collect();
            inner.retain(|&t| {
                t.iter().any(|&i| bits[i as usize] & (sock | socket) != 0)
                    || (contour(middle(t)) < 0.72 && t.iter().all(|&i| fits[i as usize]))
            });
        }
        let mut sheet = inner.clone();
        sheet.extend(&organs["lining"]);
        let rim: Vec<_> = boundary(&sheet)
            .into_iter()
            .filter(|&[i, j]| contour(pos[i as usize]) > 0.42 && contour(pos[j as usize]) > 0.42)
            .collect();
        if edges.is_empty() || rim.is_empty() {
            return Err("no outer or inner face contour".into());
        }
        edges.extend(rim.iter().copied());
        bridge = join(&pos, &edges, n);
        if bridge.is_ok() {
            break;
        }
    }
    inner.extend(bridge?);
    let mut whole = inner.clone();
    whole.extend(&outer);
    let original = profile(&s.points, &s.triangles);
    for _ in 0..2 {
        let fitted = profile(&pos, &whole);
        for (i, p) in pos[..n].iter_mut().enumerate() {
            let row = (p.y * 2000. + 256.).round().clamp(0., 512.) as usize;
            if bits[i] & (ball | socket) != 0
                || !original[row].is_finite()
                || !fitted[row].is_finite()
            {
                continue;
            }
            let below = ((lip.y + 0.032 - p.y) / 0.012).clamp(0., 1.);
            // Smooth across neighbouring slices: matching each row of the
            // scan exactly would emboss the lip crease across both cheeks.
            let mut total = 0.;
            let mut weight = 0.;
            for k in row.saturating_sub(10)..=(row + 10).min(512) {
                if original[k].is_finite() && fitted[k].is_finite() {
                    let w = (11 - row.abs_diff(k)) as f64;
                    total += w * (original[k] - fitted[k]);
                    weight += w;
                }
            }
            let width = exp(-sq((p.x - lip.x) / 0.022));
            let front = ((p.z + 0.078) / 0.03).clamp(0., 1.);
            p.z += (total / weight).clamp(-0.012, 0.012) * below * width * front;
        }
    }
    for by in &mut face.expressions {
        by.resize(pos.len(), DVec3::ZERO)
    }
    // Transfer lower-face motion into the surviving chin, fading before the neck.
    let nearby: Vec<_> = (0..n)
        .filter(|&i| bits[i] & exterior != 0 && pos[i].z > -0.06)
        .collect();
    for (i, &p) in s.points.iter().enumerate() {
        if p.z < -0.08 || p.y < -0.105 || p.y > 0.075 || p.x.abs() > 0.085 {
            continue;
        }
        let mut nearest: Vec<_> = nearby
            .iter()
            .map(|&j| (p.distance_squared(pos[j]), j))
            .collect();
        if nearest.len() < 8 {
            continue;
        }
        nearest.select_nth_unstable_by(7, |a, b| a.0.total_cmp(&b.0));
        let near = &nearest[..8];
        let distance = near
            .iter()
            .map(|a| a.0)
            .fold(f64::INFINITY, f64::min)
            .sqrt();
        let factor = (1. - distance / 0.032).max(0.)
            * ((p.y + 0.1) / 0.025).clamp(0., 1.)
            * ((p.z + 0.08) / 0.022).clamp(0., 1.);
        let total: f64 = near.iter().map(|(d, _)| 1. / (d + 1e-6)).sum();
        for by in &mut face.expressions {
            by[n + i] =
                near.iter().map(|&(d, j)| by[j] / (d + 1e-6)).sum::<DVec3>() * (factor / total)
        }
    }
    let bound = |i: usize| {
        if i >= n {
            (s.joints[i - n], s.weights[i - n])
        } else {
            let joint = if bits[i] & ball != 0 {
                s.bones[1 + usize::from(bits[i] & mask("right_eye") != 0)]
            } else {
                s.bones[0]
            };
            ([joint, 0, 0, 0], [1., 0., 0., 0.])
        }
    };
    let mut cloud = parts::Cloud {
        rest: &pos,
        expressions: face.expressions,
        normals: None,
        whole: Some(&whole),
    };
    let coords: Vec<_> = inner
        .as_flattened()
        .iter()
        .map(|&i| uv(pos[i as usize]))
        .collect();
    parts.push(parts::part("face", &cloud, &inner, Some(&coords), bound));
    parts.push(parts::part("outer", &cloud, &outer, Some(&outer_uv), bound));
    cloud.whole = None;
    for (name, ts) in organs {
        let front = ts
            .as_flattened()
            .iter()
            .map(|&i| pos[i as usize].z)
            .fold(f64::NEG_INFINITY, f64::max);
        let uv: Vec<_> = ts
            .as_flattened()
            .iter()
            .map(|&i| {
                let p = template[i as usize];
                if name == "eyes" {
                    eye_uv[i as usize]
                } else if matches!(name, "upper" | "lower") {
                    [
                        ((front - pos[i as usize].z) / (0.03 * sx)).clamp(0.01, 0.99),
                        0.5,
                    ]
                } else {
                    [
                        ((p.z + 0.09) / if name == "tongue" { 0.06 } else { 0.09 })
                            .clamp(0.02, 0.98),
                        (0.5 + p.x / 0.055).clamp(0.02, 0.98),
                    ]
                }
            })
            .collect();
        parts.push(parts::part(name, &cloud, &ts, Some(&uv), bound));
    }
    Ok(Patch {
        parts,
        names: face.names,
        eyes,
        clearance,
    })
}
