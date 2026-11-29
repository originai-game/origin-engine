//! Analysis of a height field: slope, curvature, wetness and exposure, each
//! an ordinary field over the same region that any later stage reads as a
//! mask.
//!
//! A sample's value reads its 3 × 3 neighbourhood; the outermost ring of the
//! haloed grid uses one-sided differences instead, so a region with a halo
//! of one or more gives its interior the values its neighbours give theirs.
//! The arithmetic is IEEE-exact (`+`, `-`, `*`, `/`, `sqrt`) with the
//! series below, so native and wasm agree bit for bit.

use crate::graph::{Context, Layer, Reach, Stage};
use crate::region::{Field, Lattice, Region};
use og_core::hash::StableHasher;

/// The gradient `[∂h/∂x, ∂h/∂z]` at haloed sample `[c, r]`, in metres per
/// metre: central differences, one-sided on the haloed grid's edge.
pub(crate) fn gradient(spacing: [f32; 2], h: &Field<f32>, c: usize, r: usize) -> [f32; 2] {
    let (cols, rows) = (h.region.columns(), h.region.rows());
    let (c0, c1) = (c.saturating_sub(1), (c + 1).min(cols - 1));
    let (r0, r1) = (r.saturating_sub(1), (r + 1).min(rows - 1));
    let gx = if c1 > c0 {
        (h.at(c1, r) - h.at(c0, r)) / ((c1 - c0) as f32 * spacing[0])
    } else {
        0.0
    };
    let gz = if r1 > r0 {
        (h.at(c, r1) - h.at(c, r0)) / ((r1 - r0) as f32 * spacing[1])
    } else {
        0.0
    };
    [gx, gz]
}

pub(crate) fn spacing(lattice: &Lattice) -> [f32; 2] {
    [lattice.spacing[0] as f32, lattice.spacing[1] as f32]
}

/// The slope in degrees, 0 flat to 90 vertical.
pub fn slope(lattice: &Lattice, height: &Field<f32>) -> Field<f32> {
    let s = spacing(lattice);
    Field::from_fn(height.region, |c, r| {
        let [gx, gz] = gradient(s, height, c, r);
        atan_degrees((gx * gx + gz * gz).sqrt())
    })
}

/// The curvature in 1/m: the negative Laplacian of the height, positive on
/// ridges and crests, negative in hollows and channels, zero on a plane.
pub fn curvature(lattice: &Lattice, height: &Field<f32>) -> Field<f32> {
    let [dx, dz] = spacing(lattice);
    let (cols, rows) = (height.region.columns(), height.region.rows());
    Field::from_fn(height.region, |c, r| {
        // On the edge the second difference is the one inside.
        let cc = c.clamp(1, cols.saturating_sub(2).max(1));
        let rc = r.clamp(1, rows.saturating_sub(2).max(1));
        let second = |a: f32, b: f32, m: f32, d: f32| (a + b - 2.0 * m) / (d * d);
        let xx = if cols >= 3 {
            second(
                height.at(cc - 1, r),
                height.at(cc + 1, r),
                height.at(cc, r),
                dx,
            )
        } else {
            0.0
        };
        let zz = if rows >= 3 {
            second(
                height.at(c, rc - 1),
                height.at(c, rc + 1),
                height.at(c, rc),
                dz,
            )
        } else {
            0.0
        };
        -(xx + zz)
    })
}

/// The slope a flat sample reads as in [`wetness`]: tan 0.057°, so the index
/// stays finite where the ground is level.
pub const FLAT: f32 = 1.0e-3;

/// The topographic wetness index `ln(a / tan β)` (Beven and Kirkby 1979):
/// `a` is the area draining through a sample per metre of contour, `flow`
/// (the upslope area in m², its own cell included, as flow accumulation
/// writes it) over the mean sample spacing, and `β` the slope, at least
/// [`FLAT`]. Wet hollows and valley floors read high, dry crests low.
pub fn wetness(lattice: &Lattice, height: &Field<f32>, flow: &Field<f32>) -> Field<f32> {
    assert_eq!(
        height.region, flow.region,
        "wetness: flow over the height's region"
    );
    let s = spacing(lattice);
    let width = (s[0] + s[1]) * 0.5;
    Field::from_fn(height.region, |c, r| {
        let [gx, gz] = gradient(s, height, c, r);
        let tan = (gx * gx + gz * gz).sqrt().max(FLAT);
        let a = flow.at(c, r).max(f32::MIN_POSITIVE) / width;
        ln(a / tan)
    })
}

/// How squarely the ground faces `toward` (a direction in world space, y
/// up, such as the sun's or the prevailing wind's; any length): the cosine
/// between the surface normal and it, 1 facing it, 0 edge on, -1 facing
/// away.
pub fn exposure(lattice: &Lattice, height: &Field<f32>, toward: [f32; 3]) -> Field<f32> {
    let s = spacing(lattice);
    let [tx, ty, tz] = toward;
    let tl = (tx * tx + ty * ty + tz * tz).sqrt();
    Field::from_fn(height.region, |c, r| {
        if tl <= 0.0 {
            return 0.0;
        }
        let [gx, gz] = gradient(s, height, c, r);
        // The normal of y = h(x, z) is (-gx, 1, -gz), normalised.
        let nl = (gx * gx + 1.0 + gz * gz).sqrt();
        (-gx * tx + ty - gz * tz) / (nl * tl)
    })
}

/// arctan(x) in degrees, x ≥ 0: two half-angle reductions to |x| ≤
/// tan(π/16), then its series (error under 1e-9 rad).
pub(crate) fn atan_degrees(x: f32) -> f32 {
    let (x, flip) = if x > 1.0 { (1.0 / x, true) } else { (x, false) };
    let x1 = x / (1.0 + (1.0 + x * x).sqrt());
    let x2 = x1 / (1.0 + (1.0 + x1 * x1).sqrt());
    let s = x2 * x2;
    let series = x2
        * (1.0 - s * (1.0 / 3.0 - s * (1.0 / 5.0 - s * (1.0 / 7.0 - s * (1.0 / 9.0 - s / 11.0)))));
    let a = 4.0 * series;
    let a = if flip {
        std::f32::consts::FRAC_PI_2 - a
    } else {
        a
    };
    a * (180.0 / std::f32::consts::PI)
}

/// The natural logarithm of a positive finite `x`, without platform `libm`:
/// `x = m · 2^e` with `m` in [√½, √2), then `ln m = 2 atanh s`,
/// `s = (m - 1) / (m + 1)`, by its series to s¹³ (|s| ≤ 0.172, error under
/// 1e-11), in f64.
pub(crate) fn ln(x: f32) -> f32 {
    let mut x = f64::from(x);
    let mut e = 0i64;
    if x < f64::from(f32::MIN_POSITIVE) {
        x *= (1u64 << 52) as f64;
        e -= 52;
    }
    let bits = x.to_bits();
    e += ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > std::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let series = 2.0
        * s
        * (1.0
            + s2 * (1.0 / 3.0
                + s2 * (1.0 / 5.0
                    + s2 * (1.0 / 7.0 + s2 * (1.0 / 9.0 + s2 * (1.0 / 11.0 + s2 / 13.0))))));
    (e as f64 * std::f64::consts::LN_2 + series) as f32
}

/// `f`, computed over a larger halo, cut to `region` (a stage's outputs
/// cover its own region; its inputs that region grown by its reach).
pub(crate) fn inner<T: Copy>(f: &Field<T>, region: Region) -> Field<T> {
    let skip = (f.region.halo - region.halo) as usize;
    Field::from_fn(region, |c, r| f.at(c + skip, r + skip))
}

/// [`slope`] as a stage: `height` to `slope`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slope;

impl Stage for Slope {
    fn kind(&self) -> &'static str {
        "slope"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["height"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["slope"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(1)
    }
    fn params(&self, _: &mut StableHasher) {}
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let out = slope(cx.lattice, i[0].f32()?);
        Ok(vec![Layer::F32(inner(&out, cx.region))])
    }
}

/// [`curvature`] as a stage: `height` to `curvature`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Curvature;

impl Stage for Curvature {
    fn kind(&self) -> &'static str {
        "curvature"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["height"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["curvature"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(1)
    }
    fn params(&self, _: &mut StableHasher) {}
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let out = curvature(cx.lattice, i[0].f32()?);
        Ok(vec![Layer::F32(inner(&out, cx.region))])
    }
}

/// [`wetness`] as a stage: `height` and `flow` (stream H's flow
/// accumulation, in m²) to `wetness`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wetness;

impl Stage for Wetness {
    fn kind(&self) -> &'static str {
        "wetness"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["height", "flow"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["wetness"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(1)
    }
    fn params(&self, _: &mut StableHasher) {}
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let (height, flow) = (i[0].f32()?, i[1].f32()?);
        if height.region != flow.region {
            return Err("flow must cover the height's region".into());
        }
        let out = wetness(cx.lattice, height, flow);
        Ok(vec![Layer::F32(inner(&out, cx.region))])
    }
}

/// [`exposure`] toward `toward` as a stage: `height` to `exposure`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    pub toward: [f32; 3],
}

impl Stage for Exposure {
    fn kind(&self) -> &'static str {
        "exposure"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["height"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["exposure"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(1)
    }
    fn params(&self, h: &mut StableHasher) {
        for v in self.toward {
            h.write_u32(v.to_bits());
        }
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let out = exposure(cx.lattice, i[0].f32()?, self.toward);
        Ok(vec![Layer::F32(inner(&out, cx.region))])
    }
}
