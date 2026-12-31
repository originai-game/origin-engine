//! XPBD soft volumes: explicit velocities and area-lumped masses, edge
//! compliance and centroid-relative volume constraints, with two-way solids.
//!
//! Determinism: `+ - * /` and `sqrt` on f32 in a fixed order (edges in
//! index order, the volume's gradient by triangle order); the state is the
//! points with the surface they were built as, saved in the og.physics
//! block's trailer.

use crate::MeshDesc;
use crate::schema::{SOFT_BOX, SOFT_MESH, SoftBody};
use crate::xpbd::{ScratchCell, Solids, link};
use og_core::glam::{Quat, Vec3};
use og_core::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a soft volume was built from: a change rebuilds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SoftKey {
    shape: u32,
    detail: u32,
    mesh: u64,
    mesh_revision: u64,
    radius: u32,
    size: [u32; 3],
    pin_top: u32,
}

impl SoftKey {
    pub fn of(s: &SoftBody, mesh_revision: u64) -> SoftKey {
        SoftKey {
            shape: s.shape,
            detail: s.detail,
            mesh: if s.shape == SOFT_MESH { s.mesh } else { 0 },
            mesh_revision: if s.shape == SOFT_MESH {
                mesh_revision
            } else {
                0
            },
            radius: s.radius.to_bits(),
            size: s.size.to_array().map(f32::to_bits),
            pin_top: s.pin_top.to_bits(),
        }
    }
}

#[derive(Debug, Default)]
struct SoftScratch {
    touch: crate::touch::Touch,
    w: Vec<f32>,
    grads: Vec<Vec3>,
    before: Vec<Vec3>,
    edge_lambda: Vec<f32>,
    tetra_lambda: Vec<f32>,
    rest_tet_volumes: Vec<f32>,
}

/// A soft volume's points as the last step left them, and the surface they
/// were built as.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct SoftState {
    pub key: SoftKey,
    pub points: Vec<Vec3>,
    pub velocities: Vec<Vec3>,
    pub inv_mass: Vec<f32>,
    /// Each point at rest in the entity's space (pins follow it there).
    rest: Vec<Vec3>,
    /// The points `pinTop` holds, ascending.
    pinned: Vec<u32>,
    /// The surface's triangles, wound outwards (2D: a fan over the ring,
    /// for drawing; the ring is the points in order, anticlockwise).
    pub triangles: Vec<[u32; 3]>,
    /// The edges held (a, b, rest length), a < b, ascending.
    edges: Vec<(u32, u32, f32)>,
    /// The volume (2D: area) at rest.
    pub rest_volume: f32,
    flat: bool,
    #[serde(skip)]
    scratch: ScratchCell<SoftScratch>,
}

/// The midpoint of edge (a, b) of an icosphere being divided, made once.
fn midpoint(points: &mut Vec<Vec3>, cache: &mut BTreeMap<(u32, u32), u32>, a: u32, b: u32) -> u32 {
    let key = (a.min(b), a.max(b));
    if let Some(&i) = cache.get(&key) {
        return i;
    }
    let p = ((points[a as usize] + points[b as usize]) * 0.5).normalize();
    points.push(p);
    let i = points.len() as u32 - 1;
    cache.insert(key, i);
    i
}

/// A unit icosphere divided `detail` times (12, 42, 162, 642 points).
fn icosphere(detail: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let t = (1.0 + 5.0f32.sqrt()) * 0.5;
    let mut points: Vec<Vec3> = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let mut tris: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..detail.min(3) {
        let mut cache = BTreeMap::new();
        let mut next = Vec::with_capacity(tris.len() * 4);
        for [a, b, c] in tris {
            let ab = midpoint(&mut points, &mut cache, a, b);
            let bc = midpoint(&mut points, &mut cache, b, c);
            let ca = midpoint(&mut points, &mut cache, c, a);
            next.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        tris = next;
    }
    (points, tris)
}

/// The surface of a box of `size`, each face a grid of `n` × `n` cells,
/// its points shared along the edges.
fn box_surface(size: Vec3, n: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mut index: BTreeMap<[u32; 3], u32> = BTreeMap::new();
    let mut points = Vec::new();
    let mut tris = Vec::new();
    let mut at = |c: [u32; 3], points: &mut Vec<Vec3>| -> u32 {
        *index.entry(c).or_insert_with(|| {
            let f = |k: usize| (c[k] as f32 / n as f32 - 0.5) * size[k];
            points.push(Vec3::new(f(0), f(1), f(2)));
            points.len() as u32 - 1
        })
    };
    // Each face: its axis, the side it is on, and two in-plane axes whose
    // cross product points along the axis (flipped on the low side).
    for axis in 0..3usize {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for side in [0, n] {
            for j in 0..n {
                for i in 0..n {
                    let corner = |di: u32, dj: u32| {
                        let mut c = [0u32; 3];
                        c[axis] = side;
                        c[u] = i + di;
                        c[v] = j + dj;
                        c
                    };
                    let a = at(corner(0, 0), &mut points);
                    let b = at(corner(1, 0), &mut points);
                    let c = at(corner(1, 1), &mut points);
                    let d = at(corner(0, 1), &mut points);
                    if side == n {
                        tris.extend_from_slice(&[[a, b, c], [a, c, d]]);
                    } else {
                        tris.extend_from_slice(&[[a, c, b], [a, d, c]]);
                    }
                }
            }
        }
    }
    (points, tris)
}

/// A mesh's vertices with those at the same position merged (a glTF
/// splits them along seams), and its triangles over them.
fn welded(mesh: &MeshDesc) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mut index: BTreeMap<[u32; 3], u32> = BTreeMap::new();
    let mut points = Vec::new();
    let remap: Vec<u32> = mesh
        .positions
        .iter()
        .map(|p| {
            *index
                .entry(p.to_array().map(|x| {
                    if x == 0.0 {
                        0.0f32.to_bits()
                    } else {
                        x.to_bits()
                    }
                }))
                .or_insert_with(|| {
                    points.push(*p);
                    points.len() as u32 - 1
                })
        })
        .collect();
    let tris = mesh
        .indices
        .iter()
        .filter_map(|t| {
            let m = t.map(|i| remap.get(i as usize).copied());
            let [Some(a), Some(b), Some(c)] = m else {
                return None;
            };
            (a != b && b != c && c != a).then_some([a, b, c])
        })
        .collect();
    (points, tris)
}

/// A closed surface's volume: the signed tetrahedra from the origin.
fn volume3(points: &[Vec3], tris: &[[u32; 3]]) -> f32 {
    let origin = centroid(points);
    let mut v = 0.0;
    for &[a, b, c] in tris {
        let (pa, pb, pc) = (
            points[a as usize] - origin,
            points[b as usize] - origin,
            points[c as usize] - origin,
        );
        v += pa.dot(pb.cross(pc));
    }
    v / 6.0
}

/// A ring's area in xy (positive anticlockwise).
fn area2(points: &[Vec3]) -> f32 {
    let origin = centroid(points);
    let n = points.len();
    let mut a = 0.0;
    for i in 0..n {
        let (p, q) = (points[i] - origin, points[(i + 1) % n] - origin);
        a += p.x * q.y - q.x * p.y;
    }
    a * 0.5
}

fn centroid(points: &[Vec3]) -> Vec3 {
    let first = points.first().copied().unwrap_or(Vec3::ZERO);
    first + points.iter().fold(Vec3::ZERO, |s, p| s + (*p - first)) / points.len().max(1) as f32
}

impl SoftState {
    /// Built at the entity's pose (`origin`, `rotation`); `mesh` is the
    /// registered mesh SOFT_MESH names. 2D builds a ring in the xy plane.
    pub fn new(
        soft: &SoftBody,
        origin: Vec3,
        rotation: Quat,
        flat: bool,
        mesh: Option<&MeshDesc>,
        mesh_revision: u64,
    ) -> Result<SoftState> {
        let detail = soft.detail.min(7);
        let (mut rest, mut triangles): (Vec<Vec3>, Vec<[u32; 3]>);
        if flat {
            rest = if soft.shape == SOFT_BOX {
                let n = detail + 1;
                let (w, h) = (soft.size.x.max(0.01), soft.size.y.max(0.01));
                let mut ring = Vec::new();
                let corners = [
                    Vec3::new(-w, -h, 0.0) * 0.5,
                    Vec3::new(w, -h, 0.0) * 0.5,
                    Vec3::new(w, h, 0.0) * 0.5,
                    Vec3::new(-w, h, 0.0) * 0.5,
                ];
                for k in 0..4 {
                    let (a, b) = (corners[k], corners[(k + 1) % 4]);
                    for i in 0..n {
                        ring.push(a + (b - a) * (i as f32 / n as f32));
                    }
                }
                ring
            } else if soft.shape == SOFT_MESH {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    "og.SoftBody.shape mesh is 3D only: the 2D profile takes sphere or box",
                ));
            } else {
                let n = 12u32 << detail.min(3);
                let r = soft.radius.max(0.01);
                (0..n)
                    .map(|i| {
                        let a = std::f32::consts::TAU * i as f32 / n as f32;
                        let (s, c) = og_core::math::sin_cos(a);
                        Vec3::new(c * r, s * r, 0.0)
                    })
                    .collect()
            };
            triangles = (1..rest.len() as u32 - 1).map(|i| [0, i, i + 1]).collect();
        } else {
            (rest, triangles) = match soft.shape {
                SOFT_BOX => box_surface(soft.size.max(Vec3::splat(0.01)), detail + 1),
                SOFT_MESH => {
                    let mesh = mesh.ok_or_else(|| {
                        Error::new(
                            ErrorKind::NotFound,
                            format!(
                                "og.SoftBody.mesh {} is not a registered mesh (og.physics.setMesh)",
                                soft.mesh
                            ),
                        )
                    })?;
                    welded(mesh)
                }
                _ => {
                    let (p, t) = icosphere(detail);
                    let r = soft.radius.max(0.01);
                    (p.into_iter().map(|p| p * r).collect(), t)
                }
            };
            if rest.len() < 4 || triangles.len() < 4 {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    format!("og.SoftBody.mesh {} has no closed surface", soft.mesh),
                ));
            }
        }
        // Wound outwards: a positive volume (2D: an anticlockwise ring).
        let rest_volume = if flat {
            if area2(&rest) < 0.0 {
                rest.reverse();
            }
            area2(&rest)
        } else {
            if volume3(&rest, &triangles) < 0.0 {
                for t in &mut triangles {
                    t.swap(1, 2);
                }
            }
            volume3(&rest, &triangles)
        };
        let mut edges: Vec<(u32, u32)> = if flat {
            let n = rest.len() as u32;
            (0..n)
                .map(|i| (i.min((i + 1) % n), i.max((i + 1) % n)))
                .collect()
        } else {
            triangles
                .iter()
                .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
                .map(|(a, b)| (a.min(b), a.max(b)))
                .collect()
        };
        edges.sort_unstable();
        edges.dedup();
        let edges = edges
            .into_iter()
            .map(|(a, b)| (a, b, (rest[b as usize] - rest[a as usize]).length()))
            .collect();
        let pinned = if soft.pin_top > 0.0 {
            let top = rest.iter().fold(f32::MIN, |m, p| m.max(p.y));
            (0..rest.len() as u32)
                .filter(|&i| rest[i as usize].y >= top - soft.pin_top)
                .collect()
        } else {
            Vec::new()
        };
        let rotation = if flat { Quat::IDENTITY } else { rotation };
        let points: Vec<Vec3> = rest.iter().map(|p| origin + rotation * *p).collect();
        Ok(SoftState {
            key: SoftKey::of(soft, mesh_revision),
            velocities: vec![Vec3::ZERO; points.len()],
            inv_mass: og_core::math::inverse_vertex_areas(&rest, &triangles),
            points,
            rest,
            pinned,
            triangles,
            edges,
            rest_volume,
            flat,
            scratch: ScratchCell::default(),
        })
    }

    /// Every point at rest on the entity, at rest (SIMULATION_VISUAL).
    pub fn hold(&mut self, origin: Vec3, rotation: Quat) {
        let rotation = if self.flat { Quat::IDENTITY } else { rotation };
        for (p, r) in self.points.iter_mut().zip(&self.rest) {
            *p = origin + rotation * *r;
        }
        self.velocities.fill(Vec3::ZERO);
    }

    /// The points `pinTop` holds, ascending.
    pub fn pinned(&self) -> &[u32] {
        &self.pinned
    }

    /// Whether it is a ring in the xy plane (2D).
    pub fn flat(&self) -> bool {
        self.flat
    }

    pub fn surface(&mut self, id: u64, radius: f32) -> crate::flex::Surface<'_> {
        let faces = if self.flat {
            crate::flex::Faces::Ring
        } else {
            crate::flex::Faces::Shell(&self.triangles)
        };
        crate::flex::Surface {
            id,
            radius,
            points: &mut self.points,
            velocities: &mut self.velocities,
            weights: &self.scratch.0.w,
            faces,
        }
    }

    /// Its volume (2D: area) now.
    pub fn volume(&self) -> f32 {
        if self.flat {
            area2(&self.points)
        } else {
            volume3(&self.points, &self.triangles)
        }
    }

    /// The mean of its points.
    pub fn center(&self) -> Vec3 {
        centroid(&self.points)
    }

    /// One tick of `substeps` steps: integrate with gravity, then
    /// `iterations` passes of pins, edges, the volume and collisions; then
    /// friction against what it touches.
    pub fn step(
        &mut self,
        soft: &SoftBody,
        dt: f32,
        gravity: Vec3,
        origin: Vec3,
        rotation: Quat,
        solids: &dyn Solids,
    ) {
        if dt <= 0.0 || soft.substeps == 0 {
            return;
        }
        let n = self.points.len();
        let flat = self.flat;
        let z = origin.z;
        let rotation = if flat { Quat::IDENTITY } else { rotation };
        let planar = |p: Vec3| if flat { Vec3::new(p.x, p.y, z) } else { p };
        let substeps = soft.substeps.clamp(1, 16);
        let ds = dt / substeps as f32;
        let keep = crate::xpbd::keep_per_substep(soft.damping, dt, substeps);
        let g = gravity * soft.gravity_scale;
        let stiffness = soft.stiffness.max(0.0);
        let target = self.rest_volume * soft.pressure.clamp(0.0, 4.0);
        let volume_stiffness = if soft.pressure > 0.0 {
            soft.volume_stiffness.max(0.0)
        } else {
            0.0
        };
        let thickness = soft.thickness.max(0.0);
        let mut scratch = std::mem::take(&mut self.scratch.0);
        scratch.w.clear();
        scratch.w.reserve(n);
        for &inv_m in &self.inv_mass {
            scratch.w.push(if soft.density > 0.0 {
                inv_m / soft.density
            } else {
                0.0
            });
        }
        for &i in &self.pinned {
            scratch.w[i as usize] = 0.0;
        }
        let sum_w: f32 = scratch.w.iter().copied().sum();
        let use_tetra = !flat && soft.tetra_stiffness > 0.0 && soft.pressure > 0.0;
        if use_tetra && scratch.rest_tet_volumes.len() != self.triangles.len() {
            let rest_center = centroid(&self.rest);
            scratch.rest_tet_volumes.clear();
            scratch.rest_tet_volumes.reserve(self.triangles.len());
            for ids in &self.triangles {
                let [ra, rb, rc] = ids.map(|i| self.rest[i as usize] - rest_center);
                scratch.rest_tet_volumes.push(ra.dot(rb.cross(rc)) / 6.0);
            }
        }
        scratch.grads.clear();
        scratch.grads.resize(n, Vec3::ZERO);
        scratch.touch.begin();
        for _ in 0..substeps {
            scratch.before.clear();
            scratch.before.extend_from_slice(&self.points);
            scratch.edge_lambda.clear();
            scratch.edge_lambda.resize(self.edges.len(), 0.0);
            let mut volume_lambda = 0.0;
            if use_tetra {
                scratch.tetra_lambda.clear();
                scratch.tetra_lambda.resize(self.triangles.len(), 0.0);
            }
            for &pin in &self.pinned {
                let i = pin as usize;
                self.points[i] = origin + rotation * self.rest[i];
            }
            for i in 0..n {
                if scratch.w[i] == 0.0 {
                    continue;
                }
                // Damp velocity relative to the air. Wind is a velocity, not an acceleration.
                self.velocities[i] = self.velocities[i] * keep
                    + solids.air(self.points[i]) * (1.0 - keep)
                    + (g + solids.acceleration(self.points[i])) * ds;
                if let Some((depth, wvel, wacc)) = solids.water(self.points[i]) {
                    let ratio = if soft.pressure > 0.0 {
                        (1.8 / soft.density.max(0.25)).min(2.5)
                    } else {
                        (0.65 / soft.density.max(0.25)).min(0.9)
                    };
                    crate::xpbd::apply_water(
                        &mut self.velocities[i],
                        g,
                        ds,
                        depth,
                        thickness.max(0.08),
                        wvel,
                        wacc,
                        ratio,
                        4.0,
                    );
                }
                self.points[i] = planar(self.points[i] + self.velocities[i] * ds);
            }
            for _ in 0..soft.iterations.min(64) {
                if stiffness > 0.0 {
                    for (k, &(a, b, rest)) in self.edges.iter().enumerate() {
                        let (a, b) = (a as usize, b as usize);
                        link(
                            &mut self.points,
                            a,
                            b,
                            rest,
                            (scratch.w[a], scratch.w[b]),
                            stiffness,
                            ds,
                            &mut scratch.edge_lambda[k],
                        );
                    }
                }
                if volume_stiffness > 0.0 {
                    self.restore_volume(
                        target,
                        volume_stiffness,
                        ds,
                        &mut volume_lambda,
                        &scratch.w,
                        &mut scratch.grads,
                    );
                }
                if use_tetra {
                    self.restore_tetrahedra(
                        soft,
                        ds,
                        &scratch.w,
                        sum_w,
                        &scratch.rest_tet_volumes,
                        &mut scratch.tetra_lambda,
                    );
                }
            }
            for (i, old) in scratch.before.iter().enumerate() {
                self.velocities[i] = (self.points[i] - *old) / ds;
            }
            if thickness > 0.0 {
                scratch.touch.meet(
                    solids,
                    &scratch.before,
                    &mut self.points,
                    &mut self.velocities,
                    &scratch.w,
                    thickness,
                    soft.friction.clamp(0.0, 1.0),
                    true,
                );
                for p in &mut self.points {
                    *p = planar(*p);
                }
            }
        }
        self.scratch.0 = scratch;
    }

    /// One pass of the volume constraint (Müller et al. 2007): every point
    /// moved along the volume's gradient by the share that restores it.
    fn restore_volume(
        &mut self,
        target: f32,
        k: f32,
        h: f32,
        lambda: &mut f32,
        w: &[f32],
        grads: &mut [Vec3],
    ) {
        let n = self.points.len();
        let c = self.volume() - target;
        if self.flat {
            for (i, g) in grads.iter_mut().enumerate() {
                let (prev, next) = (self.points[(i + n - 1) % n], self.points[(i + 1) % n]);
                *g = Vec3::new(next.y - prev.y, prev.x - next.x, 0.0) * 0.5;
            }
        } else {
            grads.fill(Vec3::ZERO);
            let origin = self.center();
            for &[a, b, c] in &self.triangles {
                let (pa, pb, pc) = (
                    self.points[a as usize] - origin,
                    self.points[b as usize] - origin,
                    self.points[c as usize] - origin,
                );
                grads[a as usize] += pb.cross(pc) / 6.0;
                grads[b as usize] += pc.cross(pa) / 6.0;
                grads[c as usize] += pa.cross(pb) / 6.0;
            }
        }
        let mut denom = 0.0;
        for (wi, g) in w.iter().zip(grads.iter()) {
            denom += wi * g.length_squared();
        }
        if denom <= 1e-12 {
            return;
        }
        let alpha = 1.0 / (k * h * h);
        let dl = (-c - alpha * *lambda) / (denom + alpha);
        *lambda += dl;
        for i in 0..n {
            if w[i] > 0.0 {
                self.points[i] += grads[i] * (dl * w[i]);
            }
        }
    }

    /// Hydrostatic Neo-Hookean energy (J - 1)^2 over the centroid fan.
    /// The virtual centroid's gradient is distributed over every vertex via
    /// deferred `global_shift`, keeping the pass exact in O(T + N) time.
    fn restore_tetrahedra(
        &mut self,
        soft: &SoftBody,
        h: f32,
        w: &[f32],
        sum_w: f32,
        rest_volumes: &[f32],
        lambda: &mut [f32],
    ) {
        let n = self.points.len();
        if n == 0 {
            return;
        }
        let inv_n = 1.0 / n as f32;
        let anchor = self.points[0];
        let mut local_offset_sum = self
            .points
            .iter()
            .fold(Vec3::ZERO, |s, p| s + (*p - anchor));
        let mut global_shift = Vec3::ZERO;
        for (k, ids) in self.triangles.iter().enumerate() {
            let rest = rest_volumes[k];
            if rest.abs() < 1e-12 {
                continue;
            }
            let ids = ids.map(|i| i as usize);
            let center = anchor + (local_offset_sum + global_shift * sum_w) * inv_n;
            let [a, b, c] = ids.map(|i| self.points[i] + global_shift * w[i] - center);
            let volume = a.dot(b.cross(c)) / 6.0;
            let inv_6rest = 1.0 / (6.0 * rest);
            let gradients = [
                b.cross(c) * inv_6rest,
                c.cross(a) * inv_6rest,
                a.cross(b) * inv_6rest,
            ];
            let reference = (gradients[0] + gradients[1] + gradients[2]) * inv_n;
            let alpha = 1.0 / (soft.tetra_stiffness * h * h * rest.abs());
            let w_tri = w[ids[0]] + w[ids[1]] + w[ids[2]];
            let mut denom = alpha + (sum_w - w_tri).max(0.0) * reference.length_squared();
            for m in 0..3 {
                denom += w[ids[m]] * (gradients[m] - reference).length_squared();
            }
            let dl = (-(volume / rest - soft.pressure) - alpha * lambda[k]) / denom;
            lambda[k] += dl;
            global_shift -= reference * dl;
            for m in 0..3 {
                let dp = gradients[m] * (w[ids[m]] * dl);
                self.points[ids[m]] += dp;
                local_offset_sum += dp;
            }
        }
        if global_shift != Vec3::ZERO {
            for (p, &wi) in self.points.iter_mut().zip(w.iter()) {
                *p += global_shift * wi;
            }
        }
    }
}
