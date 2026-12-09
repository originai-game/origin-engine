//! Colliders: [`colliders`] covers a mesh with a few convex hulls, the
//! shape a physics engine tests against instead of the mesh itself.
//!
//! One hull is the mesh's convex hull (`og_shape::generators::hull`, exact). A mesh
//! with hollows (a cup, an L, a chair) is cut into pieces, each with its
//! own hull, until every piece's *concavity* is within a tolerance or the
//! count of hulls is reached. The concavity of a piece is how deep its
//! surface lies under its hull: the largest distance from a face of the
//! piece (its corners and centre), along the face's outward normal, to
//! the hull's surface. A face on the hull has none, so a convex piece
//! has none; the wall of a hollow has the hollow's width. The mesh's
//! faces must point outward for this to mean anything (`repair` turns
//! flipped ones).
//!
//! The cut: the piece with the deepest concavity is split by a plane
//! square to one of the three axes, through its deepest point or at a
//! quarter of its box; of those, the one that leaves the shallowest
//! hollow, then the least hull volume. Its triangles are clipped at the
//! plane, so both pieces reach it.
//!
//! Cost: each cut tries a dozen planes and builds two hulls for each, so
//! it grows with the mesh's points. Colliders are for a game's mesh:
//! decimate a dense one first.
//!
//! [`Collide::max_vertices`] then thins each hull to the points that
//! reach furthest along a fixed set of directions, and takes their hull:
//! that hull lies inside the first, so the mesh can poke out of it by
//! what the report gives as `outside`. No tolerance is hidden: the report
//! gives each hull's volume, vertices, concavity and `outside`, and the
//! agent judges.
//!
//! Everything is decided by the triangles alone, so an open or tangled
//! mesh gets colliders too.

use std::collections::BTreeSet;

use og_shape::generators::hull::convex_hull;
use og_shape::math::DVec3;
use og_shape::mesh::Solid;

use crate::json::Json;

/// How to cover a mesh. The zero value is one hull with every corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Collide {
    /// The most hulls to make; 0 and 1 make one.
    pub max_hulls: u32,
    /// Stop cutting when every piece's concavity is at most this (the
    /// mesh's units); 0 cuts until `max_hulls` is reached or every piece
    /// is convex.
    pub concavity: f64,
    /// The most vertices a hull may have; 0 keeps every corner. At least 4.
    pub max_vertices: u32,
    /// Disable the post-decomposition convex hull merge pass (enabled by
    /// default to eliminate redundant seam splits while keeping concavity
    /// within tolerance).
    pub no_merge: bool,
    /// Lookahead search depth for CoACD arbitrary-plane cutting: `0` selects
    /// 2-ply lookahead when `max_hulls > 1`, `1` evaluates immediate cuts only.
    pub lookahead: u32,
}

/// Why a mesh has no colliders.
#[derive(Clone, Debug, PartialEq)]
pub enum CollideError {
    /// The mesh has no triangles.
    Empty,
    /// Its points all lie in one plane: no hull has a volume.
    Flat,
    /// A position is not finite.
    NotFinite,
    /// `concavity` is negative or not finite, or `max_vertices` is 1 to 3.
    BadValue(&'static str),
}

impl std::fmt::Display for CollideError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CollideError::Empty => f.write_str("the mesh has no triangles"),
            CollideError::Flat => f.write_str(
                "the mesh's points all lie in one plane: a collider needs a volume; give the sheet a thickness",
            ),
            CollideError::NotFinite => f.write_str("a position is not finite"),
            CollideError::BadValue(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for CollideError {}

/// One hull of a [`ColliderReport`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HullReport {
    /// Its vertices.
    pub vertices: usize,
    /// Its triangles.
    pub triangles: usize,
    /// Its volume.
    pub volume: f64,
    /// How deep the piece's surface lies under the hull: the largest
    /// distance from a face of the piece, along its outward normal, to
    /// the hull's surface.
    pub concavity: f64,
    /// How far the piece pokes out of the hull, when `max_vertices`
    /// thinned it: the largest distance from a vertex of the piece
    /// outside the hull to it; 0 for a hull with every corner.
    pub outside: f64,
}

/// What [`colliders`] made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColliderReport {
    /// Per hull, in the order of the solids returned.
    pub hulls: Vec<HullReport>,
    /// The hulls' volumes together (they may overlap at the cuts).
    pub volume: f64,
    /// The mesh's own volume, if it is closed.
    pub mesh_volume: Option<f64>,
    /// The deepest concavity left.
    pub concavity: f64,
    /// The furthest any piece pokes out of its hull.
    pub outside: f64,
    /// Planes cut.
    pub cuts: usize,
}

impl ColliderReport {
    /// The report as one line of JSON: `hulls` (per hull `vertices`,
    /// `triangles`, `volume`, `concavity`, `outside`), `volume`,
    /// `mesh_volume` (null for an open mesh), `concavity`, `outside`,
    /// `cuts`.
    pub fn to_json(&self) -> String {
        let hulls = self
            .hulls
            .iter()
            .map(|h| {
                Json::Obj(vec![
                    ("vertices", Json::Int(h.vertices as u64)),
                    ("triangles", Json::Int(h.triangles as u64)),
                    ("volume", Json::Num(h.volume)),
                    ("concavity", Json::Num(h.concavity)),
                    ("outside", Json::Num(h.outside)),
                ])
            })
            .collect();
        let doc = Json::Obj(vec![
            ("hulls", Json::Arr(hulls)),
            ("volume", Json::Num(self.volume)),
            (
                "mesh_volume",
                self.mesh_volume.map_or(Json::Null, Json::Num),
            ),
            ("concavity", Json::Num(self.concavity)),
            ("outside", Json::Num(self.outside)),
            ("cuts", Json::Int(self.cuts as u64)),
        ]);
        let mut out = String::new();
        doc.write(&mut out);
        out
    }
}

type Tri = [DVec3; 3];

/// A piece of the mesh with its hull.
struct Piece {
    tris: Vec<Tri>,
    hull: Solid,
    /// The deepest point under the hull, how deep, and its outward face normal.
    deepest: (DVec3, f64, DVec3),
    /// Hull volume (cached for lookahead and merge scoring).
    volume: f64,
}

/// Covers `s` with convex hulls, as [`Collide`] says: the hulls, each a
/// closed solid whose faces and edges are named `hull`, and the report.
pub fn colliders(s: &Solid, d: &Collide) -> Result<(Vec<Solid>, ColliderReport), CollideError> {
    if !(d.concavity.is_finite() && d.concavity >= 0.0) {
        return Err(CollideError::BadValue("concavity is a distance: 0 or more"));
    }
    if (1..4).contains(&d.max_vertices) {
        return Err(CollideError::BadValue(
            "max_vertices is 0 (every corner) or at least 4",
        ));
    }
    if s.triangles.is_empty() {
        return Err(CollideError::Empty);
    }
    if s.positions.iter().any(|p| !p.is_finite()) {
        return Err(CollideError::NotFinite);
    }
    let tris: Vec<Tri> = s
        .triangles
        .iter()
        .map(|t| t.map(|v| s.positions[v as usize]))
        .collect();
    let first = piece(tris).ok_or(CollideError::Flat)?;
    let mut pieces = vec![first];
    let mut cuts = 0;
    let most = d.max_hulls.max(1) as usize;
    let use_lookahead = d.lookahead != 1 && most > 1;
    while pieces.len() < most {
        // The deepest piece still over the tolerance; the first of equals.
        let Some(at) = (0..pieces.len())
            .filter(|&i| pieces[i].deepest.1 > d.concavity && pieces[i].deepest.1 > 0.0)
            .reduce(|a, b| {
                if pieces[b].deepest.1 > pieces[a].deepest.1 {
                    b
                } else {
                    a
                }
            })
        else {
            break;
        };
        let remaining = most - pieces.len();
        let Some((lo, hi)) = split(&pieces[at], use_lookahead && remaining >= 2) else {
            // No plane parts it into two pieces with a volume: leave it,
            // and never try it again.
            pieces[at].deepest.1 = 0.0;
            continue;
        };
        pieces[at] = lo;
        pieces.insert(at + 1, hi);
        cuts += 1;
    }

    // Post-decomposition merge pass (CoACD): merge pairs of hulls whose union
    // stays within the requested concavity tolerance, eliminating seam bloat.
    if !d.no_merge && pieces.len() > 1 && d.concavity > 0.0 {
        merge_pieces(&mut pieces, d.concavity);
    }

    let mut hulls = Vec::new();
    let mut report = ColliderReport {
        mesh_volume: {
            let m = s.measure();
            m.closed.then_some(m.volume)
        },
        cuts,
        ..Default::default()
    };
    for p in &pieces {
        let (hull, outside) = if d.max_vertices > 0 && hull_len(&p.hull) > d.max_vertices as usize {
            thin(p, d.max_vertices as usize)
        } else {
            (p.hull.clone(), 0.0)
        };
        let h = HullReport {
            vertices: hull.positions.len(),
            triangles: hull.triangles.len(),
            volume: hull.measure().volume,
            concavity: depth(&p.tris, &hull).1,
            outside,
        };
        report.volume += h.volume;
        report.concavity = report.concavity.max(h.concavity);
        report.outside = report.outside.max(h.outside);
        report.hulls.push(h);
        hulls.push(hull);
    }
    Ok((hulls, report))
}

fn hull_len(h: &Solid) -> usize {
    h.positions.len()
}

fn points(tris: &[Tri]) -> Vec<DVec3> {
    tris.iter().flatten().copied().collect()
}

/// The piece of these triangles, if their points have a hull.
fn piece(tris: Vec<Tri>) -> Option<Piece> {
    if tris.is_empty() {
        return None;
    }
    let hull = convex_hull(&points(&tris)).ok()?;
    let volume = hull.measure().volume;
    let deepest = depth(&tris, &hull);
    Some(Piece {
        tris,
        hull,
        deepest,
        volume,
    })
}

/// The hull's planes: a point and the outward unit normal of each
/// triangle (a measurement: lengths, not sides).
fn planes(hull: &Solid) -> Vec<(DVec3, DVec3)> {
    hull.triangles
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|v| hull.positions[v as usize]);
            let n = (b - a).cross(c - a);
            let len = n.length();
            (len > 0.0).then(|| (a, n / len))
        })
        .collect()
}

/// The point of `tris` deepest under `hull`, and its depth: over every
/// triangle's corners and centre, the distance from the point along the
/// triangle's outward normal to the hull's surface. A face on the hull
/// has none; the wall of a hollow has the hollow's width. The first of
/// equals in the order given.
fn depth(tris: &[Tri], hull: &Solid) -> (DVec3, f64, DVec3) {
    let planes = planes(hull);
    let mut best = (tris[0][0], 0.0, DVec3::Z);
    for t in tris {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        let len = n.length();
        if len <= 0.0 {
            continue;
        }
        let n = n / len;
        let centre = (t[0] + t[1] + t[2]) / 3.0;
        for p in [t[0], t[1], t[2], centre] {
            // Where the ray from `p` along `n` leaves the hull: the
            // nearest plane it runs toward.
            let d = planes
                .iter()
                .filter_map(|(a, m)| {
                    let toward = n.dot(*m);
                    (toward > 1e-12).then(|| ((*a - p).dot(*m) / toward).max(0.0))
                })
                .fold(f64::INFINITY, f64::min);
            if d.is_finite() && d > best.1 {
                best = (p, d, n);
            }
        }
    }
    // A face on the hull is a rounding error under it, not a hollow.
    let (mut lo, mut hi) = (hull.positions[0], hull.positions[0]);
    for &c in &hull.positions {
        lo = lo.min(c);
        hi = hi.max(c);
    }
    if best.1 <= (hi - lo).length() * 1e-9 {
        best.1 = 0.0;
    }
    best
}

/// Canonical unit normal sign (largest-magnitude component positive) so
/// parallel planes deduplicate deterministically.
fn canonical_unit(v: DVec3) -> Option<DVec3> {
    let len = v.length();
    if !(len.is_finite() && len > 1e-9) {
        return None;
    }
    let u = v / len;
    let flip = if u.x.abs() >= u.y.abs() && u.x.abs() >= u.z.abs() {
        u.x < 0.0
    } else if u.y.abs() >= u.z.abs() {
        u.y < 0.0
    } else {
        u.z < 0.0
    };
    Some(if flip { -u } else { u })
}

/// Deterministic 3×3 symmetric Jacobi eigensolver returning the PCA principal
/// axes of `verts`, sorted from largest variance to smallest.
fn pca_axes(verts: &[DVec3]) -> [DVec3; 3] {
    if verts.len() < 3 {
        return [DVec3::X, DVec3::Y, DVec3::Z];
    }
    let inv_n = 1.0 / (verts.len() as f64);
    let mut mean = DVec3::ZERO;
    for &v in verts {
        mean += v;
    }
    mean *= inv_n;

    // Upper triangle of covariance matrix.
    let mut a = [[0.0f64; 3]; 3];
    for &v in verts {
        let d = v - mean;
        a[0][0] += d.x * d.x;
        a[0][1] += d.x * d.y;
        a[0][2] += d.x * d.z;
        a[1][1] += d.y * d.y;
        a[1][2] += d.y * d.z;
        a[2][2] += d.z * d.z;
    }
    for row in &mut a {
        for cell in row {
            *cell *= inv_n;
        }
    }
    a[1][0] = a[0][1];
    a[2][0] = a[0][2];
    a[2][1] = a[1][2];

    let mut eig = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    // Deterministic Jacobi rotations (no transcendentals: algebraic tan/cos/sin).
    for _ in 0..24 {
        let mut p = 0;
        let mut q = 1;
        let mut max_off = a[0][1].abs();
        for (i, j) in [(0, 2), (1, 2)] {
            let v = a[i][j].abs();
            if v > max_off {
                max_off = v;
                p = i;
                q = j;
            }
        }
        if max_off <= 1e-12 {
            break;
        }
        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        let tau = (aqq - app) / (2.0 * apq);
        let t = if tau >= 0.0 {
            1.0 / (tau + (1.0 + tau * tau).sqrt())
        } else {
            -1.0 / (-tau + (1.0 + tau * tau).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;

        a[p][p] = app - t * apq;
        a[q][q] = aqq + t * apq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for r in 0..3 {
            if r != p && r != q {
                let arp = a[r][p];
                let arq = a[r][q];
                a[r][p] = c * arp - s * arq;
                a[p][r] = a[r][p];
                a[r][q] = s * arp + c * arq;
                a[q][r] = a[r][q];
            }
        }
        for row in &mut eig {
            let vp = row[p];
            let vq = row[q];
            row[p] = c * vp - s * vq;
            row[q] = s * vp + c * vq;
        }
    }

    let mut cols: [(f64, DVec3); 3] = [
        (a[0][0], DVec3::new(eig[0][0], eig[1][0], eig[2][0])),
        (a[1][1], DVec3::new(eig[0][1], eig[1][1], eig[2][1])),
        (a[2][2], DVec3::new(eig[0][2], eig[1][2], eig[2][2])),
    ];
    cols.sort_by(|x, y| y.0.total_cmp(&x.0));
    [
        canonical_unit(cols[0].1).unwrap_or(DVec3::X),
        canonical_unit(cols[1].1).unwrap_or(DVec3::Y),
        canonical_unit(cols[2].1).unwrap_or(DVec3::Z),
    ]
}

/// Candidate cutting plane normals for CoACD decomposition: PCA principal
/// axes, world axes, 6 face-diagonal directions, and the deepest concave
/// face normal + its cross-products with PCA axes.
fn candidate_normals(p: &Piece) -> Vec<DVec3> {
    let mut raw: Vec<DVec3> = Vec::with_capacity(16);
    let pca = pca_axes(&p.hull.positions);
    raw.extend_from_slice(&pca);
    raw.extend_from_slice(&[DVec3::X, DVec3::Y, DVec3::Z]);
    let s = core::f64::consts::FRAC_1_SQRT_2;
    raw.extend_from_slice(&[
        DVec3::new(s, s, 0.0),
        DVec3::new(s, -s, 0.0),
        DVec3::new(s, 0.0, s),
        DVec3::new(s, 0.0, -s),
        DVec3::new(0.0, s, s),
        DVec3::new(0.0, s, -s),
    ]);
    raw.push(p.deepest.2);
    // Plane perpendicular to deepest concave face along dominant PCA axis.
    let tangent = p.deepest.2.cross(pca[0]);
    if tangent.length() > 1e-6 {
        raw.push(tangent);
    }
    let mut out: Vec<DVec3> = Vec::with_capacity(raw.len());
    for n in raw {
        let Some(u) = canonical_unit(n) else {
            continue;
        };
        if out.iter().all(|o| o.dot(u).abs() < 0.98) {
            out.push(u);
        }
    }
    out
}

/// Evaluates immediate candidate cuts across all CoACD orientations, returning
/// candidates sorted best-first by `(max_concavity, combined_hull_volume)`.
fn evaluate_cuts(p: &Piece) -> Vec<((f64, f64), Piece, Piece)> {
    let at = p.deepest.0;
    let normals = candidate_normals(p);
    let mut out: Vec<((f64, f64), Piece, Piece)> = Vec::new();
    for normal in normals {
        let mut lo_proj = f64::INFINITY;
        let mut hi_proj = f64::NEG_INFINITY;
        for &c in &p.hull.positions {
            let d = c.dot(normal);
            lo_proj = lo_proj.min(d);
            hi_proj = hi_proj.max(d);
        }
        let span = hi_proj - lo_proj;
        if !(span.is_finite() && span > 1e-9) {
            continue;
        }
        let at_proj = at.dot(normal);
        let mut offsets = Vec::with_capacity(4);
        offsets.push(at_proj);
        for q in [0.5, 0.25, 0.75] {
            let c = lo_proj + span * q;
            if offsets.iter().all(|&prev| (prev - c).abs() > span * 1e-4) {
                offsets.push(c);
            }
        }
        for c in offsets {
            if !(c > lo_proj + span * 1e-4 && c < hi_proj - span * 1e-4) {
                continue;
            }
            let (below, above) = clip_plane(&p.tris, normal, c);
            let (Some(below), Some(above)) = (piece(below), piece(above)) else {
                continue;
            };
            let cost = (
                below.deepest.1.max(above.deepest.1),
                below.volume + above.volume,
            );
            out.push((cost, below, above));
        }
    }
    out.sort_by(|a, b| {
        a.0.0
            .total_cmp(&b.0.0)
            .then_with(|| a.0.1.total_cmp(&b.0.1))
    });
    out
}

/// Best immediate concavity + volume achievable by splitting `p` once (for
/// 2-ply CoACD lookahead).
fn best_immediate_score(p: &Piece) -> (f64, f64) {
    if p.deepest.1 <= 0.0 {
        return (0.0, p.volume);
    }
    let at = p.deepest.0;
    // Fast lookahead over PCA + deepest concave normal + world axes.
    let pca = pca_axes(&p.hull.positions);
    let mut normals: Vec<DVec3> = Vec::with_capacity(7);
    for n in [
        pca[0],
        pca[1],
        pca[2],
        DVec3::X,
        DVec3::Y,
        DVec3::Z,
        p.deepest.2,
    ] {
        if let Some(u) = canonical_unit(n)
            && normals.iter().all(|o| o.dot(u).abs() < 0.98)
        {
            normals.push(u);
        }
    }
    let mut best = (p.deepest.1, p.volume);
    for normal in normals {
        let mut lo_proj = f64::INFINITY;
        let mut hi_proj = f64::NEG_INFINITY;
        for &c in &p.hull.positions {
            let d = c.dot(normal);
            lo_proj = lo_proj.min(d);
            hi_proj = hi_proj.max(d);
        }
        let span = hi_proj - lo_proj;
        if !(span.is_finite() && span > 1e-9) {
            continue;
        }
        for c in [at.dot(normal), lo_proj + span * 0.5] {
            if !(c > lo_proj + span * 1e-4 && c < hi_proj - span * 1e-4) {
                continue;
            }
            let (below, above) = clip_plane(&p.tris, normal, c);
            let (Some(below), Some(above)) = (piece(below), piece(above)) else {
                continue;
            };
            let score = (
                below.deepest.1.max(above.deepest.1),
                below.volume + above.volume,
            );
            if score.0 < best.0 || (score.0 == best.0 && score.1 < best.1) {
                best = score;
            }
        }
    }
    best
}

/// Cuts `p` in two across arbitrary CoACD candidate planes (PCA + world +
/// diagonals + concave-face normal), optionally using 2-ply lookahead over
/// the top 4 immediate candidates so L/U/doorway/diagonal meshes avoid greedy
/// traps.
fn split(p: &Piece, lookahead: bool) -> Option<(Piece, Piece)> {
    let mut candidates = evaluate_cuts(p);
    if candidates.is_empty() {
        return None;
    }
    if !lookahead || candidates.len() == 1 || candidates[0].0.0 <= 0.0 {
        let (_, lo, hi) = candidates.swap_remove(0);
        return Some((lo, hi));
    }
    let top_k = candidates.len().min(4);
    let mut best_idx = 0usize;
    let mut best_score = (f64::INFINITY, f64::INFINITY);
    for (idx, (imm_cost, lo, hi)) in candidates.iter().take(top_k).enumerate() {
        // Look one cut deeper on whichever child is more concave.
        let (next_conc, next_vol) = if lo.deepest.1 >= hi.deepest.1 {
            let (c, v) = best_immediate_score(lo);
            (c.max(hi.deepest.1), v + hi.volume)
        } else {
            let (c, v) = best_immediate_score(hi);
            (c.max(lo.deepest.1), v + lo.volume)
        };
        // Combine 2-ply concavity with slight tie-break on immediate cost.
        let score = (next_conc * 0.85 + imm_cost.0 * 0.15, next_vol);
        if score.0 < best_score.0 || (score.0 == best_score.0 && score.1 < best_score.1) {
            best_score = score;
            best_idx = idx;
        }
    }
    let (_, lo, hi) = candidates.swap_remove(best_idx);
    Some((lo, hi))
}

/// Post-decomposition convex hull merge pass (CoACD): merges any pair of
/// pieces whose combined convex hull keeps concavity `<= max_concavity`,
/// choosing the pair with least volume inflation first. Pairwise merge
/// evaluations are cached by monotonic piece id so unchanged pairs are
/// evaluated once across rounds (`O(K^2)` instead of `O(K^3)`), preserving
/// bit-exact `(i, j)` tie-breaking.
fn merge_pieces(pieces: &mut Vec<Piece>, max_concavity: f64) {
    let mut ids: Vec<usize> = (0..pieces.len()).collect();
    let mut next_id = pieces.len();
    let mut cache: std::collections::BTreeMap<(usize, usize), Option<(f64, Piece)>> =
        std::collections::BTreeMap::new();
    loop {
        let n = pieces.len();
        if n <= 1 {
            break;
        }
        let mut best: Option<(f64, usize, usize)> = None;
        for i in 0..n {
            for j in (i + 1)..n {
                let key = (ids[i].min(ids[j]), ids[i].max(ids[j]));
                let entry = cache.entry(key).or_insert_with(|| {
                    let mut merged_tris =
                        Vec::with_capacity(pieces[i].tris.len() + pieces[j].tris.len());
                    merged_tris.extend_from_slice(&pieces[i].tris);
                    merged_tris.extend_from_slice(&pieces[j].tris);
                    let merged = piece(merged_tris)?;
                    if merged.deepest.1 <= max_concavity {
                        let excess = merged.volume - (pieces[i].volume + pieces[j].volume);
                        Some((excess, merged))
                    } else {
                        None
                    }
                });
                if let Some((excess, _)) = entry
                    && best.is_none_or(|b| *excess < b.0)
                {
                    best = Some((*excess, i, j));
                }
            }
        }
        let Some((_, i, j)) = best else {
            break;
        };
        let key = (ids[i].min(ids[j]), ids[i].max(ids[j]));
        let (_, merged) = cache.remove(&key).flatten().expect("cached merge piece");
        let dead_i = ids[i];
        let dead_j = ids[j];
        cache.retain(|&(a, b), _| a != dead_i && b != dead_i && a != dead_j && b != dead_j);
        pieces[i] = merged;
        ids[i] = next_id;
        next_id += 1;
        pieces.remove(j);
        ids.remove(j);
    }
}

/// The triangles clipped at the arbitrary plane `dot(p, normal) = c`: those
/// below (`<= c`) and those above (`>= c`). A triangle lying in the plane
/// goes below.
fn clip_plane(tris: &[Tri], normal: DVec3, c: f64) -> (Vec<Tri>, Vec<Tri>) {
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    for t in tris {
        let side = t.map(|p| p.dot(normal) - c);
        if side.iter().all(|&s| s <= 0.0) {
            lo.push(*t);
            continue;
        }
        if side.iter().all(|&s| s >= 0.0) {
            hi.push(*t);
            continue;
        }
        let mut below: Vec<DVec3> = Vec::new();
        let mut above: Vec<DVec3> = Vec::new();
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (sa, sb) = (side[k], side[(k + 1) % 3]);
            if sa <= 0.0 {
                below.push(a);
            }
            if sa >= 0.0 {
                above.push(a);
            }
            if (sa < 0.0 && sb > 0.0) || (sa > 0.0 && sb < 0.0) {
                // Compute crossing from the lower end so both halves share the
                // exact same intersection point regardless of edge orientation.
                let (l, h, sl, sh) = if sa < 0.0 {
                    (a, b, sa, sb)
                } else {
                    (b, a, sb, sa)
                };
                let t_hit = sl / (sl - sh);
                let mut x = l + (h - l) * t_hit;
                // Snap onto plane to remove floating-point drift.
                x -= normal * (x.dot(normal) - c);
                below.push(x);
                above.push(x);
            }
        }
        for (poly, out) in [(&below, &mut lo), (&above, &mut hi)] {
            for k in 1..poly.len().saturating_sub(1) {
                out.push([poly[0], poly[k], poly[k + 1]]);
            }
        }
    }
    (lo, hi)
}

/// The fixed directions a thinned hull starts from: every vector with
/// whole components from −1 to 1 but zero, nearest the axes first (by
/// length squared, then by components): the six axes, the twelve face
/// diagonals, the eight body diagonals.
fn directions() -> Vec<[i32; 3]> {
    let mut d: Vec<[i32; 3]> = Vec::new();
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if (x, y, z) != (0, 0, 0) {
                    d.push([x, y, z]);
                }
            }
        }
    }
    d.sort_by_key(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2], *v));
    d
}

/// How far `v` lies outside the solid these planes bound (0 inside).
fn outside_of(planes: &[(DVec3, DVec3)], v: DVec3) -> f64 {
    planes
        .iter()
        .map(|(a, n)| (v - *a).dot(*n))
        .fold(0.0, f64::max)
}

/// The piece's hull thinned to at most `most` vertices, and how far the
/// piece pokes out of it. It starts from the corners furthest along the
/// axes (and along [`directions`] in order, until four have a volume),
/// then adds, one at a time, the corner furthest outside the hull so far
/// (the first of equals: corners are in order of position), so each
/// vertex spent removes the largest error left. The first hull, when no
/// four such corners have a volume.
fn thin(p: &Piece, most: usize) -> (Solid, f64) {
    let corners = &p.hull.positions;
    let furthest = |d: [i32; 3]| {
        let d = DVec3::new(f64::from(d[0]), f64::from(d[1]), f64::from(d[2]));
        let mut best = 0;
        for (i, c) in corners.iter().enumerate() {
            if c.dot(d) > corners[best].dot(d) {
                best = i;
            }
        }
        best
    };
    let hull_of = |keep: &BTreeSet<usize>| {
        let chosen: Vec<DVec3> = keep.iter().map(|&i| corners[i]).collect();
        convex_hull(&chosen).ok()
    };
    let mut keep: BTreeSet<usize> = BTreeSet::new();
    let mut hull = None;
    for (k, d) in directions().into_iter().enumerate() {
        if keep.len() >= most {
            break;
        }
        keep.insert(furthest(d));
        if k >= 5 {
            hull = hull_of(&keep);
            if hull.is_some() {
                break;
            }
        }
    }
    let Some(mut hull) = hull.or_else(|| hull_of(&keep)) else {
        return (p.hull.clone(), 0.0);
    };
    while keep.len() < most {
        let planes = planes(&hull);
        let mut best = (0, 0.0);
        for (i, &c) in corners.iter().enumerate() {
            let d = outside_of(&planes, c);
            if d > best.1 {
                best = (i, d);
            }
        }
        // Nothing left outside, or only a kept corner by a rounding error.
        if best.1 <= 0.0 || !keep.insert(best.0) {
            break;
        }
        match hull_of(&keep) {
            Some(h) => hull = h,
            None => break,
        }
    }
    let planes = planes(&hull);
    let outside = p
        .tris
        .iter()
        .flatten()
        .map(|&v| outside_of(&planes, v))
        .fold(0.0, f64::max);
    (hull, outside)
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_shape::boolean::{BoolOp, Boolean, boolean};
    use og_shape::generators::solids::{BoxDesc, cuboid};

    /// Builds an L-bracket rotated 45° around Z so axis-aligned cuts struggle
    /// while CoACD arbitrary-plane PCA + diagonal cuts slice cleanly.
    fn rotated_l_bracket() -> Solid {
        let mut a = cuboid(&BoxDesc {
            width: 100.0,
            depth: 20.0,
            height: 40.0,
        })
        .expect("bar a");
        let mut b = cuboid(&BoxDesc {
            width: 20.0,
            depth: 100.0,
            height: 40.0,
        })
        .expect("bar b");
        b.map_positions(|p| p + DVec3::new(-40.0, 40.0, 0.0), false);
        let mut l = boolean(
            &a,
            &b,
            &Boolean {
                op: BoolOp::Join,
                ..Default::default()
            },
        )
        .expect("join L");
        let _ = &mut a;
        let k = core::f64::consts::FRAC_1_SQRT_2;
        l.map_positions(
            |p| DVec3::new(p.x * k - p.y * k, p.x * k + p.y * k, p.z),
            false,
        );
        l
    }

    #[test]
    fn coacd_arbitrary_plane_cuts_rotated_l_bracket_cleanly_and_deterministically() {
        let s = rotated_l_bracket();
        let d = Collide {
            max_hulls: 4,
            concavity: 1.0,
            max_vertices: 0,
            no_merge: false,
            lookahead: 0,
        };
        let (h1, r1) = colliders(&s, &d).expect("coacd 1");
        let (h2, r2) = colliders(&s, &d).expect("coacd 2");
        assert_eq!(h1, h2, "CoACD decomposition must be bit-deterministic");
        assert_eq!(r1, r2);
        // 2 exact hulls suffice for an L-bracket regardless of 45° rotation!
        assert!(
            h1.len() <= 3,
            "expected <=3 hulls on 45-deg L-bracket, got {}",
            h1.len()
        );
        assert!(
            r1.concavity <= 1.0,
            "expected concavity <= 1.0 mm on 45-deg L-bracket, got {}",
            r1.concavity
        );
        let mesh_vol = r1.mesh_volume.expect("closed volume");
        assert!(
            r1.volume <= mesh_vol * 1.15,
            "arbitrary-plane hulls should tightly fit rotated L-bracket: hull vol {} vs mesh vol {}",
            r1.volume,
            mesh_vol
        );
    }

    #[test]
    fn coacd_u_channel_converges_and_merges_redundant_splits() {
        let base = cuboid(&BoxDesc {
            width: 100.0,
            depth: 80.0,
            height: 60.0,
        })
        .expect("outer");
        let mut cavity = cuboid(&BoxDesc {
            width: 60.0,
            depth: 100.0,
            height: 45.0,
        })
        .expect("cavity");
        cavity.map_positions(|p| p + DVec3::new(0.0, 0.0, 20.0), false);
        let u = boolean(
            &base,
            &cavity,
            &Boolean {
                op: BoolOp::Cut,
                ..Default::default()
            },
        )
        .expect("u-channel");
        let (hulls, rep) = colliders(
            &u,
            &Collide {
                max_hulls: 8,
                concavity: 1.0,
                max_vertices: 32,
                no_merge: false,
                lookahead: 0,
            },
        )
        .expect("u-channel colliders");
        assert!(
            rep.concavity <= 1.0,
            "expected U-channel concavity <= 1.0, got {}",
            rep.concavity
        );
        assert!(
            hulls.len() <= 4,
            "U-channel should decompose into at most 4 hulls after merge, got {}",
            hulls.len()
        );
    }
}
