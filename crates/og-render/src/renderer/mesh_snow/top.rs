//! The upper surface of an object as one sheet: its upward faces, joined
//! where they meet whatever vertices the mesh gives each, so the snow over
//! them is one surface with the normals of what it lies on evened out, and
//! ends only where the sheet does.

use super::*;
use rustc_hash::FxHashMap;

/// The flattest a face can be turned from the sky and still carry snow.
const UPWARD: f32 = 0.15;

pub(super) struct Top {
    /// From the object's origin: a point and its normal.
    pub points: Vec<(Vec3, Vec3)>,
    /// Its faces, and which of their edges (bit k: corner k to the next)
    /// no other face joins on to.
    pub faces: Vec<([u32; 3], u8)>,
}

impl Top {
    /// The upward faces of a mesh under `turn`; `flat`: shaded by facet.
    pub fn of(data: &MeshData, turn: glam::Mat3, flat: bool) -> Top {
        let sign = turn.determinant().signum();
        let cofactor = glam::Mat3::from_cols(
            turn.y_axis.cross(turn.z_axis),
            turn.z_axis.cross(turn.x_axis),
            turn.x_axis.cross(turn.y_axis),
        );
        let mut faces = Vec::new();
        for tri in data.indices.as_chunks::<3>().0 {
            if tri.iter().any(|&i| i as usize >= data.vertices.len()) {
                continue;
            }
            let corners = tri.map(|i| &data.vertices[i as usize]);
            let p = corners.map(|v| turn * Vec3::from(v.position));
            let face = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero() * sign;
            if face.y < UPWARD {
                continue;
            }
            let n = corners.map(|v| {
                if flat {
                    face
                } else {
                    (cofactor * Vec3::from(v.normal) * sign).normalize_or(face)
                }
            });
            faces.push((p, n));
        }
        Self::weld(&faces)
    }

    /// Joins faces, each its corners and their normals.
    pub fn weld(faces: &[([Vec3; 3], [Vec3; 3])]) -> Top {
        let mut top = Top {
            points: Vec::new(),
            faces: Vec::with_capacity(faces.len()),
        };
        let mut ids = FxHashMap::default();
        let mut edges = FxHashMap::<(u32, u32), u32>::default();
        for (p, n) in faces {
            let mut face = [0; 3];
            for k in 0..3 {
                let place = (p[k] * 2048.0).round().to_array().map(|v| v as i32);
                let id = *ids.entry(place).or_insert(top.points.len() as u32);
                if id as usize == top.points.len() {
                    top.points.push((p[k], Vec3::ZERO));
                }
                // Each face counts by the angle it fills there, not by how
                // many triangles it is cut into.
                let along = |j: usize| (p[(k + j) % 3] - p[k]).normalize_or_zero();
                top.points[id as usize].1 += n[k] * along(1).angle_between(along(2));
                face[k] = id;
            }
            if face[0] == face[1] || face[1] == face[2] || face[2] == face[0] {
                continue;
            }
            for k in 0..3 {
                let (i, j) = (face[k], face[(k + 1) % 3]);
                *edges.entry((i.min(j), i.max(j))).or_insert(0) += 1;
            }
            top.faces.push((face, 0));
        }
        for (_, n) in &mut top.points {
            *n = n.normalize_or(Vec3::Y);
        }
        for (face, rim) in &mut top.faces {
            for k in 0..3 {
                let (i, j) = (face[k], face[(k + 1) % 3]);
                *rim |= u8::from(edges[&(i.min(j), i.max(j))] == 1) << k;
            }
        }
        top
    }
}
