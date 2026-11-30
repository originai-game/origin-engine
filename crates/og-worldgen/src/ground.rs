//! The ground: the one query every cook-time reader of a terrain's heights
//! goes through (corridor skirts and banks, scatter, buildings, cliffs,
//! falls, the water's levels).
//!
//! The height at a point is the height on the triangle its cell is split
//! into, the diagonal whose ends differ less
//! (`og_core::math::heightfield_triangle`): the split terrain_vertex.wgsl
//! draws and the physics heightfield collides with, so nothing that stands
//! on, drapes over or reads its level off the ground sinks into or floats
//! over what is drawn. There is no bilinear reading of the ground.

use crate::region::{Field, Lattice};

/// A terrain's ground: its heights over a lattice and its holes.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub lattice: &'a Lattice,
    pub heights: &'a Field<f32>,
    /// One byte per cell of the heights' region (`(columns - 1) × (rows -
    /// 1)`), not 0 where the ground is cut away; `None`: no holes.
    pub holes: Option<&'a [u8]>,
}

/// The ground at a point: its height and the slope of the triangle there
/// (rise per metre along x and z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub height: f32,
    pub slope: [f32; 2],
}

impl At {
    /// The triangle's unit normal.
    pub fn normal(&self) -> [f32; 3] {
        let [dx, dz] = self.slope;
        let len = (dx * dx + 1.0 + dz * dz).sqrt();
        [-dx / len, 1.0 / len, -dz / len]
    }

    /// The triangle's steepest rise per metre.
    pub fn gradient(&self) -> f32 {
        let [dx, dz] = self.slope;
        (dx * dx + dz * dz).sqrt()
    }
}

impl<'a> Ground<'a> {
    /// The ground of `heights` on `lattice`, without holes.
    pub fn new(lattice: &'a Lattice, heights: &'a Field<f32>) -> Ground<'a> {
        Ground {
            lattice,
            heights,
            holes: None,
        }
    }

    /// The ground at world `(x, z)`; `None` outside the heights.
    pub fn at(&self, x: f64, z: f64) -> Option<At> {
        value(self.lattice, self.heights, x, z)
    }

    /// The ground at world `(x, z)`, the point clamped onto the heights.
    pub fn clamped(&self, x: f64, z: f64) -> At {
        let [x, z] = clamp(self.lattice, self.heights, x, z);
        self.at(x, z).unwrap_or(At {
            height: 0.0,
            slope: [0.0; 2],
        })
    }

    /// The height at world `(x, z)`; `None` outside the heights.
    pub fn height(&self, x: f64, z: f64) -> Option<f32> {
        self.at(x, z).map(|a| a.height)
    }

    /// The unit normal at world `(x, z)`; `None` outside the heights.
    pub fn normal(&self, x: f64, z: f64) -> Option<[f32; 3]> {
        self.at(x, z).map(|a| a.normal())
    }

    /// The steepest rise per metre at world `(x, z)`; `None` outside the
    /// heights.
    pub fn slope(&self, x: f64, z: f64) -> Option<f32> {
        self.at(x, z).map(|a| a.gradient())
    }

    /// Whether the cell under world `(x, z)` is cut away (outside the
    /// heights it is).
    pub fn hole(&self, x: f64, z: f64) -> bool {
        let Some((c, r, ..)) = cell(self.lattice, self.heights, x, z) else {
            return true;
        };
        self.holes
            .is_some_and(|h| h[r * (self.heights.region.columns() - 1) + c] != 0)
    }
}

/// The cell of `f` under world `(x, z)` and the point's place in it (0 to
/// 1 along x and z); the last row and column belong to the cell before
/// them. `None` outside the field.
fn cell(lattice: &Lattice, f: &Field<f32>, x: f64, z: f64) -> Option<(usize, usize, f32, f32)> {
    let region = f.region;
    let first = region.index(0, 0);
    let axis = |v: f64, spacing: f64, first: i64, n: usize| {
        let g = v / spacing;
        let i = g.floor();
        let mut k = i as i64 - first;
        let mut t = (g - i) as f32;
        if k == n as i64 - 1 && n > 1 {
            k -= 1;
            t = 1.0;
        }
        (k >= 0 && k + 1 < n as i64).then_some((k as usize, t))
    };
    let (c, fx) = axis(x, lattice.spacing[0], first[0], region.columns())?;
    let (r, fz) = axis(z, lattice.spacing[1], first[1], region.rows())?;
    Some((c, r, fx, fz))
}

/// World `(x, z)` clamped onto `f`'s samples.
fn clamp(lattice: &Lattice, f: &Field<f32>, x: f64, z: f64) -> [f64; 2] {
    let first = lattice.position(f.region.index(0, 0));
    let last = [
        first[0] + (f.region.columns() - 1) as f64 * lattice.spacing[0],
        first[1] + (f.region.rows() - 1) as f64 * lattice.spacing[1],
    ];
    [x.clamp(first[0], last[0]), z.clamp(first[1], last[1])]
}

/// Any field at world `(x, z)` read as the ground is (a density, a mask,
/// a level): on the triangle its cell splits into, with that triangle's
/// slope per metre. `None` outside the field.
pub fn value(lattice: &Lattice, f: &Field<f32>, x: f64, z: f64) -> Option<At> {
    let (c, r, fx, fz) = cell(lattice, f, x, z)?;
    let columns = f.region.columns();
    let at = |c: usize, r: usize| f.data[r * columns + c];
    let h = [at(c, r), at(c + 1, r), at(c, r + 1), at(c + 1, r + 1)];
    let (height, gx, gz) = og_core::math::heightfield_triangle(h, fx, fz);
    Some(At {
        height,
        slope: [
            gx / lattice.spacing[0] as f32,
            gz / lattice.spacing[1] as f32,
        ],
    })
}

/// [`value`] with the point clamped onto the field.
pub fn clamped(lattice: &Lattice, f: &Field<f32>, x: f64, z: f64) -> f32 {
    let [x, z] = clamp(lattice, f, x, z);
    value(lattice, f, x, z).map_or(0.0, |a| a.height)
}
