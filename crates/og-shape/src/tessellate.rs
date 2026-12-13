//! Linear tessellation: every triangle split into four at its edges'
//! midpoints, `levels` times, so the shape stays exactly where it was.
//!
//! The arithmetic is midpoints (`(a + b) / 2`) only: the same on every host.

use std::collections::BTreeMap;

use crate::generators::Mesh;
use crate::math::DVec3;

/// One level of the split over `triangles` (of `vertices` vertices): per new
/// vertex the edge whose midpoint it is, and the new triangle indices.
fn split4(triangles: &[[u32; 3]], vertices: u32) -> (Vec<(u32, u32)>, Vec<u32>) {
    let mut mids: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut edges = Vec::new();
    let mut out = Vec::with_capacity(triangles.len() * 12);
    for t in triangles {
        let mut m = [0u32; 3];
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let next = vertices + edges.len() as u32;
            let edge = (a.min(b), a.max(b));
            m[k] = *mids.entry(edge).or_insert_with(|| {
                edges.push(edge);
                next
            });
        }
        // Corner k's own triangle, then the middle one.
        out.extend([t[0], m[0], m[2]]);
        out.extend([m[0], t[1], m[1]]);
        out.extend([m[2], m[1], t[2]]);
        out.extend(m);
    }
    (edges, out)
}

/// Split a [`Mesh`]: each attribute of a midpoint the average
/// of its edge's ends (normals renormalised).
pub fn tessellate_mesh(m: &Mesh, levels: u32) -> Mesh {
    let mut cur = m.clone();
    for _ in 0..levels {
        let (edges, split) = split4(cur.indices.as_chunks::<3>().0, cur.positions.len() as u32);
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
        cur.indices = split;
    }
    cur
}
