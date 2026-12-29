//! A column's sines, exponentials and noise, without a branch, so that the
//! compiler does several lanes at once. They use only operations IEEE 754
//! defines exactly: the same bits on every host. The functions are within a
//! few units in the last place, as a GPU's are; the noises are og-core's to
//! the bit.

use super::program::{Column, LANES};

const WHOLE: f32 = 8_388_608.0;

/// `x` rounded to the nearest whole number, ties to even, without the
/// library call a plain x86-64 build makes of `round_ties_even`.
#[inline(always)]
pub fn nearest(x: f32) -> f32 {
    let a = x.abs();
    let r = (a + WHOLE) - WHOLE;
    (if a < WHOLE { r } else { a }).copysign(x)
}

#[inline(always)]
pub fn floor(x: f32) -> f32 {
    let r = nearest(x);
    if r > x { r - 1.0 } else { r }
}

#[inline(always)]
pub fn trunc(x: f32) -> f32 {
    floor(x.abs()).copysign(x)
}

/// Whole number `x`, at most a few million either way.
#[inline(always)]
fn int(x: f32) -> i32 {
    // At 1.5 * 2^23 a unit in the last place is one.
    ((x + 12_582_912.0).to_bits() as i32).wrapping_sub(0x4B40_0000)
}

#[inline(always)]
fn pick(m: bool, a: f32, b: f32) -> f32 {
    if m { a } else { b }
}

/// The sine of `x` plus `quarter` right angles.
#[inline(always)]
pub fn sine(x: f32, quarter: i32) -> f32 {
    let k = nearest(x * std::f32::consts::FRAC_2_PI);
    // Pi over two in three parts, the first two short enough to be exact.
    let r = ((x - k * 1.570_312_5) - k * 4.837_513e-4) - k * 7.549_79e-8;
    let q = int(k.clamp(-4e6, 4e6)).wrapping_add(quarter);
    let z = r * r;
    let s = r + r * z * (-1.666_665_5e-1 + z * (8.332_161e-3 - z * 1.951_529_6e-4));
    let c = 1.0 - 0.5 * z + z * z * (4.166_664_6e-2 + z * (-1.388_731_6e-3 + z * 2.443_315_7e-5));
    let v = pick(q & 1 == 0, s, c);
    f32::from_bits(v.to_bits() ^ ((q as u32 & 2) << 30))
}

#[inline(always)]
pub fn exp(x: f32) -> f32 {
    let x = x.clamp(-87.3, 88.7);
    let k = nearest(x * std::f32::consts::LOG2_E);
    let r = (x - k * 0.693_359_4) + k * 2.121_944_4e-4;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.666_666_5e-1
                    + r * (4.166_579_6e-2 + r * (8.333_452e-3 + r * 1.398_199_5e-3)))));
    // In two steps, as the largest power has no float of its own.
    let k = int(k);
    let half = k >> 1;
    let two = |k: i32| f32::from_bits((k.wrapping_add(127) << 23) as u32);
    p * two(half) * two(k.wrapping_sub(half))
}

/// Not a number below zero, minus infinity at it.
#[inline(always)]
pub fn ln(x: f32) -> f32 {
    let tiny = x < f32::MIN_POSITIVE;
    let bits = pick(tiny, x * WHOLE, x).to_bits() as i32;
    let e = bits.wrapping_sub(0x3F35_04F3) >> 23;
    let m = f32::from_bits(bits.wrapping_sub(e << 23) as u32) - 1.0;
    let e = e as f32 - pick(tiny, 23.0, 0.0);
    let z = m * m;
    let p = 3.333_333e-1
        + m * (-2.499_999_3e-1
            + m * (2.000_071_5e-1
                + m * (-1.666_805_7e-1
                    + m * (1.424_932_3e-1
                        + m * (-1.242_014_1e-1
                            + m * (1.167_699_9e-1 + m * (-1.151_461e-1 + m * 7.037_683_6e-2)))))));
    let y = m * z * p + e * -2.121_944_4e-4 - 0.5 * z;
    let y = m + y + e * 0.693_359_4;
    let y = pick(x < f32::INFINITY, y, x);
    pick(x > 0.0, y, pick(x == 0.0, f32::NEG_INFINITY, f32::NAN))
}

#[inline(always)]
pub fn pow(x: f32, y: f32) -> f32 {
    let p = exp(y * ln(x));
    let zero = pick(y > 0.0, 0.0, pick(y == 0.0, 1.0, f32::INFINITY));
    pick(x == 0.0, zero, pick(x > 0.0, p, f32::NAN))
}

#[inline(always)]
pub fn atan2(y: f32, x: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    let (low, high) = (pick(ax < ay, ax, ay), pick(ax < ay, ay, ax));
    let t = low / pick(high > 0.0, high, 1.0);
    // Past tan 22.5 degrees, the angle from 45.
    let far = t > 0.414_213_57;
    let u = pick(far, (t - 1.0) / (t + 1.0), t);
    let z = u * u;
    let a = u + u
        * z
        * (-3.333_295e-1 + z * (1.997_771_2e-1 + z * (-1.387_768_6e-1 + z * 8.053_744_6e-2)));
    let a = pick(far, a + std::f32::consts::FRAC_PI_4, a);
    let a = pick(ax < ay, std::f32::consts::FRAC_PI_2 - a, a);
    let a = pick(x < 0.0, std::f32::consts::PI - a, a);
    let a = a.copysign(y);
    pick(x.is_nan() || y.is_nan(), f32::NAN, a)
}

#[inline(always)]
pub fn asin(x: f32) -> f32 {
    atan2(x, ((1.0 - x) * (1.0 + x)).sqrt())
}

#[inline(always)]
pub fn acos(x: f32) -> f32 {
    atan2(((1.0 - x) * (1.0 + x)).sqrt(), x)
}

type Row = [f32; LANES];

/// Which cell each lane is in, and where in it.
#[inline(always)]
fn cells(x: &Column) -> ([i32; LANES], Row) {
    let (mut i, mut f) = ([0; LANES], [0.0; LANES]);
    for k in 0..LANES {
        let x = f32::from_bits(x[k]);
        let whole = floor(x);
        i[k] = int(whole.clamp(-4e6, 4e6));
        f[k] = x - whole;
    }
    (i, f)
}

#[inline(always)]
fn pcg(v: u32) -> u32 {
    let state = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    // A shift by a lane's own count, bit by bit of the count.
    let by = state >> 28;
    let mut s = state >> 4;
    s = if by & 1 != 0 { s >> 1 } else { s };
    s = if by & 2 != 0 { s >> 2 } else { s };
    s = if by & 4 != 0 { s >> 4 } else { s };
    s = if by & 8 != 0 { s >> 8 } else { s };
    let word = (s ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

const HASH: [u32; 3] = [73_856_093, 19_349_663, 83_492_791];

/// og-core's `perlin3`.
#[inline(always)]
pub fn grad3(d: &mut Column, [x, y, z]: [&Column; 3], seed: &Column) {
    let ((ix, x), (iy, y), (iz, z)) = (cells(x), cells(y), cells(z));
    let mut n = [[0.0f32; LANES]; 8];
    for (c, n) in n.iter_mut().enumerate() {
        let (a, b, e) = (c & 1, (c >> 1) & 1, c >> 2);
        let (fa, fb, fe) = (a as f32, b as f32, e as f32);
        for k in 0..LANES {
            let h = pcg((ix[k] as u32).wrapping_add(a as u32).wrapping_mul(HASH[0])
                ^ (iy[k] as u32).wrapping_add(b as u32).wrapping_mul(HASH[1])
                ^ (iz[k] as u32).wrapping_add(e as u32).wrapping_mul(HASH[2])
                ^ seed[k].wrapping_mul(0x9e37_79b9))
                % 12;
            // Two of the three axes, each with a sign from the hash.
            let (dx, dy, dz) = (x[k] - fa, y[k] - fb, z[k] - fe);
            let p = pick(h < 8, dx, dy);
            let q = pick(h < 4, dy, dz);
            n[k] = f32::from_bits(p.to_bits() ^ ((h & 1) << 31))
                + f32::from_bits(q.to_bits() ^ ((h & 2) << 30));
        }
    }
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let lerp = |a: f32, b: f32, t: f32| a + t * (b - a);
    for k in 0..LANES {
        let (u, v, w) = (fade(x[k]), fade(y[k]), fade(z[k]));
        d[k] = lerp(
            lerp(lerp(n[0][k], n[1][k], u), lerp(n[2][k], n[3][k], u), v),
            lerp(lerp(n[4][k], n[5][k], u), lerp(n[6][k], n[7][k], u), v),
            w,
        )
        .to_bits();
    }
}

/// The library's `value_noise3`.
#[inline(always)]
pub fn value3(d: &mut Column, [x, y, z]: [&Column; 3], seed: &Column) {
    let ((ix, x), (iy, y), (iz, z)) = (cells(x), cells(y), cells(z));
    let mut n = [[0.0f32; LANES]; 8];
    for (c, n) in n.iter_mut().enumerate() {
        let (a, b, e) = ((c & 1) as u32, ((c >> 1) & 1) as u32, (c >> 2) as u32);
        for k in 0..LANES {
            let h = pcg((ix[k] as u32).wrapping_add(a).wrapping_mul(HASH[0])
                ^ (iy[k] as u32).wrapping_add(b).wrapping_mul(HASH[1])
                ^ (iz[k] as u32).wrapping_add(e).wrapping_mul(HASH[2])
                ^ seed[k]);
            n[k] = (h >> 8) as i32 as f32 / 16_777_216.0;
        }
    }
    let fade = |t: f32| t * t * (3.0 - 2.0 * t);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    for k in 0..LANES {
        let (u, v, w) = (fade(x[k]), fade(y[k]), fade(z[k]));
        d[k] = lerp(
            lerp(lerp(n[0][k], n[1][k], u), lerp(n[2][k], n[3][k], u), v),
            lerp(lerp(n[4][k], n[5][k], u), lerp(n[6][k], n[7][k], u), v),
            w,
        )
        .to_bits();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_core::math::double;

    /// Near the exact values, and its noises og-core's to the bit.
    #[test]
    fn agrees_with_the_library() {
        let near = |a: f32, b: f64, what: &str| {
            let off = (f64::from(a) - b).abs();
            assert!(off <= 4e-7 * b.abs().max(1.0), "{what}: {a}, not {b}");
        };
        for i in -4000..4000 {
            let x = i as f32 * 0.0137;
            let w = f64::from(x);
            near(sine(x, 0), double::sin(w), "sin");
            near(sine(x, 1), double::cos(w), "cos");
            let e = double::exp(f64::from(x * 0.4));
            assert!((f64::from(exp(x * 0.4)) / e - 1.0).abs() < 2e-6, "exp {x}");
            let y = 1.7 - x;
            near(atan2(x, y), double::atan2(w, f64::from(y)), "atan2");
            if x > 0.0 {
                near(ln(x), double::ln(w), "ln");
                let p = double::pow(w, f64::from(0.37f32));
                assert!((f64::from(pow(x, 0.37)) / p - 1.0).abs() < 2e-6, "pow {x}");
            }
            if x.abs() <= 1.0 {
                near(acos(x), double::acos(w), "acos");
                near(asin(x), double::asin(w), "asin");
            }
        }
        assert_eq!(pow(0.0, 2.0), 0.0);
        assert!(pow(-1.0, 2.0).is_nan() && ln(-1.0).is_nan());
        let at = |k: usize, a: f32| ((k as f32 - 31.0) * a + 0.13).to_bits();
        for seed in [0, 7, 0xffff_0001] {
            let [x, y, z] = [0.77f32, -1.31, 2.9].map(|a| core::array::from_fn(|k| at(k, a)));
            let mut d = [0; LANES];
            let point = |k: usize| [x[k], y[k], z[k]].map(f32::from_bits);
            grad3(&mut d, [&x, &y, &z], &[seed; LANES]);
            for (k, d) in d.iter().enumerate() {
                let [x, y, z] = point(k);
                assert_eq!(f32::from_bits(*d), og_core::noise::perlin3(seed, x, y, z));
            }
            value3(&mut d, [&x, &y, &z], &[seed; LANES]);
            for (k, d) in d.iter().enumerate() {
                let own = og_render_data::value_noise3(point(k).into(), seed);
                assert_eq!(f32::from_bits(*d), own);
            }
        }
    }
}
