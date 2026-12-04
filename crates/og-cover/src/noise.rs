//! Integer value noise: the clusters' patches and the edges' wander
//! (`wgsl/rules.wgsl` `cover_fbm`, `cover_warp`).

use crate::fixed::{ONE, hash, mix, smooth, smul_shr};

/// `x · 256 / size` as `x · inv >> shift` (Q8 lattice steps of `size`
/// units), its terms the host's, computed once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reciprocal {
    pub inv: u32,
    pub shift: u32,
}

impl Reciprocal {
    /// Of a size in units (at least 1).
    pub const fn of(size: u32) -> Self {
        let size = if size == 0 { 1 } else { size as u64 };
        let mut shift = 40u32;
        while shift > 0 && (1u64 << (shift + 8)) / size >= 1 << 31 {
            shift -= 1;
        }
        Reciprocal {
            inv: ((1u64 << (shift + 8)) / size) as u32,
            shift,
        }
    }

    /// `p` (units) in Q8 steps.
    pub fn steps(&self, p: i32) -> i32 {
        smul_shr(p, self.inv as i32, self.shift)
    }
}

/// One octave's turn and growth (cos 0.6 and sin 0.6 by 2.03, Q16).
const TURN_C: i32 = 109_801;
const TURN_S: i32 = 75_119;

/// Value noise at Q8 lattice point `(qx, qz)`, Q16.
fn lattice(seed: u32, qx: i32, qz: i32) -> u32 {
    let (ix, iz) = (qx >> 8, qz >> 8);
    let u = [
        smooth(((qx & 255) as u32) << 8),
        smooth(((qz & 255) as u32) << 8),
    ];
    let v = |dx: i32, dz: i32| -> i32 {
        (mix(
            mix(seed, ix.wrapping_add(dx) as u32),
            iz.wrapping_add(dz) as u32,
        ) >> 16) as i32
    };
    let lerp = |a: i32, b: i32, t: u32| a + smul_shr(b - a, t as i32, 16);
    let a = lerp(v(0, 0), v(1, 0), u[0]);
    let b = lerp(v(0, 1), v(1, 1), u[0]);
    lerp(a, b, u[1]) as u32
}

/// Three octaves of value noise of `size`-unit patches at `(x, z)`, each
/// turned off the last's axes, Q16 (0 to just under 1, about half past a
/// half).
pub fn fbm(seed: u32, size: Reciprocal, x: i32, z: i32) -> u32 {
    let (mut qx, mut qz) = (size.steps(x), size.steps(z));
    let mut sum = 0u32;
    for (octave, weight) in [4u32, 2, 1].into_iter().enumerate() {
        sum += weight * lattice(mix(seed, octave as u32), qx, qz);
        let tx = smul_shr(qx, TURN_C, 16).wrapping_sub(smul_shr(qz, TURN_S, 16));
        let tz = smul_shr(qx, TURN_S, 16).wrapping_add(smul_shr(qz, TURN_C, 16));
        (qx, qz) = (tx, tz);
    }
    (sum / 7).min(ONE - 1)
}

/// How far an edge `width` units wide moves a point at `(x, z)`: a noise
/// of `patch` patches each way, up to `width` (about 0.4 of it mostly).
pub fn warp(seed: u32, patch: Reciprocal, width: u32, x: i32, z: i32) -> [i32; 2] {
    let w = width.min(1 << 16) as i32;
    [0x2545_f491u32, 0x7f4a_7c15].map(|salt| {
        let n = fbm(hash(seed ^ salt), patch, x, z) as i32;
        ((n - 32768) * w) >> 15
    })
}
