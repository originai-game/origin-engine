//! Crease-angle vertex grouping (three.js `toCreasedNormals`, Blender's
//! auto smooth): round each vertex, the triangles that share an edge at it
//! and meet at no more than the crease angle shade as one, so a vertex on a
//! sharp edge splits into one copy per side and a vertex on a smooth patch
//! stays one. Walking the fan, not the whole surface, means a sharp edge
//! splits even when the faces either side join round its far end.
//!
//! Arithmetic is `+ - * /` and comparisons in a fixed order over the
//! triangles as given, so every host groups the same way.

use glam::DVec3;

/// The cosine of the angle normals of faces sharing an edge may differ by
/// and still shade as one; `>= 1` splits every edge (flat), `<= -1` none.
pub type CreaseCos = f64;

/// For each triangle corner, the index of its vertex's group: corners of one
/// vertex in one group shade with one normal. `normals` are the triangles'
/// normals (any length; a zero one, a degenerate triangle, joins its
/// neighbours). `keys` separates corners that must never share a normal
/// whatever the angle (a surface id, a UV seam's copy): corners join only
/// within one `(vertex, key)`. Groups are numbered from zero in order of
/// first use, so the result depends only on the input.
pub fn crease_groups(
    triangles: &[[u32; 3]],
    normals: &[DVec3],
    keys: &[[u32; 3]],
    vertices: usize,
    cos: CreaseCos,
) -> Vec<[u32; 3]> {
    // The corners round each vertex, in triangle order.
    let mut start = vec![0u32; vertices + 1];
    for t in triangles {
        for &v in t {
            start[v as usize + 1] += 1;
        }
    }
    for i in 0..vertices {
        start[i + 1] += start[i];
    }
    let mut fill = start.clone();
    let mut fan = vec![(0u32, 0u8); start[vertices] as usize];
    for (i, t) in triangles.iter().enumerate() {
        for (k, &v) in t.iter().enumerate() {
            fan[fill[v as usize] as usize] = (i as u32, k as u8);
            fill[v as usize] += 1;
        }
    }
    let unit: Vec<DVec3> = normals.iter().map(|n| n.normalize_or_zero()).collect();
    let mut out = vec![[0u32; 3]; triangles.len()];
    let mut next = 0u32;
    let mut parent: Vec<usize> = Vec::new();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for v in 0..vertices {
        let corners = &fan[start[v] as usize..start[v + 1] as usize];
        parent.clear();
        parent.extend(0..corners.len());
        for (a, &(ta, ka)) in corners.iter().enumerate() {
            let ra = triangles[ta as usize];
            for (b, &(tb, kb)) in corners.iter().enumerate().skip(a + 1) {
                if keys[ta as usize][ka as usize] != keys[tb as usize][kb as usize] {
                    continue;
                }
                let rb = triangles[tb as usize];
                // An edge at v both triangles have: another vertex in common.
                let shares = ra.iter().any(|&x| x != v as u32 && rb.contains(&x));
                if !shares {
                    continue;
                }
                let (na, nb) = (unit[ta as usize], unit[tb as usize]);
                let flat = na == DVec3::ZERO || nb == DVec3::ZERO;
                if flat || na.dot(nb) >= cos {
                    let (x, y) = (root(&mut parent, a), root(&mut parent, b));
                    if x != y {
                        parent[x.max(y)] = x.min(y);
                    }
                }
            }
        }
        // Number the groups in order of their first corner.
        let mut ids: Vec<u32> = vec![u32::MAX; corners.len()];
        for (c, &(t, k)) in corners.iter().enumerate() {
            let r = root(&mut parent, c);
            if ids[r] == u32::MAX {
                ids[r] = next;
                next += 1;
            }
            out[t as usize][k as usize] = ids[r];
        }
    }
    out
}

/// The cosine [`crease_groups`] takes for a crease angle in radians: 0 and
/// below smooth every shared edge (three.js `computeVertexNormals`).
pub fn crease_cos(angle: f64) -> CreaseCos {
    if angle <= 0.0 {
        -2.0
    } else {
        super::double::cos(angle.min(core::f64::consts::PI))
    }
}
