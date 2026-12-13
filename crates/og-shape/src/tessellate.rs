//! Linear tessellation: every triangle split into four at its edges'
//! midpoints, `levels` times, so the shape stays exactly where it was
//! (unlike [`super::subdivide`], whose Catmull–Clark rule rounds a cage
//! into a cushion). It is what a flat-faced solid needs before
//! [`super::displace`]: more vertices on the same facets, so the noise has
//! points to move while the facets' planes and edges stay put.
//!
//! The arithmetic is midpoints (`(a + b) / 2`) only: the same on every host.

use std::collections::BTreeMap;

use crate::generators::Mesh;
use crate::math::DVec3;
use crate::mesh::{Solid, edge_key};

use super::EditError;

/// The most levels [`tessellate`] takes: each makes four times the triangles.
pub const MAX_TESSELLATE: u32 = 6;

/// A triangle of a split: its corners, its parent and, per corner, the pair
/// of the parent's corners it lies midway between.
pub type Split = ([u32; 3], usize, [(u8, u8); 3]);

/// One level of the split over `triangles` (of `vertices` vertices): per new
/// vertex the edge whose midpoint it is (numbered after the old ones, in
/// order of first use), and per new triangle its parent and its corners,
/// each a pair of the parent's corners (equal for a parent corner).
pub fn split4(triangles: &[[u32; 3]], vertices: u32) -> (Vec<(u32, u32)>, Vec<Split>) {
    let mut mids: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut edges = Vec::new();
    let mut out = Vec::with_capacity(triangles.len() * 4);
    for (i, t) in triangles.iter().enumerate() {
        let mut m = [0u32; 3];
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let next = vertices + edges.len() as u32;
            m[k] = *mids.entry(edge_key(a, b)).or_insert_with(|| {
                edges.push((a.min(b), a.max(b)));
                next
            });
        }
        // Corner k's own triangle, then the middle one.
        out.push(([t[0], m[0], m[2]], i, [(0, 0), (0, 1), (2, 0)]));
        out.push(([m[0], t[1], m[1]], i, [(0, 1), (1, 1), (1, 2)]));
        out.push(([m[2], m[1], t[2]], i, [(2, 0), (1, 2), (2, 2)]));
        out.push(([m[0], m[1], m[2]], i, [(0, 1), (1, 2), (2, 0)]));
    }
    (edges, out)
}

/// The solid split `levels` times (0 is one), faces, surfaces, corner UVs and
/// colours carried, each named edge's names on both its halves.
pub fn tessellate(s: &Solid, levels: u32) -> Result<Solid, EditError> {
    if crate::mesh::rides(s) {
        let mut out = tessellate(&crate::mesh::bare(s), levels)?;
        let _ = crate::mesh::carry_redone(s, &mut out, &|moved| tessellate(moved, levels).ok());
        return Ok(out);
    }
    if levels > MAX_TESSELLATE {
        return Err(EditError::Unsupported(
            "tessellate takes at most 6 levels (each makes four times the triangles)",
        ));
    }
    let mut cur = s.clone();
    for _ in 0..levels.max(1) {
        let (edges, tris) = split4(&cur.triangles, cur.positions.len() as u32);
        let mut next = cur.clone();
        for &(a, b) in &edges {
            next.positions
                .push((cur.positions[a as usize] + cur.positions[b as usize]) * 0.5);
        }
        next.triangles = tris.iter().map(|t| t.0).collect();
        next.surfaces = tris.iter().map(|t| cur.surfaces[t.1]).collect();
        next.face_tags = tris.iter().map(|t| cur.face_tags[t.1].clone()).collect();
        if let Some(uv) = &cur.uvs {
            next.uvs = Some(
                tris.iter()
                    .map(|t| {
                        t.2.map(|(a, b)| (uv[t.1][a as usize] + uv[t.1][b as usize]) * 0.5)
                    })
                    .collect(),
            );
        }
        if let Some(c) = &cur.colors {
            next.colors = Some(
                tris.iter()
                    .map(|t| {
                        t.2.map(|(a, b)| {
                            let (p, q) = (c[t.1][a as usize], c[t.1][b as usize]);
                            core::array::from_fn(|i| (p[i] + q[i]) * 0.5)
                        })
                    })
                    .collect(),
            );
        }
        next.edge_tags.clear();
        let base = cur.positions.len() as u32;
        for (k, &(a, b)) in edges.iter().enumerate() {
            if let Some(tags) = cur.edge_tags.get(&(a, b)) {
                let m = base + k as u32;
                next.edge_tags.insert(edge_key(a, m), tags.clone());
                next.edge_tags.insert(edge_key(m, b), tags.clone());
            }
        }
        cur = next;
    }
    cur.canonicalize()
        .map_err(|_| EditError::Unsupported("tessellate: the surface collapsed"))?;
    Ok(cur)
}

/// [`tessellate`] for a [`Mesh`]: each attribute of a midpoint the average
/// of its edge's ends (normals renormalised).
pub fn tessellate_mesh(m: &Mesh, levels: u32) -> Mesh {
    let mut cur = m.clone();
    for _ in 0..levels {
        let tris: Vec<[u32; 3]> = cur.indices.as_chunks::<3>().0.to_vec();
        let (edges, split) = split4(&tris, cur.positions.len() as u32);
        fn mid<const N: usize>(v: &mut Vec<[f32; N]>, edges: &[(u32, u32)]) {
            if v.is_empty() {
                return;
            }
            for &(a, b) in edges {
                let (p, q) = (v[a as usize], v[b as usize]);
                v.push(core::array::from_fn(|i| (p[i] + q[i]) * 0.5));
            }
        }
        mid(&mut cur.positions, &edges);
        mid(&mut cur.uvs, &edges);
        mid(&mut cur.colors, &edges);
        mid(&mut cur.tangents, &edges);
        let n0 = cur.normals.len();
        mid(&mut cur.normals, &edges);
        for n in cur.normals.iter_mut().skip(n0) {
            let u = DVec3::from(n.map(f64::from)).normalize_or_zero();
            *n = u.as_vec3().to_array();
        }
        cur.indices = split.iter().flat_map(|t| t.0).collect();
    }
    cur
}
