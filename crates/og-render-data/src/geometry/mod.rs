//! Geometry made at run time: three.js
//! `BufferGeometry` from attribute arrays ([`buffer_geometry`]), the
//! parametric primitives beside box, plane and sphere ([`primitives`]), and
//! a BVH per geometry for rays against what is drawn ([`bvh`]).

pub mod bvh;
pub mod primitives;

pub use bvh::{Bvh, BvhNode, TriangleHit};

use crate::scene::{MeshData, Vertex};
use glam::Vec3;

/// A geometry's attributes as three.js `BufferGeometry` holds them: flat
/// arrays, one item per vertex (`positions` xyz, `normals` xyz, `uvs` uv
/// with v down as glTF, `colors` rgb or rgba, `tangents` xyzw), and
/// `indices` three per triangle (none: every three vertices are one).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BufferAttributes<'a> {
    pub positions: &'a [f32],
    pub normals: Option<&'a [f32]>,
    pub uvs: Option<&'a [f32]>,
    pub colors: Option<&'a [f32]>,
    pub tangents: Option<&'a [f32]>,
    pub indices: Option<&'a [u32]>,
    /// With no normals given, the angle in radians past which faces that
    /// share a vertex shade apart (three.js `toCreasedNormals`): the vertex
    /// is copied once per side. 0 smooths every shared vertex.
    pub crease: f32,
}

/// Builds a mesh from attributes: each array checked against the vertex
/// count, the indices against it, normals computed where none are given
/// (three.js `computeVertexNormals`: each vertex the area-weighted sum of
/// its triangles' normals; an unindexed geometry is flat-shaded by it),
/// split at creases sharper than `crease`.
/// Tangents are left to the renderer, which generates missing ones.
pub fn buffer_geometry(a: &BufferAttributes) -> Result<MeshData, String> {
    if a.positions.is_empty() || !a.positions.len().is_multiple_of(3) {
        return Err(format!(
            "positions holds {} numbers: a geometry needs xyz triples, at least one",
            a.positions.len()
        ));
    }
    let n = a.positions.len() / 3;
    if a.positions.iter().any(|x| !x.is_finite()) {
        return Err("positions holds a number that is not finite".into());
    }
    let check = |name: &str, arr: Option<&[f32]>, sizes: &[usize]| -> Result<usize, String> {
        let Some(arr) = arr else { return Ok(0) };
        let size = sizes
            .iter()
            .copied()
            .find(|s| arr.len() == s * n)
            .ok_or_else(|| {
                let want: Vec<String> = sizes.iter().map(|s| (s * n).to_string()).collect();
                format!(
                    "{name} holds {} numbers; {n} vertices take {}",
                    arr.len(),
                    want.join(" or ")
                )
            })?;
        if arr.iter().any(|x| !x.is_finite()) {
            return Err(format!("{name} holds a number that is not finite"));
        }
        Ok(size)
    };
    check("normals", a.normals, &[3])?;
    check("uvs", a.uvs, &[2])?;
    let color_size = check("colors", a.colors, &[3, 4])?;
    check("tangents", a.tangents, &[4])?;
    let indices: Vec<u32> = match a.indices {
        Some(ix) => {
            if !ix.len().is_multiple_of(3) {
                return Err(format!(
                    "indices holds {} numbers: triangles are triples",
                    ix.len()
                ));
            }
            if let Some(bad) = ix.iter().find(|&&i| i as usize >= n) {
                return Err(format!("indices holds {bad}, past the {n} vertices"));
            }
            ix.to_vec()
        }
        None => {
            if !n.is_multiple_of(3) {
                return Err(format!(
                    "{n} vertices without indices: an unindexed geometry is triangles, three vertices each"
                ));
            }
            (0..n as u32).collect()
        }
    };
    if !(a.crease.is_finite() && a.crease >= 0.0) {
        return Err(format!(
            "crease must be an angle of 0 or more, got {}",
            a.crease
        ));
    }
    let mut vertices: Vec<Vertex> = (0..n)
        .map(|i| {
            let f = |arr: Option<&[f32]>, size: usize, k: usize, d: f32| {
                arr.map_or(d, |a| a[i * size + k])
            };
            Vertex {
                position: [
                    a.positions[i * 3],
                    a.positions[i * 3 + 1],
                    a.positions[i * 3 + 2],
                ],
                normal: [0.0, 1.0, 0.0],
                uv: [f(a.uvs, 2, 0, 0.0), f(a.uvs, 2, 1, 0.0)],
                color: [
                    f(a.colors, color_size.max(1), 0, 1.0),
                    f(a.colors, color_size.max(1), 1, 1.0),
                    f(a.colors, color_size.max(1), 2, 1.0),
                    if color_size == 4 {
                        f(a.colors, 4, 3, 1.0)
                    } else {
                        1.0
                    },
                ],
                tangent: [
                    f(a.tangents, 4, 0, 0.0),
                    f(a.tangents, 4, 1, 0.0),
                    f(a.tangents, 4, 2, 0.0),
                    f(a.tangents, 4, 3, 0.0),
                ],
            }
        })
        .collect();
    match a.normals {
        Some(normals) => {
            for (i, v) in vertices.iter_mut().enumerate() {
                let nrm = Vec3::new(normals[i * 3], normals[i * 3 + 1], normals[i * 3 + 2]);
                v.normal = nrm.normalize_or(Vec3::Y).to_array();
            }
        }
        None if a.crease > 0.0 && !indices.is_empty() => {
            return Ok(creased(&vertices, &indices, a.crease));
        }
        None => compute_normals(&mut vertices, &indices),
    }
    Ok(MeshData { vertices, indices })
}

/// `vertices` with a copy of each vertex per crease group round it
/// ([`og_core::math::crease`]), every copy the area-weighted normal of its
/// group's triangles.
fn creased(vertices: &[Vertex], indices: &[u32], angle: f32) -> MeshData {
    use glam::DVec3;
    use og_core::math::crease::{crease_cos, crease_groups};
    let tris: Vec<[u32; 3]> = indices.as_chunks::<3>().0.to_vec();
    let at = |i: u32| Vec3::from(vertices[i as usize].position).as_dvec3();
    let face: Vec<DVec3> = tris
        .iter()
        .map(|t| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])))
        .collect();
    let keys = vec![[0u32; 3]; tris.len()];
    let groups = crease_groups(
        &tris,
        &face,
        &keys,
        vertices.len(),
        crease_cos(f64::from(angle)),
    );
    let count = groups
        .iter()
        .flatten()
        .map(|&g| g as usize + 1)
        .max()
        .unwrap_or(0);
    let mut sum = vec![DVec3::ZERO; count];
    let mut source = vec![0u32; count];
    for ((t, g), n) in tris.iter().zip(&groups).zip(&face) {
        for k in 0..3 {
            sum[g[k] as usize] += *n;
            source[g[k] as usize] = t[k];
        }
    }
    let out: Vec<Vertex> = source
        .iter()
        .zip(&sum)
        .map(|(&v, n)| Vertex {
            normal: n.as_vec3().normalize_or(Vec3::Y).to_array(),
            ..vertices[v as usize]
        })
        .collect();
    MeshData {
        vertices: out,
        indices: groups.iter().flatten().copied().collect(),
    }
}

/// three.js `computeVertexNormals`: every vertex the normalised sum of its
/// triangles' (area-weighted) normals; a vertex in no triangle keeps +Y.
pub fn compute_normals(vertices: &mut [Vertex], indices: &[u32]) {
    let mut sums = vec![Vec3::ZERO; vertices.len()];
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize);
        let (pa, pb, pc) = (
            Vec3::from(vertices[a].position),
            Vec3::from(vertices[b].position),
            Vec3::from(vertices[c].position),
        );
        let face = (pb - pa).cross(pc - pa);
        for i in [a, b, c] {
            sums[i] += face;
        }
    }
    for (v, s) in vertices.iter_mut().zip(sums) {
        v.normal = s.normalize_or(Vec3::Y).to_array();
    }
}

/// What og.render.geometryInfo reports: counts, bounds and
/// how it lies on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeometryInfo {
    pub vertices: u32,
    pub triangles: u32,
    pub min: Vec3,
    pub max: Vec3,
    /// The least height over y = 0 at which its outline has reached
    /// [`BEDDED`] of its widest on every bearing.
    pub bed: f32,
    /// Its widest reach from the y axis.
    pub girth: f32,
}

/// The share of its widest a shape's outline must reach where the ground
/// meets it: a boulder's sides bulge a little past its foot.
const BEDDED: f32 = 0.85;

pub fn info(mesh: &MeshData) -> GeometryInfo {
    let (min, max) = mesh.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
    let (bed, girth) = lies(mesh);
    GeometryInfo {
        vertices: mesh.vertices.len() as u32,
        triangles: (mesh.indices.len() / 3) as u32,
        min,
        max,
        bed,
        girth,
    }
}

/// [`GeometryInfo`]'s `bed` and `girth`, over sixteen bearings.
fn lies(mesh: &MeshData) -> (f32, f32) {
    let points: Vec<Vec3> = mesh.vertices.iter().map(|v| v.position.into()).collect();
    let girth = (points.iter()).map(|p| p.x.hypot(p.z)).fold(0.0, f32::max);
    let mut bed = 0f32;
    for k in 0..16 {
        let (sin, cos) = og_core::math::sin_cos(k as f32 * std::f32::consts::TAU / 16.0);
        let out = |p: Vec3| p.x * cos + p.z * sin;
        let wide = points.iter().map(|&p| out(p)).fold(0.0, f32::max) * BEDDED;
        let mut low = f32::INFINITY;
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| points[i as usize]);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                let (u, v) = (out(p), out(q));
                if u >= wide {
                    low = low.min(p.y);
                }
                if (u >= wide) != (v >= wide) {
                    low = low.min(p.y + (q.y - p.y) * (wide - u) / (v - u));
                }
            }
        }
        if low.is_finite() {
            bed = bed.max(low);
        }
    }
    (bed, girth)
}
