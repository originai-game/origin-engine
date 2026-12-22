//! Procedural noise on a seed: Perlin, simplex, Worley (cellular), analytic
//! derivatives, curl noise, periodic variants and fractal sums ([`Fbm`]).
//! The one owner of CPU procedural noise.
//!
//! Determinism: every lattice corner is hashed statelessly with
//! [`crate::hash::pcg`] (matching GPU `hash.wgsl` operation for operation) —
//! no 256-entry permutation table, no thread-local cache thrashing, no hidden
//! periodicity. Arithmetic uses only IEEE-754 `+ - * /`, `floor` and `sqrt` on
//! `f32`, so the same seed gives bit-identical fields on every host.

use crate::hash::{pcg, unit24};
use std::f32::consts::SQRT_2;

/// 16 evenly spaced unit-length 2D gradients on the circle (`cos(k·π/8), sin(k·π/8)`).
/// Unit length eliminates the 41% diagonal anisotropy of unnormalized 8-direction tables.
const GRAD2: [[f32; 2]; 16] = [
    [1.0, 0.0],
    [0.923_879_5, 0.382_683_43],
    [0.707_106_77, 0.707_106_77],
    [0.382_683_43, 0.923_879_5],
    [0.0, 1.0],
    [-0.382_683_43, 0.923_879_5],
    [-0.707_106_77, 0.707_106_77],
    [-0.923_879_5, 0.382_683_43],
    [-1.0, 0.0],
    [-0.923_879_5, -0.382_683_43],
    [-0.707_106_77, -0.707_106_77],
    [-0.382_683_43, -0.923_879_5],
    [0.0, -1.0],
    [0.382_683_43, -0.923_879_5],
    [0.707_106_77, -0.707_106_77],
    [0.923_879_5, -0.382_683_43],
];

/// Ken Perlin's 12 cube-edge 3D gradients (each of length √2), indexed
/// uniformly without the 4-slot tetrahedral bias of a 16-entry table.
const GRAD3: [[f32; 3]; 12] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
];

/// A coordinate noise is sampled at: `f32`, or `f64` where the world is large.
/// Each noise finds its cell and the place within it at this precision; the
/// rest is `f32`.
trait Coord:
    Copy + std::ops::Add<Output = Self> + std::ops::Sub<Output = Self> + std::ops::Mul<Output = Self>
{
    /// The 2D and 3D simplex skews and unskews.
    const F2: Self;
    const G2: Self;
    const F3: Self;
    const G3: Self;
    fn floor(self) -> Self;
    /// A whole coordinate as the cell its corner hashes by.
    fn cell(self) -> i32;
    fn to_f32(self) -> f32;
}

impl Coord for f32 {
    const F2: f32 = 0.366_025_42;
    const G2: f32 = 0.211_324_87;
    const F3: f32 = 1.0 / 3.0;
    const G3: f32 = 1.0 / 6.0;
    #[inline]
    fn floor(self) -> f32 {
        self.floor()
    }
    #[inline]
    fn cell(self) -> i32 {
        self as i32
    }
    #[inline]
    fn to_f32(self) -> f32 {
        self
    }
}

impl Coord for f64 {
    const F2: f64 = 0.366_025_403_784_438_65;
    const G2: f64 = 0.211_324_865_405_187_1;
    const F3: f64 = 1.0 / 3.0;
    const G3: f64 = 1.0 / 6.0;
    #[inline]
    fn floor(self) -> f64 {
        self.floor()
    }
    /// Its low 32 bits: cells past an `i32` repeat every 2^32.
    #[inline]
    fn cell(self) -> i32 {
        self as i64 as i32
    }
    #[inline]
    fn to_f32(self) -> f32 {
        self as f32
    }
}

/// What each axis and the seed are multiplied by in a lattice corner's hash.
const HASH_X: u32 = 73_856_093;
const HASH_Y: u32 = 19_349_663;
const HASH_Z: u32 = 83_492_791;
const HASH_SEED: u32 = 0x9e37_79b9;

#[inline]
fn hash2i(x: i32, y: i32, seed: u32) -> u32 {
    let h = (x as u32).wrapping_mul(HASH_X)
        ^ (y as u32).wrapping_mul(HASH_Y)
        ^ seed.wrapping_mul(HASH_SEED);
    pcg(h)
}

#[inline]
fn hash3i(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let h = (x as u32).wrapping_mul(HASH_X)
        ^ (y as u32).wrapping_mul(HASH_Y)
        ^ (z as u32).wrapping_mul(HASH_Z)
        ^ seed.wrapping_mul(HASH_SEED);
    pcg(h)
}

#[inline]
fn wrap_coord(i: i32, period: u32) -> i32 {
    if period == 0 {
        i
    } else {
        i.rem_euclid(period as i32)
    }
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn dfade(t: f32) -> f32 {
    30.0 * t * t * (t * (t - 2.0) + 1.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + t * (b - a)
}

#[inline]
fn grad2_vec(h: u32) -> [f32; 2] {
    GRAD2[(h >> 28) as usize]
}

#[inline]
fn grad3_vec(h: u32) -> [f32; 3] {
    GRAD3[(h % 12) as usize]
}

#[inline]
fn dot2(g: [f32; 2], x: f32, y: f32) -> f32 {
    g[0] * x + g[1] * y
}

#[inline]
fn dot3(g: [f32; 3], x: f32, y: f32, z: f32) -> f32 {
    g[0] * x + g[1] * y + g[2] * z
}

/// Improved 2D Perlin noise at `(x, y)` in `[-1, 1]`, `0` on every lattice point.
pub fn perlin2(seed: u32, x: f32, y: f32) -> f32 {
    perlin2_periodic(seed, x, y, 0, 0)
}

/// Seamless tileable 2D Perlin noise with integer lattice periods `(px, py)`.
/// A period of `0` disables wrapping on that axis.
pub fn perlin2_periodic(seed: u32, x: f32, y: f32, px: u32, py: u32) -> f32 {
    perlin2_of(seed, x, y, px, py)
}

#[inline]
fn perlin2_of<T: Coord>(seed: u32, x: T, y: T, px: u32, py: u32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (xi, yi) = (fx.cell(), fy.cell());
    let (dx, dy) = ((x - fx).to_f32(), (y - fy).to_f32());
    let (u, v) = (fade(dx), fade(dy));

    let x0 = wrap_coord(xi, px);
    let x1 = wrap_coord(xi.wrapping_add(1), px);
    let y0 = wrap_coord(yi, py);
    let y1 = wrap_coord(yi.wrapping_add(1), py);

    let g00 = grad2_vec(hash2i(x0, y0, seed));
    let g10 = grad2_vec(hash2i(x1, y0, seed));
    let g01 = grad2_vec(hash2i(x0, y1, seed));
    let g11 = grad2_vec(hash2i(x1, y1, seed));

    let n00 = dot2(g00, dx, dy);
    let n10 = dot2(g10, dx - 1.0, dy);
    let n01 = dot2(g01, dx, dy - 1.0);
    let n11 = dot2(g11, dx - 1.0, dy - 1.0);

    // Unit 2D gradients have theoretical peak 1 / sqrt(2) at cell centres.
    lerp(lerp(n00, n10, u), lerp(n01, n11, u), v) * SQRT_2
}

/// 2D Perlin noise with analytic partial derivatives: `[value, dv/dx, dv/dy]`.
pub fn perlin2_deriv(seed: u32, x: f32, y: f32) -> [f32; 3] {
    perlin2_deriv_periodic(seed, x, y, 0, 0)
}

/// Seamless tileable 2D Perlin noise with analytic derivatives `[value, dv/dx, dv/dy]`.
pub fn perlin2_deriv_periodic(seed: u32, x: f32, y: f32, px: u32, py: u32) -> [f32; 3] {
    let (fx, fy) = (x.floor(), y.floor());
    let (xi, yi) = (fx as i32, fy as i32);
    let (dx, dy) = (x - fx, y - fy);
    let (u, v) = (fade(dx), fade(dy));
    let (du, dv) = (dfade(dx), dfade(dy));

    let x0 = wrap_coord(xi, px);
    let x1 = wrap_coord(xi.wrapping_add(1), px);
    let y0 = wrap_coord(yi, py);
    let y1 = wrap_coord(yi.wrapping_add(1), py);

    let g00 = grad2_vec(hash2i(x0, y0, seed));
    let g10 = grad2_vec(hash2i(x1, y0, seed));
    let g01 = grad2_vec(hash2i(x0, y1, seed));
    let g11 = grad2_vec(hash2i(x1, y1, seed));

    let n00 = dot2(g00, dx, dy);
    let n10 = dot2(g10, dx - 1.0, dy);
    let n01 = dot2(g01, dx, dy - 1.0);
    let n11 = dot2(g11, dx - 1.0, dy - 1.0);

    let k0 = n00;
    let k1 = n10 - n00;
    let k2 = n01 - n00;
    let k3 = n00 - n10 - n01 + n11;

    let val = k0 + k1 * u + k2 * v + k3 * u * v;
    let gx0 = lerp(g00[0], g10[0], u);
    let gx1 = lerp(g01[0], g11[0], u);
    let gy0 = lerp(g00[1], g10[1], u);
    let gy1 = lerp(g01[1], g11[1], u);
    let dval_dx = lerp(gx0, gx1, v) + du * (k1 + k3 * v);
    let dval_dy = lerp(gy0, gy1, v) + dv * (k2 + k3 * u);

    [val * SQRT_2, dval_dx * SQRT_2, dval_dy * SQRT_2]
}

/// Improved 3D Perlin noise at `(x, y, z)` in `[-1, 1]`.
pub fn perlin3(seed: u32, x: f32, y: f32, z: f32) -> f32 {
    perlin3_periodic(seed, x, y, z, 0, 0, 0)
}

/// Seamless tileable 3D Perlin noise with integer periods `(px, py, pz)`.
/// A period of `0` disables wrapping on that axis.
pub fn perlin3_periodic(seed: u32, x: f32, y: f32, z: f32, px: u32, py: u32, pz: u32) -> f32 {
    perlin3_of(seed, [x, y, z], [px, py, pz])
}

#[inline]
fn perlin3_of<T: Coord>(seed: u32, [x, y, z]: [T; 3], [px, py, pz]: [u32; 3]) -> f32 {
    let (fx, fy, fz) = (x.floor(), y.floor(), z.floor());
    let (xi, yi, zi) = (fx.cell(), fy.cell(), fz.cell());
    let (dx, dy, dz) = ((x - fx).to_f32(), (y - fy).to_f32(), (z - fz).to_f32());
    let (u, v, w) = (fade(dx), fade(dy), fade(dz));

    let x0 = wrap_coord(xi, px);
    let x1 = wrap_coord(xi.wrapping_add(1), px);
    let y0 = wrap_coord(yi, py);
    let y1 = wrap_coord(yi.wrapping_add(1), py);
    let z0 = wrap_coord(zi, pz);
    let z1 = wrap_coord(zi.wrapping_add(1), pz);

    let n000 = dot3(grad3_vec(hash3i(x0, y0, z0, seed)), dx, dy, dz);
    let n100 = dot3(grad3_vec(hash3i(x1, y0, z0, seed)), dx - 1.0, dy, dz);
    let n010 = dot3(grad3_vec(hash3i(x0, y1, z0, seed)), dx, dy - 1.0, dz);
    let n110 = dot3(grad3_vec(hash3i(x1, y1, z0, seed)), dx - 1.0, dy - 1.0, dz);
    let n001 = dot3(grad3_vec(hash3i(x0, y0, z1, seed)), dx, dy, dz - 1.0);
    let n101 = dot3(grad3_vec(hash3i(x1, y0, z1, seed)), dx - 1.0, dy, dz - 1.0);
    let n011 = dot3(grad3_vec(hash3i(x0, y1, z1, seed)), dx, dy - 1.0, dz - 1.0);
    let n111 = dot3(
        grad3_vec(hash3i(x1, y1, z1, seed)),
        dx - 1.0,
        dy - 1.0,
        dz - 1.0,
    );

    lerp(
        lerp(lerp(n000, n100, u), lerp(n010, n110, u), v),
        lerp(lerp(n001, n101, u), lerp(n011, n111, u), v),
        w,
    )
}

/// 3D Perlin noise with analytic partial derivatives: `[value, dv/dx, dv/dy, dv/dz]`.
pub fn perlin3_deriv(seed: u32, x: f32, y: f32, z: f32) -> [f32; 4] {
    perlin3_deriv_periodic(seed, x, y, z, 0, 0, 0)
}

/// Seamless tileable 3D Perlin noise with analytic derivatives `[value, dv/dx, dv/dy, dv/dz]`.
#[allow(clippy::too_many_arguments)]
pub fn perlin3_deriv_periodic(
    seed: u32,
    x: f32,
    y: f32,
    z: f32,
    px: u32,
    py: u32,
    pz: u32,
) -> [f32; 4] {
    let (fx, fy, fz) = (x.floor(), y.floor(), z.floor());
    let (xi, yi, zi) = (fx as i32, fy as i32, fz as i32);
    let (dx, dy, dz) = (x - fx, y - fy, z - fz);
    let (u, v, w) = (fade(dx), fade(dy), fade(dz));
    let (du, dv, dw) = (dfade(dx), dfade(dy), dfade(dz));

    let x0 = wrap_coord(xi, px);
    let x1 = wrap_coord(xi.wrapping_add(1), px);
    let y0 = wrap_coord(yi, py);
    let y1 = wrap_coord(yi.wrapping_add(1), py);
    let z0 = wrap_coord(zi, pz);
    let z1 = wrap_coord(zi.wrapping_add(1), pz);

    let g000 = grad3_vec(hash3i(x0, y0, z0, seed));
    let g100 = grad3_vec(hash3i(x1, y0, z0, seed));
    let g010 = grad3_vec(hash3i(x0, y1, z0, seed));
    let g110 = grad3_vec(hash3i(x1, y1, z0, seed));
    let g001 = grad3_vec(hash3i(x0, y0, z1, seed));
    let g101 = grad3_vec(hash3i(x1, y0, z1, seed));
    let g011 = grad3_vec(hash3i(x0, y1, z1, seed));
    let g111 = grad3_vec(hash3i(x1, y1, z1, seed));

    let a = dot3(g000, dx, dy, dz);
    let b = dot3(g100, dx - 1.0, dy, dz);
    let c = dot3(g010, dx, dy - 1.0, dz);
    let d = dot3(g110, dx - 1.0, dy - 1.0, dz);
    let e = dot3(g001, dx, dy, dz - 1.0);
    let f = dot3(g101, dx - 1.0, dy, dz - 1.0);
    let g = dot3(g011, dx, dy - 1.0, dz - 1.0);
    let h = dot3(g111, dx - 1.0, dy - 1.0, dz - 1.0);

    let k0 = a;
    let k1 = b - a;
    let k2 = c - a;
    let k3 = e - a;
    let k4 = a - b - c + d;
    let k5 = a - c - e + g;
    let k6 = a - b - e + f;
    let k7 = -a + b + c - d + e - f - g + h;

    let val = k0 + k1 * u + k2 * v + k3 * w + k4 * u * v + k5 * v * w + k6 * w * u + k7 * u * v * w;
    let interp_g = |axis: usize| {
        lerp(
            lerp(
                lerp(g000[axis], g100[axis], u),
                lerp(g010[axis], g110[axis], u),
                v,
            ),
            lerp(
                lerp(g001[axis], g101[axis], u),
                lerp(g011[axis], g111[axis], u),
                v,
            ),
            w,
        )
    };
    let dval_dx = interp_g(0) + du * (k1 + k4 * v + k6 * w + k7 * v * w);
    let dval_dy = interp_g(1) + dv * (k2 + k5 * w + k4 * u + k7 * w * u);
    let dval_dz = interp_g(2) + dw * (k3 + k6 * u + k5 * v + k7 * u * v);

    [val, dval_dx, dval_dy, dval_dz]
}

/// 2D Simplex noise at `(x, y)` (Gustavson's construction with isotropic unit
/// gradients), normalised to `[-1, 1]`.
pub fn simplex2(seed: u32, x: f32, y: f32) -> f32 {
    simplex2_of(seed, x, y)
}

#[inline]
fn simplex2_of<T: Coord>(seed: u32, x: T, y: T) -> f32 {
    const G2: f32 = <f32 as Coord>::G2;
    // Skewed before it is split: a cell is a cell of the skewed lattice.
    let s = (x + y) * T::F2;
    let (i, j) = ((x + s).floor(), (y + s).floor());
    let tt = (i + j) * T::G2;
    let (x0, y0) = ((x - (i - tt)).to_f32(), (y - (j - tt)).to_f32());
    let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
    let (x1, y1) = (x0 - i1 as f32 + G2, y0 - j1 as f32 + G2);
    let (x2, y2) = (x0 - 1.0 + 2.0 * G2, y0 - 1.0 + 2.0 * G2);
    let (ii, jj) = (i.cell(), j.cell());
    let corner = |dx: f32, dy: f32, cx: i32, cy: i32| {
        let r = 0.5 - dx * dx - dy * dy;
        if r <= 0.0 {
            0.0
        } else {
            let r2 = r * r;
            r2 * r2 * dot2(grad2_vec(hash2i(cx, cy, seed)), dx, dy)
        }
    };
    let n0 = corner(x0, y0, ii, jj);
    let n1 = corner(x1, y1, ii.wrapping_add(i1), jj.wrapping_add(j1));
    let n2 = corner(x2, y2, ii.wrapping_add(1), jj.wrapping_add(1));
    // Unit gradients with r = 0.5 reach peak ~0.0101; 99.0 normalises to [-1, 1].
    (99.0 * (n0 + n1 + n2)).clamp(-1.0, 1.0)
}

/// 3D Simplex noise at `(x, y, z)` with exact `r = 0.5` support radius
/// (eliminating the C0 face discontinuity of `r = 0.6`), normalised to `[-1, 1]`.
pub fn simplex3(seed: u32, x: f32, y: f32, z: f32) -> f32 {
    simplex3_of(seed, x, y, z)
}

#[inline]
fn simplex3_of<T: Coord>(seed: u32, x: T, y: T, z: T) -> f32 {
    const G3: f32 = <f32 as Coord>::G3;
    let s = (x + y + z) * T::F3;
    let (i, j, k) = ((x + s).floor(), (y + s).floor(), (z + s).floor());
    let tt = (i + j + k) * T::G3;
    let (x0, y0, z0) = (
        (x - (i - tt)).to_f32(),
        (y - (j - tt)).to_f32(),
        (z - (k - tt)).to_f32(),
    );
    let (i1, j1, k1, i2, j2, k2) = if x0 >= y0 {
        if y0 >= z0 {
            (1, 0, 0, 1, 1, 0)
        } else if x0 >= z0 {
            (1, 0, 0, 1, 0, 1)
        } else {
            (0, 0, 1, 1, 0, 1)
        }
    } else if y0 < z0 {
        (0, 0, 1, 0, 1, 1)
    } else if x0 < z0 {
        (0, 1, 0, 0, 1, 1)
    } else {
        (0, 1, 0, 1, 1, 0)
    };
    let offs = [
        (0, 0, 0, 0.0),
        (i1, j1, k1, G3),
        (i2, j2, k2, 2.0 * G3),
        (1, 1, 1, 3.0 * G3),
    ];
    let (ii, jj, kk) = (i.cell(), j.cell(), k.cell());
    let mut n = 0.0;
    for (oi, oj, ok, g) in offs {
        let (dx, dy, dz) = (x0 - oi as f32 + g, y0 - oj as f32 + g, z0 - ok as f32 + g);
        // Exact simplex height squared is 0.5, guaranteeing C2 continuity across faces.
        let r = 0.5 - dx * dx - dy * dy - dz * dz;
        if r > 0.0 {
            let h = hash3i(
                ii.wrapping_add(oi),
                jj.wrapping_add(oj),
                kk.wrapping_add(ok),
                seed,
            );
            let r2 = r * r;
            n += r2 * r2 * dot3(grad3_vec(h), dx, dy, dz);
        }
    }
    // With r = 0.5 and length-sqrt(2) edge gradients, peak is ~0.0131; 76.0 normalises to [-1, 1].
    (76.0 * n).clamp(-1.0, 1.0)
}

/// Cellular (Worley) noise sample: distances to the nearest (`f1`) and
/// second-nearest (`f2`) feature points, and the nearest cell's hash id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorleySample {
    pub f1: f32,
    pub f2: f32,
    pub cell: u32,
}

impl WorleySample {
    /// Voronoi cell border distance (`f2 - f1`): `0` along cell edges.
    #[inline]
    pub fn edge(self) -> f32 {
        self.f2 - self.f1
    }
}

/// Cellular distances to authored sites rather than a generated lattice.
/// The nearest site's index is its cell id; ties keep the first index.
pub fn worley_sites(point: [f32; 3], sites: &[[f32; 3]], flat: bool) -> Option<WorleySample> {
    if sites.len() < 2
        || point
            .iter()
            .chain(sites.iter().flatten())
            .any(|v| !v.is_finite())
    {
        return None;
    }
    let (mut d1, mut d2, mut cell) = (f64::INFINITY, f64::INFINITY, 0);
    for (i, site) in sites.iter().enumerate() {
        let d: f64 = (0..if flat { 2 } else { 3 })
            .map(|k| {
                let x = f64::from(point[k]) - f64::from(site[k]);
                x * x
            })
            .sum();
        if d < d1 {
            d2 = d1;
            d1 = d;
            cell = i as u32;
        } else if d < d2 {
            d2 = d;
        }
    }
    Some(WorleySample {
        f1: d1.sqrt() as f32,
        f2: d2.sqrt() as f32,
        cell,
    })
}

/// 2D Worley (cellular) noise at `(x, y)`.
pub fn worley2(seed: u32, x: f32, y: f32) -> WorleySample {
    worley2_periodic(seed, x, y, 0, 0)
}

/// Seamless tileable 2D Worley noise with integer periods `(px, py)`.
pub fn worley2_periodic(seed: u32, x: f32, y: f32, px: u32, py: u32) -> WorleySample {
    worley2_of::<true, _>(seed, x, y, px, py)
}

/// One of the three cells along an axis a sample's nearest points may lie in.
#[derive(Clone, Copy)]
struct WorleySide {
    /// The cell's share of the lattice hash.
    hash: u32,
    /// Where the cell's points start along the axis, from the sample's cell.
    from: f32,
    /// No point of the cell is nearer along the axis than this, squared. It
    /// is rounded as a point's own distance is, and rounding keeps order, so
    /// a cell it rules out holds no nearer point to the last bit.
    bound: f32,
    /// The cell's place from low to high: equal distances keep the lowest.
    rank: u32,
}

/// The cells along one axis, nearest first, for a sample `l` into cell `i`.
#[inline]
fn worley_sides(i: i32, l: f32, period: u32, prime: u32) -> [WorleySide; 3] {
    let side = |o: i32, reach: f32| {
        let from = o as f32 + 0.075;
        let gap = from + reach - l;
        WorleySide {
            hash: (wrap_coord(i.wrapping_add(o), period) as u32).wrapping_mul(prime),
            from,
            bound: if o == 0 { 0.0 } else { gap * gap },
            rank: (o + 1) as u32,
        }
    };
    let (low, own, high) = (side(-1, 0.85), side(0, 0.0), side(1, 0.0));
    if low.bound <= high.bound {
        [own, low, high]
    } else {
        [own, high, low]
    }
}

/// The two nearest feature points met so far, as squared distances.
struct WorleyNearest {
    d1: f32,
    d2: f32,
    cell: u32,
    rank: u32,
}

impl WorleyNearest {
    const NONE: Self = Self {
        d1: f32::MAX,
        d2: f32::MAX,
        cell: 0,
        rank: 0,
    };

    #[inline]
    fn meet(&mut self, dist2: f32, cell: u32, rank: u32) {
        // Selects, not branches: which point is nearer is a coin toss.
        let nearer = (dist2 < self.d1) | ((dist2 == self.d1) & (rank < self.rank));
        let farther = if dist2 < self.d1 { self.d1 } else { dist2 };
        self.d2 = if farther < self.d2 { farther } else { self.d2 };
        self.d1 = if dist2 < self.d1 { dist2 } else { self.d1 };
        self.cell = if nearer { cell } else { self.cell };
        self.rank = if nearer { rank } else { self.rank };
    }

    /// Past this squared distance a point changes nothing: the second
    /// nearest's, or the nearest's where `F2` is not asked for.
    #[inline]
    fn reach<const F2: bool>(&self) -> f32 {
        if F2 { self.d2 } else { self.d1 }
    }

    #[inline]
    fn sample(self) -> WorleySample {
        WorleySample {
            f1: self.d1.sqrt(),
            f2: self.d2.sqrt(),
            cell: self.cell,
        }
    }
}

/// `f2` is right only where `F2` asks for it.
#[inline]
fn worley2_of<const F2: bool, T: Coord>(seed: u32, x: T, y: T, px: u32, py: u32) -> WorleySample {
    let (fx, fy) = (x.floor(), y.floor());
    let (lx, ly) = ((x - fx).to_f32(), (y - fy).to_f32());
    let xs = worley_sides(fx.cell(), lx, px, HASH_X);
    let ys = worley_sides(fy.cell(), ly, py, HASH_Y);
    let salt = seed.wrapping_mul(HASH_SEED);
    let mut near = WorleyNearest::NONE;
    for sy in ys {
        if sy.bound > near.reach::<F2>() {
            break;
        }
        for sx in xs {
            if sx.bound + sy.bound > near.reach::<F2>() {
                break;
            }
            let h0 = pcg(sx.hash ^ sy.hash ^ salt);
            let h1 = pcg(h0 ^ 0x6c8e_9cf5);
            let dx = sx.from + 0.85 * unit24(h0) - lx;
            let dy = sy.from + 0.85 * unit24(h1) - ly;
            near.meet(dx * dx + dy * dy, h0, sy.rank * 3 + sx.rank);
        }
    }
    near.sample()
}

/// 3D Worley (cellular) noise at `(x, y, z)`.
pub fn worley3(seed: u32, x: f32, y: f32, z: f32) -> WorleySample {
    worley3_periodic(seed, x, y, z, 0, 0, 0)
}

/// Seamless tileable 3D Worley noise with integer periods `(px, py, pz)`.
pub fn worley3_periodic(
    seed: u32,
    x: f32,
    y: f32,
    z: f32,
    px: u32,
    py: u32,
    pz: u32,
) -> WorleySample {
    worley3_of::<true, _>(seed, [x, y, z], [px, py, pz])
}

/// `f2` is right only where `F2` asks for it.
#[inline]
fn worley3_of<const F2: bool, T: Coord>(
    seed: u32,
    [x, y, z]: [T; 3],
    [px, py, pz]: [u32; 3],
) -> WorleySample {
    let (fx, fy, fz) = (x.floor(), y.floor(), z.floor());
    let (lx, ly, lz) = ((x - fx).to_f32(), (y - fy).to_f32(), (z - fz).to_f32());
    let xs = worley_sides(fx.cell(), lx, px, HASH_X);
    let ys = worley_sides(fy.cell(), ly, py, HASH_Y);
    let zs = worley_sides(fz.cell(), lz, pz, HASH_Z);
    let salt = seed.wrapping_mul(HASH_SEED);
    let mut near = WorleyNearest::NONE;
    for sz in zs {
        if sz.bound > near.reach::<F2>() {
            break;
        }
        for sy in ys {
            if sy.bound + sz.bound > near.reach::<F2>() {
                break;
            }
            for sx in xs {
                if sx.bound + sy.bound + sz.bound > near.reach::<F2>() {
                    break;
                }
                let h0 = pcg(sx.hash ^ sy.hash ^ sz.hash ^ salt);
                let h1 = pcg(h0 ^ 0x6c8e_9cf5);
                let h2 = pcg(h1 ^ 0x94d0_49bb);
                let dx = sx.from + 0.85 * unit24(h0) - lx;
                let dy = sy.from + 0.85 * unit24(h1) - ly;
                let dz = sz.from + 0.85 * unit24(h2) - lz;
                let rank = (sz.rank * 3 + sy.rank) * 3 + sx.rank;
                near.meet(dx * dx + dy * dy + dz * dz, h0, rank);
            }
        }
    }
    near.sample()
}

/// Divergence-free 2D curl noise from analytic Perlin derivatives: `[dN/dy, -dN/dx]`.
pub fn curl2(seed: u32, x: f32, y: f32) -> [f32; 2] {
    let d = perlin2_deriv(seed, x, y);
    [d[2], -d[1]]
}

/// Divergence-free 3D curl noise (`∇ × ψ`) from three decorrelated analytic
/// 3D Perlin potential fields.
pub fn curl3(seed: u32, x: f32, y: f32, z: f32) -> [f32; 3] {
    let a = perlin3_deriv(seed, x, y, z);
    let b = perlin3_deriv(seed.wrapping_add(0x9e37_79b9), x, y, z);
    let c = perlin3_deriv(seed.wrapping_add(0x3c6e_f372), x, y, z);
    [c[2] - b[3], a[3] - c[1], b[1] - a[2]]
}

/// Which base noise an [`Fbm`] sums.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseKind {
    Perlin,
    Simplex,
    /// Inverted cellular distance (`1 - 2·f1`, mapped into about `-1..1`).
    Worley,
    /// Voronoi cell border (`2·(f2 - f1) - 1`, mapped into about `-1..1`).
    WorleyEdge,
    /// Ridged multifractal (`1 - 2·|simplex|`, sharp mountain crests).
    Ridged,
    /// Billow (`2·|simplex| - 1`, puffy cumulus lobes).
    Billow,
}

/// Fractal Brownian motion: `octaves` layers of noise, each `lacunarity`
/// times the frequency and `gain` times the amplitude of the one before,
/// normalised by the amplitudes' sum (so about `-1` to `1`). Each octave
/// hashes with its own derived seed, so octaves never align.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fbm {
    pub seed: u32,
    pub kind: NoiseKind,
    pub octaves: u32,
    pub frequency: f32,
    pub lacunarity: f32,
    pub gain: f32,
    /// Folds each octave back and forth this many times over its range, into
    /// parallel crests and terraces; `0` leaves it as it is.
    pub ping_pong: f32,
    /// How far an octave's height scales the finer octaves over it, `0` to
    /// `1`: at `1` they fade out where it is lowest, so hollows stay smooth
    /// and crests carry the detail.
    pub height_weight: f32,
}

impl Default for Fbm {
    fn default() -> Self {
        Fbm {
            seed: 0,
            kind: NoiseKind::Perlin,
            octaves: 5,
            frequency: 1.0,
            lacunarity: 2.0,
            gain: 0.5,
            ping_pong: 0.0,
            height_weight: 0.0,
        }
    }
}

impl Fbm {
    #[inline]
    fn sample_one<T: Coord>(&self, seed: u32, x: T, y: T, z: T, flat: bool) -> f32 {
        match (self.kind, flat) {
            (NoiseKind::Perlin, true) => perlin2_of(seed, x, y, 0, 0),
            (NoiseKind::Perlin, false) => perlin3_of(seed, [x, y, z], [0; 3]),
            (NoiseKind::Simplex, true) => simplex2_of(seed, x, y),
            (NoiseKind::Simplex, false) => simplex3_of(seed, x, y, z),
            (NoiseKind::Worley, true) => {
                (1.0 - 2.0 * worley2_of::<false, _>(seed, x, y, 0, 0).f1).clamp(-1.0, 1.0)
            }
            (NoiseKind::Worley, false) => {
                (1.0 - 2.0 * worley3_of::<false, _>(seed, [x, y, z], [0; 3]).f1).clamp(-1.0, 1.0)
            }
            (NoiseKind::WorleyEdge, true) => {
                (2.0 * worley2_of::<true, _>(seed, x, y, 0, 0).edge() - 1.0).clamp(-1.0, 1.0)
            }
            (NoiseKind::WorleyEdge, false) => {
                (2.0 * worley3_of::<true, _>(seed, [x, y, z], [0; 3]).edge() - 1.0).clamp(-1.0, 1.0)
            }
            (NoiseKind::Ridged, true) => 1.0 - 2.0 * simplex2_of(seed, x, y).abs(),
            (NoiseKind::Ridged, false) => 1.0 - 2.0 * simplex3_of(seed, x, y, z).abs(),
            (NoiseKind::Billow, true) => 2.0 * simplex2_of(seed, x, y).abs() - 1.0,
            (NoiseKind::Billow, false) => 2.0 * simplex3_of(seed, x, y, z).abs() - 1.0,
        }
    }

    /// One octave's value folded by `ping_pong`, and the fold's slope there.
    #[inline]
    fn fold(&self, n: f32) -> (f32, f32) {
        if self.ping_pong <= 0.0 {
            return (n, 1.0);
        }
        let t = (n + 1.0) * self.ping_pong;
        let t = t - 2.0 * (t * 0.5).floor();
        if t < 1.0 {
            (2.0 * t - 1.0, 2.0 * self.ping_pong)
        } else {
            (3.0 - 2.0 * t, -2.0 * self.ping_pong)
        }
    }

    /// What an octave of value `n` scales the finer ones by under
    /// `height_weight`, and that factor's slope.
    #[inline]
    fn carry(&self, n: f32) -> (f32, f32) {
        let height = (n + 1.0) * 0.5;
        let slope = if (0.0..1.0).contains(&height) {
            0.5 * self.height_weight
        } else {
            0.0
        };
        let factor = 1.0 + self.height_weight * (height.clamp(0.0, 1.0) - 1.0);
        (factor, slope)
    }

    /// Sums the octaves `octave` samples, given each one's seed in turn. The
    /// amplitudes' sum leaves `height_weight` out: weighting only lowers
    /// detail, and a sample's scale never depends on where it is.
    #[inline]
    fn sum(&self, mut octave: impl FnMut(u32) -> f32) -> f32 {
        let (mut sum, mut norm) = (0.0f32, 0.0f32);
        // An octave's amplitude, and that before the weights.
        let (mut amp, mut full) = (1.0f32, 1.0f32);
        for o in 0..self.octaves.clamp(1, 16) {
            let s = self.seed.wrapping_add(o.wrapping_mul(0x9e37_79b9));
            let (n, _) = self.fold(octave(s));
            sum += n * amp;
            norm += full;
            amp *= self.gain;
            full *= self.gain;
            if self.height_weight > 0.0 {
                amp *= self.carry(n).0;
            }
        }
        if norm > 0.0 { sum / norm } else { 0.0 }
    }

    /// The fractal sum at `(x, y, z)`; `flat` reads 2D noise and ignores `z`.
    pub fn at(&self, x: f32, y: f32, z: f32, flat: bool) -> f32 {
        let mut f = self.frequency;
        self.sum(|s| {
            let n = self.sample_one(s, x * f, y * f, z * f, flat);
            f *= self.lacunarity;
            n
        })
    }

    /// The 2D fractal sum at world position `(x, y)`, `frequency` in cycles
    /// per unit. Each octave finds its cell and the place within it in `f64`,
    /// so detail far from the origin is as fine as beside it, and a sample
    /// depends on its world position alone: two tiles that sample one
    /// position get the same value.
    pub fn at_world(&self, x: f64, y: f64) -> f32 {
        let mut f = f64::from(self.frequency);
        self.sum(|s| {
            let n = self.sample_one(s, x * f, y * f, 0.0, true);
            f *= f64::from(self.lacunarity);
            n
        })
    }

    /// The 3D fractal sum at world position `(x, y, z)`, formed as
    /// [`Fbm::at_world`] is, so a sample depends on its world position alone.
    pub fn at_world3(&self, x: f64, y: f64, z: f64) -> f32 {
        let mut f = f64::from(self.frequency);
        self.sum(|s| {
            let n = self.sample_one(s, x * f, y * f, z * f, false);
            f *= f64::from(self.lacunarity);
            n
        })
    }

    /// Domain-warped fractal sum: offsets the input coordinate by
    /// `warp_strength` times a simplex fractal sum of `warp_octaves` octaves
    /// at `warp_scale` times this frequency (this lacunarity and gain, neither
    /// folded nor weighted), one per axis on its own derived seed, before evaluating.
    #[allow(clippy::too_many_arguments)]
    pub fn at_warped(
        &self,
        x: f32,
        y: f32,
        z: f32,
        flat: bool,
        warp_strength: f32,
        warp_scale: f32,
        warp_octaves: u32,
    ) -> f32 {
        if warp_strength == 0.0 {
            return self.at(x, y, z, flat);
        }
        let warp = |offset: u32| Fbm {
            seed: self.seed.wrapping_add(offset),
            kind: NoiseKind::Simplex,
            octaves: warp_octaves,
            frequency: self.frequency * warp_scale,
            ping_pong: 0.0,
            height_weight: 0.0,
            ..*self
        };
        let wx = warp(0x517c_c1b7).at(x, y, z, flat);
        let wy = warp(0x27d4_eb2d).at(x, y, z, flat);
        let wz = if flat {
            0.0
        } else {
            warp(0x1656_67b1).at(x, y, z, false)
        };
        self.at(
            x + wx * warp_strength,
            y + wy * warp_strength,
            z + wz * warp_strength,
            flat,
        )
    }

    #[inline]
    fn sample_deriv2(&self, seed: u32, x: f32, y: f32) -> [f32; 3] {
        match self.kind {
            NoiseKind::Perlin => perlin2_deriv(seed, x, y),
            NoiseKind::Simplex
            | NoiseKind::Worley
            | NoiseKind::WorleyEdge
            | NoiseKind::Ridged
            | NoiseKind::Billow => {
                const H: f32 = 1e-3;
                const INV_2H: f32 = 0.5 / H;
                let v = self.sample_one(seed, x, y, 0.0, true);
                let dx = (self.sample_one(seed, x + H, y, 0.0, true)
                    - self.sample_one(seed, x - H, y, 0.0, true))
                    * INV_2H;
                let dy = (self.sample_one(seed, x, y + H, 0.0, true)
                    - self.sample_one(seed, x, y - H, 0.0, true))
                    * INV_2H;
                [v, dx, dy]
            }
        }
    }

    #[inline]
    fn sample_deriv3(&self, seed: u32, x: f32, y: f32, z: f32) -> [f32; 4] {
        match self.kind {
            NoiseKind::Perlin => perlin3_deriv(seed, x, y, z),
            NoiseKind::Simplex
            | NoiseKind::Worley
            | NoiseKind::WorleyEdge
            | NoiseKind::Ridged
            | NoiseKind::Billow => {
                const H: f32 = 1e-3;
                const INV_2H: f32 = 0.5 / H;
                let v = self.sample_one(seed, x, y, z, false);
                let dx = (self.sample_one(seed, x + H, y, z, false)
                    - self.sample_one(seed, x - H, y, z, false))
                    * INV_2H;
                let dy = (self.sample_one(seed, x, y + H, z, false)
                    - self.sample_one(seed, x, y - H, z, false))
                    * INV_2H;
                let dz = (self.sample_one(seed, x, y, z + H, false)
                    - self.sample_one(seed, x, y, z - H, false))
                    * INV_2H;
                [v, dx, dy, dz]
            }
        }
    }

    /// [`Fbm::sum`] with its gradient: `octave` samples `[value, slopes..]`
    /// for a seed and frequency, its slopes in the octave's own coordinates.
    #[inline]
    fn sum_deriv<const N: usize>(&self, octave: impl Fn(u32, f32) -> [f32; N]) -> [f32; N] {
        let mut out = [0.0f32; N];
        let (mut amp, mut norm, mut f) = (1.0f32, 0.0f32, self.frequency);
        // The weight the coarser octaves leave (`[0]`) and its slopes.
        let mut weight = [0.0f32; N];
        weight[0] = 1.0;
        for o in 0..self.octaves.clamp(1, 16) {
            let s = self.seed.wrapping_add(o.wrapping_mul(0x9e37_79b9));
            let d = octave(s, f);
            let (n, fold) = self.fold(d[0]);
            let (carry, carry_slope) = self.carry(n);
            out[0] += n * amp * weight[0];
            for k in 1..N {
                let slope = d[k] * fold;
                out[k] += slope * amp * f * weight[0] + n * amp * weight[k];
                weight[k] = weight[k] * carry + weight[0] * carry_slope * slope * f;
            }
            weight[0] *= carry;
            norm += amp;
            amp *= self.gain;
            f *= self.lacunarity;
        }
        if norm > 0.0 {
            out.map(|v| v / norm)
        } else {
            [0.0; N]
        }
    }

    /// Fractal gradient in 2D (`[value, dv/dx, dv/dy]`), dispatching on `self.kind`
    /// (analytic for Perlin, central-difference for other noise kinds).
    pub fn deriv2(&self, x: f32, y: f32) -> [f32; 3] {
        self.sum_deriv(|s, f| self.sample_deriv2(s, x * f, y * f))
    }

    /// Fractal gradient in 3D (`[value, dv/dx, dv/dy, dv/dz]`), dispatching on `self.kind`.
    pub fn deriv3(&self, x: f32, y: f32, z: f32) -> [f32; 4] {
        self.sum_deriv(|s, f| self.sample_deriv3(s, x * f, y * f, z * f))
    }

    /// Fractal divergence-free 2D curl vector at `(x, y)`.
    pub fn curl2(&self, x: f32, y: f32) -> [f32; 2] {
        let d = self.deriv2(x, y);
        [d[2], -d[1]]
    }

    /// Fractal divergence-free 3D curl vector at `(x, y, z)`.
    /// Uses non-colliding channel salts so potential channels never overlap
    /// with octave stride `o * 0x9e37_79b9`.
    pub fn curl3(&self, x: f32, y: f32, z: f32) -> [f32; 3] {
        let a = self.deriv3(x, y, z);
        let b = Fbm {
            seed: self.seed ^ 0x517c_c1b7,
            ..*self
        }
        .deriv3(x, y, z);
        let c = Fbm {
            seed: self.seed ^ 0x27d4_eb2d,
            ..*self
        }
        .deriv3(x, y, z);
        [c[2] - b[3], a[3] - c[1], b[1] - a[2]]
    }

    /// A `width` × `height` grid, row-major from `(x0, y0)`, `step` apart,
    /// at height `z` (2D noise when `flat`).
    #[allow(clippy::too_many_arguments)]
    pub fn grid(
        &self,
        width: u32,
        height: u32,
        x0: f32,
        y0: f32,
        step: f32,
        z: f32,
        flat: bool,
    ) -> Vec<f32> {
        self.grid_warped(width, height, x0, y0, step, z, flat, 0.0, 1.0, 1)
    }

    /// Domain-warped `width` × `height` grid, row-major from `(x0, y0)`.
    #[allow(clippy::too_many_arguments)]
    pub fn grid_warped(
        &self,
        width: u32,
        height: u32,
        x0: f32,
        y0: f32,
        step: f32,
        z: f32,
        flat: bool,
        warp_strength: f32,
        warp_scale: f32,
        warp_octaves: u32,
    ) -> Vec<f32> {
        let total = (u64::from(width) * u64::from(height)) as usize;
        let mut out = Vec::with_capacity(total);
        for j in 0..height {
            let py = y0 + j as f32 * step;
            for i in 0..width {
                let px = x0 + i as f32 * step;
                out.push(self.at_warped(px, py, z, flat, warp_strength, warp_scale, warp_octaves));
            }
        }
        out
    }
}

// ── the scatter's clusters ───────────────────────────────────────────────
// An algorithm of its own, kept bit for bit while placed scatters depend
// on it (scatter_place.wgsl evaluates the same).

/// Value noise over the lattice of `seed`, three octaves turned off the
/// axes, normalised to 0..1 (the clusters of og-render's
/// `TerrainScatter::noise_threshold`; scatter_place.wgsl draws the same).
pub fn value_fbm2(seed: u32, p: glam::Vec2) -> f32 {
    use crate::hash::lowbias32 as hash;
    use glam::{Mat3, Vec2};
    let lattice = |q: Vec2, salt: u32| {
        let i = q.floor();
        let f = q - i;
        let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
        let at = |dx: i32, dz: i32| {
            let x = (i.x as i32).wrapping_add(dx) as u32;
            let z = (i.y as i32).wrapping_add(dz) as u32;
            unit24(hash(
                hash(x ^ salt).wrapping_add(z.wrapping_mul(0x9e37_79b9)) ^ seed,
            ))
        };
        let a = at(0, 0) + (at(1, 0) - at(0, 0)) * u.x;
        let b = at(0, 1) + (at(1, 1) - at(0, 1)) * u.x;
        a + (b - a) * u.y
    };
    let (s, c) = crate::math::sin_cos(0.6);
    let turn = Mat3::from_cols(
        glam::Vec3::new(c, s, 0.0),
        glam::Vec3::new(-s, c, 0.0),
        glam::Vec3::Z,
    );
    let (mut q, mut amp, mut sum, mut total) = (p, 1.0, 0.0, 0.0);
    for octave in 0..3u32 {
        sum += amp * lattice(q, octave.wrapping_mul(0x632b_e5ab));
        total += amp;
        q = turn.transform_vector2(q) * 2.03;
        amp *= 0.5;
    }
    sum / total
}
