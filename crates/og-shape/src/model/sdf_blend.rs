//! Smooth SDF blending (`SdfBlend`: polynomial smooth union / subtract / intersect)
//! with deterministic narrow-band Kuhn tetrahedral surface extraction (`og-shape` v2).
//!
//! All math uses `f64` and deterministic `BTreeMap` edge-vertex caching so every
//! platform produces bit-identical watertight manifold meshes.

use crate::mesh::Solid;
use crate::model::part_id::PartBounds3;
use glam::DVec3;
use std::collections::BTreeMap;

/// Polynomial smooth minimum (`k <= 0.0` falls back to exact `min(a, b)`).
#[inline]
pub fn smin(a: f64, b: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Polynomial smooth maximum (`k <= 0.0` falls back to exact `max(a, b)`).
#[inline]
pub fn smax(a: f64, b: f64, k: f64) -> f64 {
    -smin(-a, -b, k)
}

/// Smooth CSG blend operator between two signed distance fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdfBlendOp {
    /// Smooth organic union (`smin(a, b, k)`).
    Union,
    /// Smooth subtraction (`smax(a, -b, k)` — carves `b` out of `a`).
    Subtract,
    /// Smooth intersection (`smax(a, b, k)`).
    Intersect,
}

/// Analytic signed distance primitive in canonical metres (`+Y-up`, `+Z-front`).
#[derive(Clone, Debug, PartialEq)]
pub enum SdfPrimitive {
    /// Sphere centred at `center` with `radius`.
    Sphere {
        /// Sphere centre in metres.
        center: DVec3,
        /// Radius in metres.
        radius: f64,
    },
    /// Rounded axis-aligned box centred at `center` with `half_extents` and corner `radius`.
    Box {
        /// Box centre in metres.
        center: DVec3,
        /// Half extents `(hx, hy, hz)` before rounding.
        half_extents: DVec3,
        /// Corner rounding radius in metres (`0.0` for sharp box).
        radius: f64,
    },
    /// Capsule between endpoints `a` and `b` with `radius`.
    Capsule {
        /// Segment start in metres.
        a: DVec3,
        /// Segment end in metres.
        b: DVec3,
        /// Capsule radius in metres.
        radius: f64,
    },
    /// Vertical (`+Y`) cylinder centred at `center`.
    Cylinder {
        /// Cylinder centre in metres.
        center: DVec3,
        /// Horizontal radius in metres.
        radius: f64,
        /// Half height along `Y` in metres.
        half_height: f64,
    },
}

impl SdfPrimitive {
    /// Evaluates the exact signed distance at `p` (`< 0` inside, `> 0` outside).
    pub fn eval(&self, p: DVec3) -> f64 {
        match *self {
            SdfPrimitive::Sphere { center, radius } => (p - center).length() - radius,
            SdfPrimitive::Box {
                center,
                half_extents,
                radius,
            } => {
                let q = (p - center).abs() - half_extents;
                let outside = DVec3::new(q.x.max(0.0), q.y.max(0.0), q.z.max(0.0)).length();
                let inside = q.x.max(q.y.max(q.z)).min(0.0);
                outside + inside - radius
            }
            SdfPrimitive::Capsule { a, b, radius } => {
                let pa = p - a;
                let ba = b - a;
                let denom = ba.dot(ba);
                let h = if denom > 1e-18 {
                    (pa.dot(ba) / denom).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (pa - ba * h).length() - radius
            }
            SdfPrimitive::Cylinder {
                center,
                radius,
                half_height,
            } => {
                let rel = p - center;
                let dx = (rel.x * rel.x + rel.z * rel.z).sqrt() - radius;
                let dy = rel.y.abs() - half_height;
                let out = (dx.max(0.0) * dx.max(0.0) + dy.max(0.0) * dy.max(0.0)).sqrt();
                let inn = dx.max(dy).min(0.0);
                out + inn
            }
        }
    }
}

/// Composable signed distance tree supporting smooth blends (`SdfBlend`).
#[derive(Clone, Debug, PartialEq)]
pub enum SdfNode {
    /// Leaf analytic primitive.
    Primitive(SdfPrimitive),
    /// Smooth blend of two child SDF subtrees with fillet radius `k` (metres).
    Blend {
        /// Smooth CSG operator.
        op: SdfBlendOp,
        /// Smooth blend radius in metres (`0.0` = sharp CSG).
        k: f64,
        /// Left operand.
        a: Box<SdfNode>,
        /// Right operand.
        b: Box<SdfNode>,
    },
}

impl SdfNode {
    /// Convenience constructor for a smooth union (`SdfBlendOp::Union`).
    pub fn smooth_union(a: SdfNode, b: SdfNode, k: f64) -> Self {
        Self::Blend {
            op: SdfBlendOp::Union,
            k,
            a: Box::new(a),
            b: Box::new(b),
        }
    }

    /// Convenience constructor for a smooth subtraction (`SdfBlendOp::Subtract`).
    pub fn smooth_subtract(a: SdfNode, b: SdfNode, k: f64) -> Self {
        Self::Blend {
            op: SdfBlendOp::Subtract,
            k,
            a: Box::new(a),
            b: Box::new(b),
        }
    }

    /// Convenience constructor for a smooth intersection (`SdfBlendOp::Intersect`).
    pub fn smooth_intersect(a: SdfNode, b: SdfNode, k: f64) -> Self {
        Self::Blend {
            op: SdfBlendOp::Intersect,
            k,
            a: Box::new(a),
            b: Box::new(b),
        }
    }

    /// Evaluates the signed distance at `p`.
    pub fn eval(&self, p: DVec3) -> f64 {
        match self {
            SdfNode::Primitive(prim) => prim.eval(p),
            SdfNode::Blend { op, k, a, b } => {
                let da = a.eval(p);
                let db = b.eval(p);
                match op {
                    SdfBlendOp::Union => smin(da, db, *k),
                    SdfBlendOp::Subtract => smax(da, -db, *k),
                    SdfBlendOp::Intersect => smax(da, db, *k),
                }
            }
        }
    }

    /// Central-difference gradient (unnormalized outward direction) at `p`.
    pub fn gradient(&self, p: DVec3, eps: f64) -> DVec3 {
        let e = eps.max(1e-6);
        DVec3::new(
            self.eval(p + DVec3::new(e, 0.0, 0.0)) - self.eval(p - DVec3::new(e, 0.0, 0.0)),
            self.eval(p + DVec3::new(0.0, e, 0.0)) - self.eval(p - DVec3::new(0.0, e, 0.0)),
            self.eval(p + DVec3::new(0.0, 0.0, e)) - self.eval(p - DVec3::new(0.0, 0.0, e)),
        )
    }
}

/// Six canonical Kuhn tetrahedra decomposing a cube `(0..8)` along the main
/// diagonal `(0,0,0) -> (1,1,1)`. Guaranteed face-compatible across adjacent cubes.
/// Cube corner index encoding: bit 0 = +X, bit 1 = +Y, bit 2 = +Z.
const KUHN_TETS: [[usize; 4]; 6] = [
    [0, 1, 3, 7],
    [0, 1, 5, 7],
    [0, 2, 3, 7],
    [0, 2, 6, 7],
    [0, 4, 5, 7],
    [0, 4, 6, 7],
];

/// Extracts a deterministic, watertight manifold [`Solid`] from an [`SdfNode`]
/// inside `bounds` at resolution `voxel_size` (metres) using Kuhn 6-tetrahedra
/// marching tetrahedra.
pub fn extract_sdf_blend(
    node: &SdfNode,
    bounds: PartBounds3,
    voxel_size: f64,
) -> Result<Solid, String> {
    if !(voxel_size.is_finite() && voxel_size > 0.0) {
        return Err("voxel_size must be finite and positive".into());
    }
    // Pad bounds by 2 voxels so the zero isosurface is always strictly enclosed
    // inside the grid, guaranteeing a closed manifold mesh.
    let pad = DVec3::splat(voxel_size * 2.0);
    let min = bounds.min - pad;
    let max = bounds.max + pad;
    let span = max - min;
    let nx = ((span.x / voxel_size).ceil() as usize).max(2);
    let ny = ((span.y / voxel_size).ceil() as usize).max(2);
    let nz = ((span.z / voxel_size).ceil() as usize).max(2);
    let total_samples = (nx + 1)
        .checked_mul(ny + 1)
        .and_then(|v| v.checked_mul(nz + 1))
        .ok_or("SDF grid dimensions overflow")?;
    if total_samples > 4_000_000 {
        return Err(format!(
            "SDF grid ({nx}x{ny}x{nz}) exceeds 4M samples; increase voxel_size"
        ));
    }

    let dx = span.x / nx as f64;
    let dy = span.y / ny as f64;
    let dz = span.z / nz as f64;
    let idx_of =
        |ix: usize, iy: usize, iz: usize| -> usize { (iz * (ny + 1) + iy) * (nx + 1) + ix };
    let pos_of = |ix: usize, iy: usize, iz: usize| -> DVec3 {
        DVec3::new(
            min.x + ix as f64 * dx,
            min.y + iy as f64 * dy,
            min.z + iz as f64 * dz,
        )
    };

    // Sample SDF once per grid vertex. Break exact-zero ties deterministically
    // toward positive outside (+1e-12) so vertices never degenerate onto corners.
    let mut vals = vec![0.0f64; total_samples];
    for iz in 0..=nz {
        for iy in 0..=ny {
            for ix in 0..=nx {
                let mut v = node.eval(pos_of(ix, iy, iz));
                if v == 0.0 {
                    v = 1e-12;
                }
                vals[idx_of(ix, iy, iz)] = v;
            }
        }
    }

    let mut solid = Solid::default();
    let mut edge_verts: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    let grad_eps = voxel_size * 0.25;

    let mut get_edge_vertex =
        |a: usize, b: usize, pa: DVec3, pb: DVec3, va: f64, vb: f64, solid: &mut Solid| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&vid) = edge_verts.get(&key) {
                return vid;
            }
            let denom = vb - va;
            let t = if denom.abs() > 1e-18 {
                (-va / denom).clamp(1e-6, 1.0 - 1e-6)
            } else {
                0.5
            };
            let p = pa + (pb - pa) * t;
            let vid = solid.positions.len() as u32;
            solid.positions.push(p);
            edge_verts.insert(key, vid);
            vid
        };

    let emit_oriented_tri = |solid: &mut Solid, i0: u32, i1: u32, i2: u32| {
        if i0 == i1 || i1 == i2 || i2 == i0 {
            return;
        }
        let p0 = solid.positions[i0 as usize];
        let p1 = solid.positions[i1 as usize];
        let p2 = solid.positions[i2 as usize];
        let n = (p1 - p0).cross(p2 - p0);
        if n.length_squared() <= 1e-24 {
            return;
        }
        let centroid = (p0 + p1 + p2) * (1.0 / 3.0);
        let g = node.gradient(centroid, grad_eps);
        let tri = if n.dot(g) >= 0.0 {
            [i0, i1, i2]
        } else {
            [i0, i2, i1]
        };
        solid.push_triangle(tri, 0, &["sdf"]);
    };

    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                // 8 cube corners (bit 0 = +X, bit 1 = +Y, bit 2 = +Z).
                let mut c_idx = [0usize; 8];
                let mut c_pos = [DVec3::ZERO; 8];
                let mut c_val = [0.0f64; 8];
                let mut inside_mask = 0u8;
                for c in 0..8usize {
                    let gx = ix + (c & 1);
                    let gy = iy + ((c >> 1) & 1);
                    let gz = iz + ((c >> 2) & 1);
                    let id = idx_of(gx, gy, gz);
                    c_idx[c] = id;
                    c_pos[c] = pos_of(gx, gy, gz);
                    c_val[c] = vals[id];
                    if c_val[c] < 0.0 {
                        inside_mask |= 1 << c;
                    }
                }
                // Narrow-band skip: cells wholly inside or outside emit nothing.
                if inside_mask == 0 || inside_mask == 0xFF {
                    continue;
                }

                for tet in &KUHN_TETS {
                    let mut inside = [0usize; 4];
                    let mut outside = [0usize; 4];
                    let mut n_in = 0usize;
                    let mut n_out = 0usize;
                    for &corner in tet {
                        if c_val[corner] < 0.0 {
                            inside[n_in] = corner;
                            n_in += 1;
                        } else {
                            outside[n_out] = corner;
                            n_out += 1;
                        }
                    }

                    match n_in {
                        0 | 4 => {}
                        1 => {
                            let a = inside[0];
                            let (b, c, d) = (outside[0], outside[1], outside[2]);
                            let v0 = get_edge_vertex(
                                c_idx[a], c_idx[b], c_pos[a], c_pos[b], c_val[a], c_val[b],
                                &mut solid,
                            );
                            let v1 = get_edge_vertex(
                                c_idx[a], c_idx[c], c_pos[a], c_pos[c], c_val[a], c_val[c],
                                &mut solid,
                            );
                            let v2 = get_edge_vertex(
                                c_idx[a], c_idx[d], c_pos[a], c_pos[d], c_val[a], c_val[d],
                                &mut solid,
                            );
                            emit_oriented_tri(&mut solid, v0, v1, v2);
                        }
                        3 => {
                            let a = outside[0];
                            let (b, c, d) = (inside[0], inside[1], inside[2]);
                            let v0 = get_edge_vertex(
                                c_idx[a], c_idx[b], c_pos[a], c_pos[b], c_val[a], c_val[b],
                                &mut solid,
                            );
                            let v1 = get_edge_vertex(
                                c_idx[a], c_idx[c], c_pos[a], c_pos[c], c_val[a], c_val[c],
                                &mut solid,
                            );
                            let v2 = get_edge_vertex(
                                c_idx[a], c_idx[d], c_pos[a], c_pos[d], c_val[a], c_val[d],
                                &mut solid,
                            );
                            emit_oriented_tri(&mut solid, v0, v1, v2);
                        }
                        2 => {
                            let (a, b) = (inside[0], inside[1]);
                            let (c, d) = (outside[0], outside[1]);
                            let vac = get_edge_vertex(
                                c_idx[a], c_idx[c], c_pos[a], c_pos[c], c_val[a], c_val[c],
                                &mut solid,
                            );
                            let vad = get_edge_vertex(
                                c_idx[a], c_idx[d], c_pos[a], c_pos[d], c_val[a], c_val[d],
                                &mut solid,
                            );
                            let vbc = get_edge_vertex(
                                c_idx[b], c_idx[c], c_pos[b], c_pos[c], c_val[b], c_val[c],
                                &mut solid,
                            );
                            let vbd = get_edge_vertex(
                                c_idx[b], c_idx[d], c_pos[b], c_pos[d], c_val[b], c_val[d],
                                &mut solid,
                            );
                            // Quad (vac, vbc, vbd, vad) split consistently into 2 triangles.
                            emit_oriented_tri(&mut solid, vac, vbc, vbd);
                            emit_oriented_tri(&mut solid, vac, vbd, vad);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    if solid.triangles.is_empty() {
        return Err("SDF blend produced an empty surface inside the given bounds".into());
    }
    let _ = solid.canonicalize();
    Ok(solid)
}
