//! Rasters the rules read: a grid of integer texels fixed to the world
//! (a height field, a control channel, a density map, a hole mask) and
//! how a position finds its texels. The host holds the texels
//! ([`Texels`] on the CPU, `cover_texel` in WGSL); the kernel interpolates.

use crate::fixed::{HEIGHT_UNITS, NONE, ONE, UNITS, smul_shr};
use bytemuck::{Pod, Zeroable};

/// Q16 shares (0..65536) as they are.
pub const FORMAT_SHARE: u32 = 0;
/// Heights in [`HEIGHT_UNITS`] per metre, an i32's bits.
pub const FORMAT_HEIGHT: u32 = 1;
/// Bytes (0..255), read as shares: 255 is whole.
pub const FORMAT_BYTE: u32 = 2;

/// A raster's place in the world: texel `(c, r)` of its data (`c` along x)
/// is global texel `first + (c, r)`, and a position `x` (units) stands at
/// global texel `floor(x · inv / 2^shift) / 256 + bias / 256` along each
/// axis. Every term is an integer the host computes once, so the CPU and
/// the GPU find the same texels for the same position, and every raster
/// over the same grid finds them alike whatever its extent (a region's
/// fields and its neighbour's agree).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct Raster {
    /// The global index of its first texel along x and z.
    pub first: [i32; 2],
    /// Its texels along x and z.
    pub size: [u32; 2],
    /// Texels per unit, by 2^shift / 256, per axis.
    pub inv: [u32; 2],
    /// Q8 texels added to every position's.
    pub bias: [i32; 2],
    pub shift: u32,
    /// [`FORMAT_SHARE`], [`FORMAT_HEIGHT`] or [`FORMAT_BYTE`].
    pub format: u32,
    /// A texel's size in units (rounded), for slopes.
    pub step: [u32; 2],
}

impl Raster {
    /// A raster of `size` texels `step` metres apart whose first texel is
    /// global texel `first` (texel `i` centred at `(i + offset) · step`
    /// metres from the world's origin).
    pub fn new(
        first: [i32; 2],
        size: [u32; 2],
        step: [f64; 2],
        offset: [f64; 2],
        format: u32,
    ) -> Self {
        // The largest shift that keeps the factor below 2^31 on both axes.
        let widest = step[0].min(step[1]);
        let mut shift = 48u32;
        while shift > 0 && (1u64 << shift) as f64 / widest >= (1u64 << 31) as f64 {
            shift -= 1;
        }
        let inv = [0, 1].map(|k| ((1u64 << shift) as f64 / step[k]).round() as u32);
        Raster {
            first,
            size,
            inv,
            bias: [0, 1].map(|k| (-offset[k] * 256.0).round() as i32),
            shift,
            format,
            step: [0, 1].map(|k| ((step[k] * f64::from(UNITS)).round() as u32).max(1)),
        }
    }

    /// The Q8 global texel coordinate of `x` (units) along `axis`.
    pub fn coordinate(&self, x: i32, axis: usize) -> i32 {
        smul_shr(x, self.inv[axis] as i32, self.shift) + self.bias[axis]
    }

    /// The texel of its data under `(x, z)` (the nearest below), held to
    /// its size.
    pub fn under(&self, x: i32, z: i32) -> [u32; 2] {
        [(x, 0), (z, 1)].map(|(p, axis)| {
            let i = (self.coordinate(p, axis) >> 8) - self.first[axis];
            i.clamp(0, self.size[axis] as i32 - 1) as u32
        })
    }
}

/// The host's texels: `raster`'s texel `(c, r)` of its data, both within
/// its size.
pub trait Texels: Sync {
    fn texel(&self, raster: u32, c: u32, r: u32) -> u32;
}

/// The rasters a placement reads and their texels.
pub struct Rasters<'a> {
    pub table: &'a [Raster],
    pub texels: &'a dyn Texels,
}

/// A raster's four texels around a position and the weights between them.
struct Corners {
    c: [u32; 2],
    r: [u32; 2],
    f: [i32; 2],
}

impl Rasters<'_> {
    fn corners(&self, id: u32, x: i32, z: i32) -> Corners {
        let r = &self.table[id as usize];
        let along = |axis: usize, p: i32| {
            let t = r.coordinate(p, axis);
            let i = (t >> 8) - r.first[axis];
            let last = r.size[axis] as i32 - 1;
            (
                [i.clamp(0, last) as u32, (i + 1).clamp(0, last) as u32],
                t & 255,
            )
        };
        let (c, fx) = along(0, x);
        let (row, fz) = along(1, z);
        Corners {
            c,
            r: row,
            f: [fx, fz],
        }
    }

    fn read(&self, id: u32, c: u32, r: u32) -> i32 {
        let v = self.texels.texel(id, c, r);
        match self.table[id as usize].format {
            FORMAT_BYTE => (v * 257 + (v >> 7)) as i32,
            _ => v as i32,
        }
    }

    fn bilinear(k: &Corners, at: impl Fn(u32, u32) -> i32) -> i32 {
        let lerp = |a: i32, b: i32, f: i32| a + (((b - a) * f) >> 8);
        let lo = lerp(at(k.c[0], k.r[0]), at(k.c[1], k.r[0]), k.f[0]);
        let hi = lerp(at(k.c[0], k.r[1]), at(k.c[1], k.r[1]), k.f[0]);
        lerp(lo, hi, k.f[1])
    }

    /// Raster `id` at `(x, z)`, bilinear: a Q16 share (shares and bytes) or
    /// a height ([`FORMAT_HEIGHT`]).
    pub fn sample(&self, id: u32, x: i32, z: i32) -> i32 {
        let k = self.corners(id, x, z);
        Self::bilinear(&k, |c, r| self.read(id, c, r))
    }

    /// A share raster at `(x, z)`, or `missing` with no raster.
    pub fn share(&self, id: u32, x: i32, z: i32, missing: u32) -> u32 {
        if id == NONE {
            return missing;
        }
        self.sample(id, x, z).clamp(0, ONE as i32) as u32
    }

    /// The texel under `(x, z)` (the nearest below), as stored.
    pub fn nearest(&self, id: u32, x: i32, z: i32) -> u32 {
        let k = self.corners(id, x, z);
        self.texels.texel(id, k.c[0], k.r[0])
    }

    /// The height field's slope at `(x, z)` (Q12 rise per run along x and
    /// z): each texel's central difference (one-sided at the edges), the
    /// steepest about 85° (11 to 1), bilinear between texels.
    pub fn gradient(&self, id: u32, x: i32, z: i32) -> [i32; 2] {
        let r = &self.table[id as usize];
        let k = self.corners(id, x, z);
        let last = [r.size[0] - 1, r.size[1] - 1];
        let node = |c: u32, row: u32| -> [i32; 2] {
            let along = |axis: usize| {
                let (lo, hi) = if axis == 0 {
                    (c.saturating_sub(1), (c + 1).min(last[0]))
                } else {
                    (row.saturating_sub(1), (row + 1).min(last[1]))
                };
                let n = hi as i32 - lo as i32;
                if n == 0 {
                    return 0;
                }
                let (a, b) = if axis == 0 {
                    (self.read(id, lo, row), self.read(id, hi, row))
                } else {
                    (self.read(id, c, lo), self.read(id, c, hi))
                };
                let dh = b.wrapping_sub(a).clamp(-(1 << 21) + 1, (1 << 21) - 1);
                (dh * 1024 / (n * r.step[axis] as i32)).clamp(-STEEPEST, STEEPEST)
            };
            [along(0), along(1)]
        };
        let g = [
            node(k.c[0], k.r[0]),
            node(k.c[1], k.r[0]),
            node(k.c[0], k.r[1]),
            node(k.c[1], k.r[1]),
        ];
        let lerp = |a: i32, b: i32, f: i32| a + (((b - a) * f) >> 8);
        [0, 1].map(|a| {
            let lo = lerp(g[0][a], g[1][a], k.f[0]);
            let hi = lerp(g[2][a], g[3][a], k.f[0]);
            lerp(lo, hi, k.f[1])
        })
    }
}

/// The steepest slope a gradient holds (Q12): 11 to 1, about 85°.
pub const STEEPEST: i32 = 11 << 12;

/// A slope (Q12 per axis) as the slope bands read it: tan² of its angle,
/// Q16.
pub fn steepness(g: [i32; 2]) -> i32 {
    let s = (g[0] * g[0]) as u32 + (g[1] * g[1]) as u32;
    (s >> 8) as i32
}

/// Deterministic `tan(x)` for `x` in `[0, pi/2)` using pure IEEE-754 arithmetic
/// (zero host libm calls; error < 1e-15 across `[0, 89.9 deg]`).
fn det_tan(x: f64) -> f64 {
    fn sin_cos_small(u: f64) -> (f64, f64) {
        let u2 = u * u;
        let s = u
            * (1.0
                + u2 * (-1.0 / 6.0
                    + u2 * (1.0 / 120.0
                        + u2 * (-1.0 / 5_040.0
                            + u2 * (1.0 / 362_880.0
                                + u2 * (-1.0 / 39_916_800.0
                                    + u2 * (1.0 / 6_227_020_800.0 - u2 / 1_307_674_368_000.0)))))));
        let c = 1.0
            + u2 * (-0.5
                + u2 * (1.0 / 24.0
                    + u2 * (-1.0 / 720.0
                        + u2 * (1.0 / 40_320.0
                            + u2 * (-1.0 / 3_628_800.0
                                + u2 * (1.0 / 479_001_600.0 - u2 / 87_178_291_200.0))))));
        (s, c)
    }
    if x > core::f64::consts::FRAC_PI_4 {
        let (s, c) = sin_cos_small(core::f64::consts::FRAC_PI_2 - x);
        c / s
    } else {
        let (s, c) = sin_cos_small(x);
        s / c
    }
}

/// An angle in degrees as [`steepness`] reads it (deterministic across hosts).
pub fn steepness_of_degrees(degrees: f64) -> i32 {
    let t = det_tan(degrees.clamp(0.0, 89.9).to_radians());
    let g = (t * 4096.0).min(f64::from(STEEPEST));
    (g * g / 256.0) as i32
}

/// A height in metres as [`FORMAT_HEIGHT`] stores it.
pub fn height_of(metres: f32) -> i32 {
    (metres * HEIGHT_UNITS as f32).floor() as i32
}
