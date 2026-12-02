//! The kernel's arithmetic: 32-bit hashes, exact wide products and the one
//! fade curve, all in integers. `wgsl/fixed.wgsl` computes each function
//! here to the same bits (it builds the 64-bit products from 16-bit limbs).
//!
//! Scales: positions in [`UNITS`] per metre (i32), heights in
//! [`HEIGHT_UNITS`] per metre (i32), shares and chances in Q16 (u32,
//! [`ONE`] whole).

/// Position units per metre along x and z.
pub const UNITS: i32 = 256;
/// Height units per metre: `floor(h * 1024)` of an f32 height in metres is
/// exact on every host (a power of two).
pub const HEIGHT_UNITS: i32 = 1024;
/// A whole share in Q16.
pub const ONE: u32 = 1 << 16;
/// No raster, rule or record.
pub const NONE: u32 = u32::MAX;

/// The kernel's hash (Wellons' lowbias32).
pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// `h` with `v` folded in.
pub fn mix(h: u32, v: u32) -> u32 {
    hash(h ^ hash(v))
}

/// Draw `k` of a copy's hash `h`, 16 bits (0..65535).
pub fn draw16(h: u32, k: u32) -> u32 {
    hash(h ^ k.wrapping_mul(0x9e37_79b9)) >> 16
}

/// The low 32 bits of `(a · b) >> s`, the product exact (s below 64).
pub fn mul_shr(a: u32, b: u32, s: u32) -> u32 {
    ((u64::from(a) * u64::from(b)) >> s) as u32
}

/// `floor(a · b / 2^s)`, the product exact; the result must fit an i32.
pub fn smul_shr(a: i32, b: i32, s: u32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> s) as i32
}

/// The product of two Q16 shares.
pub fn qmul(a: u32, b: u32) -> u32 {
    mul_shr(a, b, 16)
}

/// The smoothstep polynomial `3t² − 2t³` of a Q16 `t`, clamped to 0..1.
pub fn smooth(t: u32) -> u32 {
    if t >= ONE {
        return ONE;
    }
    let t2 = (t * t) >> 16;
    let t3 = (t2 * t) >> 16;
    3 * t2 - 2 * t3
}

/// How far `v` has come from `e0` to `e1`, Q16 and clamped, before the
/// curve: a hard step at `e1` when `e1 <= e0`.
pub fn linear(v: i32, e0: i32, e1: i32) -> u32 {
    if e1 <= e0 {
        return if v >= e1 { ONE } else { 0 };
    }
    if v <= e0 {
        return 0;
    }
    if v >= e1 {
        return ONE;
    }
    let span = e1.wrapping_sub(e0) as u32;
    let num = v.wrapping_sub(e0) as u32;
    // Both brought under 2^15 so the quotient's numerator fits.
    let bits = 32 - span.leading_zeros();
    let k = bits.saturating_sub(15);
    let d = (span >> k).max(1);
    (((num >> k) << 16) / d).min(ONE)
}

/// The one fade curve: smoothstep from `e0` to `e1` (Q16).
pub fn ramp(v: i32, e0: i32, e1: i32) -> u32 {
    smooth(linear(v, e0, e1))
}

/// A band over `[e[1], e[2]]`: 1 inside, falling along [`ramp`] to 0 at
/// `e[0]` and `e[3]` (a hard edge where they meet it).
pub fn band(v: i32, e: [i32; 4]) -> u32 {
    qmul(ramp(v, e[0], e[1]), ONE - ramp(v, e[2], e[3]))
}

/// `floor(sqrt(x))`.
pub fn isqrt(x: u32) -> u32 {
    let mut r = 0u32;
    let mut bit = 1u32 << 30;
    let mut x = x;
    while bit > x {
        bit >>= 2;
    }
    while bit != 0 {
        if x >= r + bit {
            x -= r + bit;
            r = (r >> 1) + bit;
        } else {
            r >>= 1;
        }
        bit >>= 2;
    }
    r
}

/// `t^(2^k)` of a Q16 share: squared `k` times, or its square root taken
/// `-k` times.
fn power(t: u32, k: i32) -> u32 {
    let mut t = t.min(ONE);
    if k >= 0 {
        for _ in 0..k {
            t = qmul(t, t);
        }
    } else {
        for _ in 0..-k {
            t = if t >= ONE { ONE } else { isqrt(t << 16) };
        }
    }
    t
}

/// A uniform Q16 draw `t` leant by `skew` (Q8, -4 to 4): `t^(2^skew)`,
/// between the whole powers linearly, so the median copy stands
/// `0.5^(2^skew)` of the way along a range; 0 keeps `t`.
pub fn skewed(t: u32, skew: i32) -> u32 {
    let k = skew >> 8;
    let f = skew & 255;
    let a = power(t, k) as i32;
    if f == 0 {
        return a as u32;
    }
    let b = power(t, k + 1) as i32;
    (a + (((b - a) * f) >> 8)) as u32
}

/// Whether `(dx, dz)` lies nearer than `g` (units, below 2^15).
pub fn nearer(dx: i32, dz: i32, g: u32) -> bool {
    let (ax, az) = (dx.unsigned_abs(), dz.unsigned_abs());
    if ax >= g || az >= g {
        return false;
    }
    ax * ax + az * az < g * g
}

/// A point of the unit disc from draws `k`, `k + 1`, ... of `h` (Q15 each
/// axis), tried up to eight times; (0, 32767) when none lands.
pub fn disc(h: u32, k: u32) -> [i32; 2] {
    for i in 0..8 {
        let a = draw16(h, k + 2 * i) as i32 - 32768;
        let b = draw16(h, k + 2 * i + 1) as i32 - 32768;
        let d = (a * a) as u32 + (b * b) as u32;
        if d > 1 << 16 && d <= 1 << 30 {
            return [a, b];
        }
    }
    [0, 32767]
}
