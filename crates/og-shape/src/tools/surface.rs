//! A solid's triangles with one vertex per (position, surface, crease
//! side): normals smooth within a surface, split at real edges and at
//! creases, where faces meet at more than [`CREASE`]. A solid with UVs gets
//! one vertex per (position, surface, UV): its seams split vertices too,
//! and the copies share their normal. Vertex colours split the same way.

use std::collections::BTreeMap;

use crate::math::{DVec2, DVec3};
use crate::mesh::Solid;
use og_core::math::crease::{crease_cos, crease_groups};

/// The angle in radians past which two faces of one surface no longer
/// shade as one: three.js `toCreasedNormals`' default (π/3). A cut, a
/// displaced crest or a rock's cleavage reads as an edge; a cylinder of
/// seven or more segments, and any subdivided form, stays smooth.
pub const CREASE: f64 = core::f64::consts::FRAC_PI_3;

/// Per triangle corner, its crease group round its vertex within its
/// surface (numbered from 0 in order of first use), and per group its unit
/// normal: the area-weighted sum of the group's triangle normals.
pub fn corner_normals(s: &Solid) -> (Vec<[u32; 3]>, Vec<DVec3>) {
    // Twice each triangle's area, along its normal.
    let face: Vec<DVec3> = s
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|v| s.positions[v as usize]);
            (b - a).cross(c - a)
        })
        .collect();
    let keys: Vec<[u32; 3]> = s.surfaces.iter().map(|&k| [k; 3]).collect();
    let groups = crease_groups(
        &s.triangles,
        &face,
        &keys,
        s.positions.len(),
        crease_cos(CREASE),
    );
    let count = groups
        .iter()
        .flatten()
        .map(|&g| g as usize + 1)
        .max()
        .unwrap_or(0);
    let mut sum = vec![DVec3::ZERO; count];
    for (g, n) in groups.iter().zip(&face) {
        for &g in g {
            sum[g as usize] += *n;
        }
    }
    let normals = sum
        .into_iter()
        .map(|n| {
            let len = n.length();
            // Only degenerate triangles touch a zero sum: any fixed unit
            // vector will do.
            if len > 0.0 { n / len } else { DVec3::Z }
        })
        .collect();
    (groups, normals)
}

/// Per triangle, each corner's unit shading normal: the area-weighted sum of
/// the triangle normals in its crease group round its vertex within its
/// surface (smooth within [`CREASE`], split past it).
pub fn triangle_normals(s: &Solid) -> Vec<[DVec3; 3]> {
    let (groups, normals) = corner_normals(s);
    groups
        .into_iter()
        .map(|g| g.map(|k| normals[k as usize]))
        .collect()
}

/// Vertices split by surface, in kernel space (millimetres, Z up).
pub struct Split {
    /// Positions of the split vertices.
    pub positions: Vec<DVec3>,
    /// Their normals, smooth within a surface's crease group.
    pub normals: Vec<DVec3>,
    /// Triangles over the split vertices.
    pub indices: Vec<u32>,
    /// Per split vertex, the solid's vertex it copies.
    pub sources: Vec<u32>,
    /// Per split vertex, the triangle and corner it was first met at.
    pub corners: Vec<(u32, u8)>,
    /// Per split vertex, its texture coordinates, if the solid has UVs
    /// (kernel convention: v up).
    pub uvs: Vec<DVec2>,
    /// Per split vertex, its colour (linear RGBA), if the solid has
    /// colours.
    pub colors: Vec<[f32; 4]>,
}

/// Splits `s` so that each surface, and each side of a crease within one,
/// has its own vertices. A vertex's normal is the area-weighted sum of the
/// triangle normals of its group round it, normalized. Vertices are
/// numbered in order of first use by the triangles, so the result depends
/// only on the solid.
pub fn split(s: &Solid) -> Split {
    // The UV's f32 bits, as written: corners that write the same share a
    // vertex. (0, 0) for a solid with none.
    let uv_key = |i: usize, k: usize| {
        s.uvs.as_ref().map_or((0, 0), |u| {
            let q = u[i][k];
            ((q.x as f32).to_bits(), (q.y as f32).to_bits())
        })
    };
    // Likewise the colour's f32 bits; none for a solid without.
    let color_key = |i: usize, k: usize| {
        s.colors
            .as_ref()
            .map_or([0; 4], |c| c[i][k].map(f32::to_bits))
    };
    type Key = (u32, u32, (u32, u32), [u32; 4]);
    let (groups, normals) = corner_normals(s);
    let mut ids: BTreeMap<Key, u32> = BTreeMap::new();
    let mut out = Split {
        positions: Vec::new(),
        normals: Vec::new(),
        indices: Vec::with_capacity(s.triangles.len() * 3),
        sources: Vec::new(),
        corners: Vec::new(),
        uvs: Vec::new(),
        colors: Vec::new(),
    };
    let mut normal_of: Vec<u32> = Vec::new();
    for (i, t) in s.triangles.iter().enumerate() {
        for (k, &v) in t.iter().enumerate() {
            // The group already lies within the vertex and its surface.
            let g = groups[i][k];
            let key = (v, g, uv_key(i, k), color_key(i, k));
            let next = out.positions.len() as u32;
            let id = *ids.entry(key).or_insert(next);
            if id == next {
                out.positions.push(s.positions[v as usize]);
                out.sources.push(v);
                out.corners.push((i as u32, k as u8));
                normal_of.push(g);
                if let Some(u) = &s.uvs {
                    out.uvs.push(u[i][k]);
                }
                if let Some(c) = &s.colors {
                    out.colors.push(c[i][k]);
                }
            }
            out.indices.push(id);
        }
    }
    out.normals = normal_of.iter().map(|&g| normals[g as usize]).collect();
    out
}

/// A triangle's unit normal, or zero for a degenerate one.
pub fn face_normal(a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
    let n = (b - a).cross(c - a);
    let len = n.length();
    if len > 0.0 { n / len } else { DVec3::ZERO }
}

/// Kernel space (millimetres, Z up) to glTF and OBJ space (metres, Y up):
/// Z becomes Y, Y becomes −Z.
pub fn y_up(p: DVec3) -> DVec3 {
    DVec3::new(p.x, p.z, -p.y)
}

/// Millimetres to metres.
pub const METRES: f64 = 0.001;

/// A corner's shading frame as a plain GLB writes it: the unit normal
/// (smooth within a surface's crease group), and the unit tangent along
/// +u with its handedness `w` (±1; the bitangent is `w · normal × tangent`, along +v).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerFrame {
    #[doc(hidden)]
    pub normal: DVec3,
    #[doc(hidden)]
    pub tangent: DVec3,
    #[doc(hidden)]
    pub w: f64,
}

/// Every corner's [`CornerFrame`], per triangle. Normals: the
/// area-weighted sum of the triangle normals of the corner's crease group
/// round the vertex, as [`split`] gives them.
/// Tangents (a solid with UVs; else any unit vector square to the normal,
/// `w` 1): MikkTSpace ([`crate::tools::mikk`]), from each corner's position,
/// this normal and its UV, so a tool that derives its own tangents the
/// same way agrees with the written `TANGENT`.
pub fn corner_frames(s: &Solid) -> Vec<[CornerFrame; 3]> {
    let (groups, normals) = corner_normals(s);
    let unit_normal = |g: u32| normals[g as usize];
    // MikkTSpace, from each corner's position, normal and UV.
    let mikk = s
        .uvs
        .as_ref()
        .filter(|uv| uv.len() == s.triangles.len())
        .map(|uv| {
            let positions: Vec<[DVec3; 3]> = s
                .triangles
                .iter()
                .map(|t| t.map(|v| s.positions[v as usize]))
                .collect();
            let normals: Vec<[DVec3; 3]> = groups.iter().map(|g| g.map(unit_normal)).collect();
            crate::tools::mikk::tangents(&positions, &normals, uv)
        });
    let mut out = Vec::with_capacity(s.triangles.len());
    for (i, g) in groups.iter().enumerate() {
        out.push(core::array::from_fn(|k| {
            let n = unit_normal(g[k]);
            let (mut tangent, mut w) = mikk.as_ref().map_or((DVec3::ZERO, 1.0), |m| m[i][k]);
            // Square to the normal still (it is, but for rounding).
            tangent -= n * n.dot(tangent);
            let len = tangent.length();
            if len > 0.0 {
                tangent /= len;
            } else {
                // No UV extent: any direction square to the normal.
                w = 1.0;
                let a = n.abs();
                let helper = if a.x <= a.y && a.x <= a.z {
                    DVec3::X
                } else if a.y <= a.z {
                    DVec3::Y
                } else {
                    DVec3::Z
                };
                let c = n.cross(helper);
                let l = c.length();
                tangent = if l > 0.0 { c / l } else { DVec3::X };
            }
            CornerFrame {
                normal: n,
                tangent,
                w,
            }
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hinged(angle_deg: f64) -> Solid {
        let t = og_core::math::double::to_radians(angle_deg);
        let mut s = Solid {
            positions: vec![
                DVec3::new(0.0, 0.0, 0.0),
                DVec3::new(0.0, 100.0, 0.0),
                DVec3::new(-100.0, 0.0, 0.0),
                DVec3::new(
                    100.0 * og_core::math::double::cos(t),
                    0.0,
                    -100.0 * og_core::math::double::sin(t),
                ),
            ],
            ..Solid::default()
        };
        s.push_triangle([0, 1, 2], 0, &[]);
        s.push_triangle([0, 3, 1], 0, &[]);
        s
    }

    #[test]
    fn triangle_normals_smooth_below_crease_and_split_above() {
        // 45° < 60° (CREASE): smooth across the shared edge (0, 1).
        let smooth = hinged(45.0);
        let ns = triangle_normals(&smooth);
        let n0 = DVec3::Z;
        let t = og_core::math::double::to_radians(45.0);
        let n1 = DVec3::new(
            og_core::math::double::sin(t),
            0.0,
            og_core::math::double::cos(t),
        );
        let avg = (n0 + n1).normalize();
        assert!((ns[0][0] - avg).length() < 1e-12);
        assert!((ns[0][1] - avg).length() < 1e-12);
        assert!((ns[0][2] - n0).length() < 1e-12);
        assert!((ns[1][0] - avg).length() < 1e-12);
        assert!((ns[1][1] - n1).length() < 1e-12);
        assert!((ns[1][2] - avg).length() < 1e-12);

        // 75° > 60° (CREASE): split across the shared edge (0, 1).
        let sharp = hinged(75.0);
        let ns = triangle_normals(&sharp);
        let t = og_core::math::double::to_radians(75.0);
        let n1 = DVec3::new(
            og_core::math::double::sin(t),
            0.0,
            og_core::math::double::cos(t),
        );
        for c in ns[0] {
            assert!((c - n0).length() < 1e-12);
        }
        for c in ns[1] {
            assert!((c - n1).length() < 1e-12);
        }
    }
}
