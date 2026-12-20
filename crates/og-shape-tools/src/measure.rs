//! Measures of a mesh, as JSON, with no thresholds:
//! counts, bounds, pivot, area, volume, topology,
//! floaters, self-intersections, UV coverage and overlap, and texture
//! memory once decoded. The agent judges the values.
//!
//! A skinned solid is measured as it is, in its bind pose, and its skin
//! is reported (`skinned`, bones, weighted vertices).
//!
//! Topology is measured on the solid as if exactly coincident vertices
//! were one, so an imported mesh split at UV seams is measured as the
//! surface it is.

use std::collections::BTreeMap;

use og_shape::math::DVec3;
use og_shape::math::order::{cmp_dvec3, sorted_order};
use og_shape::mesh::{Skin, Solid, edge_key};

pub use og_shape::scene::uv::UvMeasures;
pub(crate) use og_shape::scene::uv::{takes, uv_measures};

use crate::export::{MAP_KINDS, Material};
use crate::image::ImageInfo;
use crate::intersect::{box_pairs, degenerate, self_intersections, tris_meet};
use crate::json::Json;
use crate::repair::{find, pinched_vertices};

/// What to measure besides the geometry. The zero value measures the
/// geometry, and the UVs the solid carries ([`Solid::uvs`]: imported,
/// carried through the tools, or from [`crate::unwrap()`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct Measure<'a> {
    /// The textures the model uses.
    pub images: &'a [ImageInfo],
    /// Texels across the square the UV coverage is sampled at; 0 is 1024.
    pub uv_resolution: u32,
    /// Count pairs of triangles that pass through each other (exact).
    pub intersections: bool,
    /// The materials the solid is drawn with: each one's maps and their
    /// sizes, and texture memory per kind of map, are reported. Empty
    /// leaves both out of the report.
    pub materials: &'a [Material],
}

/// One connected piece.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Piece {
    /// Its triangles.
    pub triangles: usize,
    /// Its bounding box's diagonal, mm.
    pub diagonal: f64,
    /// It floats: none of its triangles meets (crosses or touches) a
    /// triangle of the assembly the largest piece belongs to. A rivet
    /// sunk in its band does not float; debris beside the model does.
    pub afloat: bool,
}

/// Texture memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextureMeasures {
    /// The images, with their sizes.
    pub images: Vec<ImageInfo>,
    /// Bytes once decoded to RGBA8, all images whose size is known.
    pub decoded_bytes: u64,
    /// The same with full mip chains.
    pub decoded_bytes_with_mips: u64,
    /// Images whose size could not be read.
    pub unknown: usize,
    /// Per material given ([`Measure::materials`]): its name and its
    /// maps, each with its kind ([`crate::MAP_KINDS`]) and image.
    pub materials: Vec<(String, Vec<(&'static str, ImageInfo)>)>,
    /// Decoded bytes with mips per kind of map, over the materials'
    /// maps (each image counted once per kind it serves), in
    /// [`crate::MAP_KINDS`] order; kinds no map has are left out.
    pub by_kind: Vec<(&'static str, u64)>,
}

/// Everything [`measure`] reports.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshMeasures {
    /// Triangles.
    pub triangles: usize,
    /// Vertices as stored.
    pub vertices: usize,
    /// Distinct vertex positions.
    pub positions: usize,
    /// Bounding box, low corner, mm.
    pub bounds_min: DVec3,
    /// Bounding box, high corner, mm.
    pub bounds_max: DVec3,
    /// The model's origin less the centre of its box's base (lowest z):
    /// where the pivot sits relative to the base, mm.
    pub pivot_from_base: DVec3,
    /// Surface area, mm².
    pub area: f64,
    /// Signed volume, mm³ (positive for a closed solid facing out).
    pub volume: f64,
    /// Every edge has exactly two triangles running it opposite ways.
    pub closed: bool,
    /// Edges with one triangle.
    pub boundary_edges: usize,
    /// Rims of holes: loops of boundary edges (connected).
    pub boundary_loops: usize,
    /// Edges with more than two triangles.
    pub non_manifold_edges: usize,
    /// Welded vertices where separate face fans touch only at a point.
    pub pinched_vertices: usize,
    /// Sum of the handles of all shells, for closed oriented manifolds.
    pub genus: Option<usize>,
    /// Edges with two triangles running it the same way (faces disagree).
    pub inconsistent_edges: usize,
    /// The shortest edge between distinct positions, mm (0 if none).
    /// Positions closer than f32 can tell apart in metres (about 10⁻⁵ mm
    /// at 0.1 m) merge on export.
    pub shortest_edge: f64,
    /// Triangles with no area (three corners in a line, exactly).
    pub degenerate_triangles: usize,
    /// Triangles that repeat another's corners.
    pub duplicate_triangles: usize,
    /// Connected pieces, largest (by diagonal) first. Pieces that meet
    /// are one assembly; those outside the largest piece's assembly are
    /// the floaters ([`Piece::afloat`]), for the agent to judge.
    pub pieces: Vec<Piece>,
    /// Pairs of triangles sharing no vertex that meet, if asked.
    pub self_intersections: Option<usize>,
    /// UV measures, if UVs were given.
    pub uv: Option<UvMeasures>,
    /// Texture memory.
    pub texture: TextureMeasures,
    /// The solid's skin, if it is skinned (bones, weighted vertices).
    pub skin: Option<Skin>,
    /// The solid's morph targets: each one's name, rest weight and the
    /// farthest it moves a vertex, mm.
    pub morphs: Vec<(String, f64, f64)>,
    /// On a solid with vertex colours: edges where a corner's colour
    /// differs between the edge's two triangles (hard colour borders).
    pub color_borders: Option<usize>,
}

/// Measures `s` (and the UVs and images `d` gives).
pub fn measure(s: &Solid, d: &Measure) -> MeshMeasures {
    let mut m = MeshMeasures {
        triangles: s.triangles.len(),
        vertices: s.positions.len(),
        skin: s.skin.clone(),
        morphs: s
            .morphs
            .iter()
            .flat_map(|m| &m.targets)
            .map(|t| {
                let reach = t.deltas.iter().map(|d| d.length()).fold(0.0, f64::max);
                (t.name.clone(), t.weight, reach)
            })
            .collect(),
        ..Default::default()
    };
    // Exact weld, as ids only.
    let order = sorted_order(&s.positions);
    let mut id = vec![0u32; s.positions.len()];
    let mut count = 0u32;
    for (k, &v) in order.iter().enumerate() {
        if k > 0 && cmp_dvec3(s.positions[order[k - 1] as usize], s.positions[v as usize]).is_ne() {
            count += 1;
        }
        id[v as usize] = count;
    }
    m.positions = if s.positions.is_empty() {
        0
    } else {
        count as usize + 1
    };
    let tris: Vec<[u32; 3]> = s
        .triangles
        .iter()
        .map(|t| t.map(|v| id[v as usize]))
        .collect();
    if let Some(&first) = s.positions.first() {
        let (mut lo, mut hi) = (first, first);
        for &p in &s.positions {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        m.bounds_min = lo;
        m.bounds_max = hi;
        let base = DVec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, lo.z);
        m.pivot_from_base = DVec3::ZERO - base;
    }
    let mut directed: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut undirected: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut seen: BTreeMap<[u32; 3], ()> = BTreeMap::new();
    for (i, t) in tris.iter().enumerate() {
        let [a, b, c] = s.triangles[i].map(|v| s.positions[v as usize]);
        m.area += (b - a).cross(c - a).length() / 2.0;
        m.volume += a.dot(b.cross(c)) / 6.0;
        if degenerate([a, b, c]) {
            m.degenerate_triangles += 1;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let l = (q - p).length();
            if l > 0.0 && (m.shortest_edge == 0.0 || l < m.shortest_edge) {
                m.shortest_edge = l;
            }
        }
        let mut key = *t;
        key.sort_unstable();
        if seen.insert(key, ()).is_some() {
            m.duplicate_triangles += 1;
        }
        for k in 0..3 {
            let (x, y) = (t[k], t[(k + 1) % 3]);
            if x == y {
                continue;
            }
            *directed.entry((x, y)).or_default() += 1;
            *undirected.entry(edge_key(x, y)).or_default() += 1;
        }
    }
    drop(seen);
    let mut parent: Vec<u32> = (0..m.positions as u32).collect();
    let mut boundary_vertices: Vec<u32> = Vec::new();
    for (&(a, b), &n) in &undirected {
        match n {
            1 => {
                m.boundary_edges += 1;
                let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
                if ra != rb {
                    parent[ra.max(rb) as usize] = ra.min(rb);
                }
                boundary_vertices.extend([a, b]);
            }
            2 => {
                if directed.get(&(a, b)) != Some(&1) {
                    m.inconsistent_edges += 1;
                }
            }
            _ => m.non_manifold_edges += 1,
        }
    }
    let mut rims: Vec<u32> = boundary_vertices
        .iter()
        .map(|&v| find(&mut parent, v))
        .collect();
    rims.sort_unstable();
    rims.dedup();
    m.boundary_loops = rims.len();
    m.closed = !tris.is_empty()
        && m.boundary_edges == 0
        && m.non_manifold_edges == 0
        && m.inconsistent_edges == 0;
    let edges = undirected.len();
    drop(undirected);
    drop(directed);
    m.pinched_vertices = pinched_vertices(m.positions, &tris).len();
    // Pieces.
    let mut parent: Vec<u32> = (0..m.positions as u32).collect();
    for t in &tris {
        for k in 1..3 {
            let (a, b) = (find(&mut parent, t[0]), find(&mut parent, t[k]));
            if a != b {
                parent[a.max(b) as usize] = a.min(b);
            }
        }
    }
    let mut boxes: BTreeMap<u32, (DVec3, DVec3, usize)> = BTreeMap::new();
    for (i, t) in tris.iter().enumerate() {
        let r = find(&mut parent, t[0]);
        let e = boxes.entry(r).or_insert((
            DVec3::splat(f64::INFINITY),
            DVec3::splat(f64::NEG_INFINITY),
            0,
        ));
        e.2 += 1;
        for &v in &s.triangles[i] {
            e.0 = e.0.min(s.positions[v as usize]);
            e.1 = e.1.max(s.positions[v as usize]);
        }
    }
    if m.closed
        && m.pinched_vertices == 0
        && m.degenerate_triangles == 0
        && m.duplicate_triangles == 0
    {
        // V − E + F = 2C − 2g. Unreferenced positions aren't vertices of the surface.
        let mut used = vec![false; m.positions];
        for &v in tris.iter().flatten() {
            used[v as usize] = true;
        }
        let vertices = used.into_iter().filter(|&v| v).count();
        m.genus = Some((2 * boxes.len() + edges - vertices - tris.len()) / 2);
    }
    // Assemblies: pieces whose triangles meet. Decided exactly, and only
    // for pairs of pieces not yet known to be joined.
    let mut assembly = parent.clone();
    if boxes.len() > 1 {
        for (i, j) in box_pairs(&s.positions, &s.triangles) {
            let a = find(&mut assembly, tris[i as usize][0]);
            let b = find(&mut assembly, tris[j as usize][0]);
            let corners = |t: u32| s.triangles[t as usize].map(|v| s.positions[v as usize]);
            if a != b && tris_meet(corners(i), corners(j)) {
                assembly[a.max(b) as usize] = a.min(b);
            }
        }
    }
    let mut pieces: Vec<(u32, Piece)> = boxes
        .iter()
        .map(|(&root, (lo, hi, n))| {
            let piece = Piece {
                triangles: *n,
                diagonal: (*hi - *lo).length(),
                afloat: false,
            };
            (find(&mut assembly, root), piece)
        })
        .collect();
    pieces.sort_by(|(_, a), (_, b)| {
        b.diagonal
            .total_cmp(&a.diagonal)
            .then(b.triangles.cmp(&a.triangles))
    });
    let main = pieces.first().map(|&(a, _)| a);
    m.pieces = pieces
        .into_iter()
        .map(|(a, piece)| Piece {
            afloat: Some(a) != main,
            ..piece
        })
        .collect();
    if d.intersections {
        m.self_intersections = Some(intersection_count(s));
    }
    if let Some(uv) = &s.uvs {
        m.uv = Some(uv_measures(
            uv,
            if d.uv_resolution == 0 {
                1024
            } else {
                d.uv_resolution
            },
        ));
    }
    let mut t = TextureMeasures {
        images: d.images.to_vec(),
        ..Default::default()
    };
    for img in d.images {
        match img.decoded_bytes() {
            Some((a, b)) => {
                t.decoded_bytes += a;
                t.decoded_bytes_with_mips += b;
            }
            None => t.unknown += 1,
        }
    }
    for mat in d.materials {
        let maps: Vec<(&'static str, ImageInfo)> = mat
            .maps()
            .into_iter()
            .map(|(k, tex)| (k, ImageInfo::from_bytes(&tex.name, &tex.bytes)))
            .collect();
        t.materials.push((mat.name.clone(), maps));
    }
    for kind in MAP_KINDS {
        let mut seen: Vec<&ImageInfo> = Vec::new();
        let mut bytes = 0;
        for (_, maps) in &t.materials {
            for (k, info) in maps {
                if *k == kind && !seen.contains(&info) {
                    seen.push(info);
                    bytes += info.decoded_bytes().map_or(0, |b| b.1);
                }
            }
        }
        if !seen.is_empty() {
            t.by_kind.push((kind, bytes));
        }
    }
    m.texture = t;
    m.color_borders = s.colors.as_ref().map(|c| color_borders(s, c));
    m
}

/// Edges where either end's colour differs between the two triangles
/// on it.
fn color_borders(s: &Solid, c: &[og_shape::mesh::CornerColors]) -> usize {
    // Per edge, each triangle's colours at its two ends (smaller first).
    type Ends = ([f32; 4], [f32; 4]);
    let mut by_edge: BTreeMap<(u32, u32), Vec<Ends>> = BTreeMap::new();
    for (i, t) in s.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (ca, cb) = (c[i][k], c[i][(k + 1) % 3]);
            let ends = if a < b { (ca, cb) } else { (cb, ca) };
            by_edge.entry((a.min(b), a.max(b))).or_default().push(ends);
        }
    }
    by_edge
        .values()
        .filter(|v| v.len() == 2 && v[0] != v[1])
        .count()
}

fn vec3(v: DVec3) -> Json {
    Json::Arr(vec![Json::Num(v.x), Json::Num(v.y), Json::Num(v.z)])
}

fn count(n: usize) -> Json {
    Json::Int(n as u64)
}

fn num(v: f64) -> Json {
    if v.is_finite() {
        Json::Num(v)
    } else {
        Json::Null
    }
}

impl MeshMeasures {
    /// The measures as one line of JSON, keys in a fixed order, lengths in
    /// mm. The same bytes on every host.
    pub fn to_json(&self) -> String {
        let pieces: Vec<Json> = self
            .pieces
            .iter()
            .map(|p| {
                Json::Obj(vec![
                    ("triangles", count(p.triangles)),
                    ("diagonal", num(p.diagonal)),
                    ("afloat", Json::Bool(p.afloat)),
                ])
            })
            .collect();
        let afloat = || self.pieces.iter().filter(|p| p.afloat);
        let floaters = afloat().count();
        let floater_triangles: usize = afloat().map(|p| p.triangles).sum();
        let uv = match &self.uv {
            None => Json::Null,
            Some(u) => Json::Obj(vec![
                ("area", num(u.area)),
                ("coverage", num(u.coverage)),
                ("overlap", num(u.overlap)),
                ("overlapping_pairs", count(u.overlapping_pairs)),
                ("flipped", count(u.flipped)),
                ("zero_area", count(u.zero_area)),
                ("outside", count(u.outside)),
            ]),
        };
        let images: Vec<Json> = self
            .texture
            .images
            .iter()
            .map(|i| {
                let (a, b) = i
                    .decoded_bytes()
                    .map_or((Json::Null, Json::Null), |(a, b)| {
                        (Json::Int(a), Json::Int(b))
                    });
                Json::Obj(vec![
                    ("name", Json::Str(i.name.clone())),
                    ("format", Json::Str(i.format.clone())),
                    (
                        "width",
                        i.width.map_or(Json::Null, |w| Json::Int(u64::from(w))),
                    ),
                    (
                        "height",
                        i.height.map_or(Json::Null, |h| Json::Int(u64::from(h))),
                    ),
                    ("file_bytes", Json::Int(i.file_bytes)),
                    ("decoded_bytes", a),
                    ("decoded_bytes_with_mips", b),
                    (
                        "error",
                        i.error
                            .as_ref()
                            .map_or(Json::Null, |e| Json::Str(e.clone())),
                    ),
                ])
            })
            .collect();
        let mut texture = vec![
            ("images", Json::Arr(images)),
            ("decoded_bytes", Json::Int(self.texture.decoded_bytes)),
            (
                "decoded_bytes_with_mips",
                Json::Int(self.texture.decoded_bytes_with_mips),
            ),
            ("unknown", count(self.texture.unknown)),
        ];
        if !self.texture.materials.is_empty() {
            let materials = self
                .texture
                .materials
                .iter()
                .map(|(name, maps)| {
                    Json::Obj(vec![
                        ("name", Json::Str(name.clone())),
                        (
                            "maps",
                            Json::Arr(
                                maps.iter()
                                    .map(|(k, i)| {
                                        let mips = i
                                            .decoded_bytes()
                                            .map_or(Json::Null, |b| Json::Int(b.1));
                                        Json::Obj(vec![
                                            ("kind", Json::Str((*k).into())),
                                            ("name", Json::Str(i.name.clone())),
                                            ("format", Json::Str(i.format.clone())),
                                            (
                                                "width",
                                                i.width.map_or(Json::Null, |w| {
                                                    Json::Int(u64::from(w))
                                                }),
                                            ),
                                            (
                                                "height",
                                                i.height.map_or(Json::Null, |h| {
                                                    Json::Int(u64::from(h))
                                                }),
                                            ),
                                            ("file_bytes", Json::Int(i.file_bytes)),
                                            ("decoded_bytes_with_mips", mips),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                    ])
                })
                .collect();
            texture.push(("materials", Json::Arr(materials)));
            texture.push((
                "by_kind",
                Json::Obj(
                    self.texture
                        .by_kind
                        .iter()
                        .map(|(k, b)| (*k, Json::Int(*b)))
                        .collect(),
                ),
            ));
        }
        let size = self.bounds_max - self.bounds_min;
        let doc = Json::Obj(vec![
            ("units", Json::Str("mm".into())),
            ("triangles", count(self.triangles)),
            ("vertices", count(self.vertices)),
            ("positions", count(self.positions)),
            (
                "bounds",
                Json::Obj(vec![
                    ("min", vec3(self.bounds_min)),
                    ("max", vec3(self.bounds_max)),
                    ("size", vec3(size)),
                ]),
            ),
            ("pivot_from_base", vec3(self.pivot_from_base)),
            ("area", num(self.area)),
            ("volume", num(self.volume)),
            ("closed", Json::Bool(self.closed)),
            ("boundary_edges", count(self.boundary_edges)),
            ("boundary_loops", count(self.boundary_loops)),
            ("non_manifold_edges", count(self.non_manifold_edges)),
            ("pinched_vertices", count(self.pinched_vertices)),
            ("genus", self.genus.map_or(Json::Null, count)),
            ("inconsistent_edges", count(self.inconsistent_edges)),
            ("shortest_edge", num(self.shortest_edge)),
            ("degenerate_triangles", count(self.degenerate_triangles)),
            ("duplicate_triangles", count(self.duplicate_triangles)),
            ("pieces", count(self.pieces.len())),
            ("floaters", count(floaters)),
            ("floater_triangles", count(floater_triangles)),
            (
                "largest_pieces",
                Json::Arr(pieces.into_iter().take(16).collect()),
            ),
            (
                "self_intersections",
                self.self_intersections.map_or(Json::Null, count),
            ),
            ("skinned", Json::Bool(self.skin.is_some())),
            (
                "skin",
                self.skin.as_ref().map_or(Json::Null, |k| {
                    Json::Obj(vec![
                        ("bones", count(k.bones.len())),
                        (
                            "bone_names",
                            Json::Arr(k.bones.iter().map(|b| Json::Str(b.name.clone())).collect()),
                        ),
                        (
                            "weighted_vertices",
                            count(
                                k.weights
                                    .iter()
                                    .filter(|w| w.pairs().next().is_some())
                                    .count(),
                            ),
                        ),
                    ])
                }),
            ),
            ("uv", uv),
            ("texture", Json::Obj(texture)),
        ]);
        let mut doc = doc;
        if let (Some(n), Json::Obj(fields)) = (self.color_borders, &mut doc) {
            fields.push(("colors", Json::Obj(vec![("borders", count(n))])));
        }
        if let (false, Json::Obj(fields)) = (self.morphs.is_empty(), &mut doc) {
            fields.push((
                "morphs",
                Json::Arr(
                    self.morphs
                        .iter()
                        .map(|(name, weight, reach)| {
                            Json::Obj(vec![
                                ("name", Json::Str(name.clone())),
                                ("weight", Json::Num(*weight)),
                                ("reach_mm", Json::Num(*reach)),
                            ])
                        })
                        .collect(),
                ),
            ));
        }
        let mut out = String::new();
        doc.write(&mut out);
        out
    }
}

/// Count touching triangle pairs after welding UV and normal seams.
pub fn intersection_count(s: &Solid) -> usize {
    let (positions, triangles) = weld_exact(s);
    self_intersections(&positions, &triangles).len()
}

/// The solid's triangles over vertices welded where their positions are
/// equal. An imported mesh splits a vertex wherever its UVs or normals
/// differ, and triangles that share a position but not an id are not
/// neighbours to the self-intersection count: every seam would count.
pub(crate) fn weld_exact(s: &Solid) -> (Vec<DVec3>, Vec<[u32; 3]>) {
    // +0.0 makes -0.0 and 0.0 one key.
    let key = |p: DVec3| [p.x + 0.0, p.y + 0.0, p.z + 0.0];
    let same = |a: DVec3, b: DVec3| a.x == b.x && a.y == b.y && a.z == b.z;
    let mut order: Vec<u32> = (0..s.positions.len() as u32).collect();
    order.sort_by(|&a, &b| {
        let (ka, kb) = (key(s.positions[a as usize]), key(s.positions[b as usize]));
        ka[0]
            .total_cmp(&kb[0])
            .then(ka[1].total_cmp(&kb[1]))
            .then(ka[2].total_cmp(&kb[2]))
            .then(a.cmp(&b))
    });
    let mut to = vec![0u32; s.positions.len()];
    let mut positions: Vec<DVec3> = Vec::new();
    for &v in &order {
        let p = s.positions[v as usize];
        if positions.last().is_none_or(|&q| !same(p, q)) {
            positions.push(p);
        }
        to[v as usize] = positions.len() as u32 - 1;
    }
    let triangles = s
        .triangles
        .iter()
        .map(|t| t.map(|v| to[v as usize]))
        .collect();
    (positions, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_contact_survives_edge_checks_but_can_be_split() {
        let mut s = Solid::default();
        for sign in [1., -1.] {
            let start = s.positions.len() as u32;
            s.positions
                .extend([DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::Z].map(|p| p * sign));
            for face in [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]] {
                s.push_triangle(face.map(|i| start + i), 0, &[]);
            }
        }
        let m = measure(&s, &Measure::default());
        assert!(m.closed);
        assert_eq!((m.pinched_vertices, m.genus), (1, None));
        let (split, report) = crate::repair(
            &s,
            &crate::Repair {
                non_manifold: true,
                ..Default::default()
            },
        )
        .unwrap();
        let m = measure(&split, &Measure::default());
        assert_eq!(report.non_manifold.unwrap().vertices, 1);
        assert_eq!((m.pinched_vertices, m.genus), (0, Some(0)));
        assert_eq!((m.pieces.len(), m.triangles), (2, 8));
    }

    #[test]
    fn a_through_hole_is_a_handle_not_a_boundary() {
        let mut s = Solid::default();
        // Four square rings around a square tunnel, with split corners.
        for (r, z) in [(2., 0.), (2., 1.), (1., 1.), (1., 0.)] {
            for (x, y) in [(r, r), (-r, r), (-r, -r), (r, -r)] {
                s.push_vertex(DVec3::new(x, y, z));
            }
        }
        for i in 0..16 {
            let j = i / 4 * 4 + (i + 1) % 4;
            let (a, b) = ((i + 4) % 16, (j + 4) % 16);
            s.push_triangle([i, j, a], 0, &[]);
            s.push_triangle([a, j, b], 0, &[]);
        }
        s.positions.extend([s.positions[0], DVec3::Z]);
        s.triangles[0][0] = 16;
        assert_eq!(measure(&s, &Measure::default()).genus, Some(1));
        s.triangles.pop();
        let open = measure(&s, &Measure::default());
        assert_eq!((open.pinched_vertices, open.genus), (0, None));
    }

    #[test]
    fn a_piece_floats_only_outside_the_largest_pieces_assembly() {
        let mut s = Solid::default();
        let mut piece = |corners: [[f64; 3]; 3]| {
            let at = s.positions.len() as u32;
            s.positions.extend(corners.map(DVec3::from));
            s.push_triangle([at, at + 1, at + 2], 0, &[]);
        };
        // A plate; a rivet through it; a cap that meets the rivet above
        // the plate and never the plate; a chip far from all three.
        piece([[0., 0., 0.], [1000., 0., 0.], [0., 1000., 0.]]);
        piece([[100., 100., -50.], [200., 100., 50.], [100., 200., 50.]]);
        piece([[130., 130., 5.], [140., 140., 5.], [133., 133., 60.]]);
        piece([
            [5000., 5000., 5000.],
            [5010., 5000., 5000.],
            [5000., 5010., 5000.],
        ]);
        let m = measure(&s, &Measure::default());
        let afloat: Vec<bool> = m.pieces.iter().map(|p| p.afloat).collect();
        assert_eq!(afloat, [false, false, false, true]);
        let json = m.to_json();
        assert!(
            json.contains(r#""pieces":4,"floaters":1,"floater_triangles":1"#),
            "{json}"
        );
    }
}
