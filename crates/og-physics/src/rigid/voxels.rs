//! Voxel grids as rapier has them ([`crate::voxels`]).

use super::{DIM, flat, parry, rp, v};
use crate::voxels::VoxelGrid;
use crate::{Error, ErrorKind, Result, SHAPE_VOXELS};
use og_core::glam::Vec3;
use parry::math::IVector;
use parry::shape::Voxels;

/// The shape of chunk `k` of `grid` at scale `s`, about the grid's corner;
/// `None` when nothing fills it.
pub(crate) fn chunk(grid: &VoxelGrid, s: Vec3, k: u32) -> Result<Option<rp::SharedShape>> {
    let edge = flat(s.abs()) * grid.cell;
    if (0..DIM).any(|i| edge[i] <= 0.0) {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("voxels need a scale other than 0, got {s}"),
        ));
    }
    if DIM == 2 && grid.size[2] != 1 {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("2D voxels are 1 deep, not {}", grid.size[2]),
        ));
    }
    let [lo, hi] = grid.bounds(k);
    let filled = |lo: [i32; 3], hi: [i32; 3]| {
        let mut cells: Vec<IVector> = Vec::new();
        for z in lo[2]..hi[2] {
            for y in lo[1]..hi[1] {
                for x in lo[0]..hi[0] {
                    if grid.built([x, y, z]) != 0 {
                        cells.push(key([x, y, z]));
                    }
                }
            }
        }
        cells
    };
    let own = filled(lo, hi);
    if own.is_empty() {
        return Ok(None);
    }
    let edge = v(edge);
    let mut shape = Voxels::new(edge, &own);
    // The cells beside the chunk hide its faces, and are no part of it: each
    // tells the shape of itself as a voxel of another one placed there.
    let mut beside = Voxels::new(edge, &[key([0; 3])]);
    for i in 0..DIM {
        let (mut below, mut above) = ([lo, hi], [lo, hi]);
        (below[0][i], below[1][i]) = (lo[i] - 1, lo[i]);
        (above[0][i], above[1][i]) = (hi[i], hi[i] + 1);
        for [lo, hi] in [below, above] {
            for at in filled(lo, hi) {
                beside.propagate_voxel_change(&mut shape, key([0; 3]), -at);
            }
        }
    }
    Ok(Some(rp::SharedShape::new(shape)))
}

fn key(at: [i32; 3]) -> IVector {
    let mut k = IVector::ZERO;
    for i in 0..DIM {
        k[i] = at[i];
    }
    k
}

/// The nearest point to `p` (in the shape's frame) of a face that shows, the
/// normal out of it, and whether `p` is in a filled cell. A point in none is
/// answered only by faces it is in front of: one behind them all is in the
/// next chunk, which answers for it. parry's own projection takes the faces
/// between two filled cells for faces too, and would push what sank past one
/// cell further in.
pub(crate) fn nearest_face(
    shape: &Voxels,
    p: rp::Vector,
    reach: f32,
) -> Option<(rp::Vector, rp::Vector, bool)> {
    let edge = shape.voxel_size();
    let at = shape.voxel_at_point(p);
    let inside = shape.voxel_state(at).is_some_and(|s| !s.is_empty());
    let search = |lo: IVector, hi: IVector| {
        let mut best: Option<(f32, rp::Vector, rp::Vector)> = None;
        for cell in shape.voxels_in_range(lo, hi) {
            if cell.state.is_empty() {
                continue;
            }
            let free = cell.state.free_faces().bits();
            let (from, to) = (cell.center - edge * 0.5, cell.center + edge * 0.5);
            for i in 0..DIM {
                for (bit, side) in [(1 << (2 * i), 1.0), (2 << (2 * i), -1.0)] {
                    if free & bit == 0 {
                        continue;
                    }
                    let mut on = p.max(from).min(to);
                    on[i] = if side > 0.0 { to[i] } else { from[i] };
                    if !inside && (p[i] - on[i]) * side < 0.0 {
                        continue;
                    }
                    let away = (p - on).length_squared();
                    if best.is_none_or(|(d, ..)| away < d) {
                        let mut normal = rp::Vector::ZERO;
                        normal[i] = side;
                        best = Some((away, on, normal));
                    }
                }
            }
        }
        best
    };
    let mut around = IVector::ZERO;
    for i in 0..DIM {
        around[i] = (reach / edge[i]).ceil().min(64.0) as i32 + 1;
    }
    let one = key([1; 3]);
    let mut found = search(at - around, at + around + one);
    if found.is_none() && inside {
        let [lo, hi] = shape.domain();
        found = search(lo, hi);
    }
    found.map(|(_, on, normal)| (on, normal, inside))
}

/// What the cell under `p`, in the grid's frame at scale 1, is made of: the
/// one behind the surface there, `normal` out of it.
pub(crate) fn material(grid: &VoxelGrid, p: Vec3, normal: Vec3) -> u32 {
    let p = flat(p) / grid.cell;
    let cell = |p: Vec3| p.floor().as_ivec3().to_array();
    let under = p - flat(normal) * 0.25;
    let here = grid.built(cell(under));
    if here != 0 {
        return here.into();
    }
    // A contact lies a little off the surface, and beside an edge its normal
    // leads past the cell: the filled one nearest.
    let mut best = (f32::MAX, 0);
    let deep = if DIM == 2 { 0..=0 } else { -1..=1 };
    for z in deep {
        for y in -1..=1 {
            for x in -1..=1 {
                let [i, j, k] = cell(under);
                let at = [i + x, j + y, k + z];
                let value = grid.built(at);
                let lo = Vec3::from_array(at.map(|x| x as f32));
                let away = (p - p.clamp(lo, lo + Vec3::ONE)).length_squared();
                if value != 0 && away < best.0 {
                    best = (away, value.into());
                }
            }
        }
    }
    best.1
}

/// Refuses voxels that are not a static collider of their own.
pub(crate) fn misplaced() -> Error {
    Error::new(
        ErrorKind::Invalid,
        format!(
            "og.Collider.shape {SHAPE_VOXELS} (voxels) is static ground: its entity has no og.RigidBody, no og.Parent chain that reaches one, and no instances; og.nav takes no voxels"
        ),
    )
}
