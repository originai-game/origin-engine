//! Climate over a height field: temperature from latitude and altitude, and
//! rainfall with the uplift on windward slopes and the shadow behind
//! ridges. Every number is the game's; nothing here holds a planet.

use crate::analyse::{gradient, inner, spacing};
use crate::graph::{Context, Layer, Reach, Stage};
use crate::region::{Field, Lattice};
use og_core::hash::StableHasher;

/// `base - latitude · |z - equator| - lapse · height`, in the game's unit
/// (degrees, usually): the warmest line runs along x at `z = equator`
/// metres and it cools by `latitude` per metre away from it and by `lapse`
/// per metre of height. A world lit from one pole puts its equator beyond
/// its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Temperature {
    pub base: f32,
    pub equator: f64,
    pub latitude: f32,
    pub lapse: f32,
}

impl Temperature {
    pub fn check(&self) -> Result<(), String> {
        let finite = self.base.is_finite()
            && self.equator.is_finite()
            && self.latitude.is_finite()
            && self.lapse.is_finite();
        finite
            .then_some(())
            .ok_or_else(|| "temperature: base, equator, latitude and lapse must be finite".into())
    }
}

/// The temperature at every sample of `height`'s region.
pub fn temperature(lattice: &Lattice, height: &Field<f32>, t: &Temperature) -> Field<f32> {
    let region = height.region;
    Field::from_fn(region, |c, r| {
        let [_, z] = lattice.position(region.index(c, r));
        t.base - t.latitude * (z - t.equator).abs() as f32 - t.lapse * height.at(c, r)
    })
}

/// Rainfall carried by a wind (after the linear orographic models, Smith
/// and Barstad 2004, reduced to two local terms):
///
/// `base · (1 + windward · max(0, rise)) / (1 + shadow · max(0, block))`
///
/// where `rise` is the ground's rise per metre along `wind` (the direction
/// the wind blows toward, x and z, any length) and `block` the most any
/// ground up to `reach` steps upwind stands above the sample, weighted
/// down linearly to nothing at `reach`. A step is the lattice's finer
/// spacing, so `reach` is also the stage's reach in samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rainfall {
    pub base: f32,
    pub wind: [f32; 2],
    /// Steps upwind a ridge still shadows a sample, at most
    /// [`MAX_REACH`].
    pub reach: u32,
    /// Per unit of rise.
    pub windward: f32,
    /// Per metre of ground above the sample.
    pub shadow: f32,
}

/// The most steps upwind a rainfall reads.
pub const MAX_REACH: u32 = 4096;

impl Rainfall {
    pub fn check(&self) -> Result<(), String> {
        let [wx, wz] = self.wind;
        if ![self.base, wx, wz, self.windward, self.shadow]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err("rainfall: every number must be finite".into());
        }
        if wx == 0.0 && wz == 0.0 {
            return Err("rainfall.wind must not be zero".into());
        }
        if self.windward < 0.0 || self.shadow < 0.0 {
            return Err("rainfall: windward and shadow must not be negative".into());
        }
        if self.reach > MAX_REACH {
            return Err(format!(
                "rainfall.reach is {} steps: at most {MAX_REACH}",
                self.reach
            ));
        }
        Ok(())
    }
}

/// The rainfall at every sample of `height`'s region. A sample reads the
/// heights up to `reach` samples upwind, clamped to the haloed grid, so a
/// tile agrees with its neighbour where its halo covers `reach` (and one
/// sample for the slope).
pub fn rainfall(lattice: &Lattice, height: &Field<f32>, p: &Rainfall) -> Field<f32> {
    let s = spacing(lattice);
    let [wx, wz] = p.wind;
    let wl = (wx * wx + wz * wz).sqrt();
    let (wx, wz) = (wx / wl, wz / wl);
    let step = s[0].min(s[1]);
    let (cols, rows) = (height.region.columns() as i64, height.region.rows() as i64);
    // Each upwind step as a whole-sample offset and a fraction that do not
    // depend on the sample, so every tile reads the same bits.
    let split = |o: f32| {
        let up = o.ceil();
        (up as i64, up - o)
    };
    let taps: Vec<(f32, i64, f32, i64, f32)> = (1..=p.reach)
        .map(|k| {
            let d = k as f32 * step;
            let (dc, fx) = split(wx * d / s[0]);
            let (dr, fz) = split(wz * d / s[1]);
            (1.0 - k as f32 / p.reach as f32, dc, fx, dr, fz)
        })
        .collect();
    let h =
        |c: i64, r: i64| height.at(c.clamp(0, cols - 1) as usize, r.clamp(0, rows - 1) as usize);
    Field::from_fn(height.region, |c, r| {
        let [gx, gz] = gradient(s, height, c, r);
        let rise = (gx * wx + gz * wz).max(0.0);
        let here = height.at(c, r);
        let (c, r) = (c as i64, r as i64);
        let mut block = 0.0f32;
        for &(fade, dc, fx, dr, fz) in &taps {
            let (x, z) = (c - dc, r - dr);
            let top = h(x, z) + (h(x + 1, z) - h(x, z)) * fx;
            let bottom = h(x, z + 1) + (h(x + 1, z + 1) - h(x, z + 1)) * fx;
            block = block.max((top + (bottom - top) * fz - here) * fade);
        }
        p.base * (1.0 + p.windward * rise) / (1.0 + p.shadow * block)
    })
}

/// [`temperature`] as a stage: `height` to `temperature`.
impl Stage for Temperature {
    fn kind(&self) -> &'static str {
        "temperature"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["height"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["temperature"]
    }
    fn params(&self, h: &mut StableHasher) {
        for v in [self.base, self.latitude, self.lapse] {
            h.write_u32(v.to_bits());
        }
        h.write_u64(self.equator.to_bits());
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        self.check()?;
        Ok(vec![Layer::F32(temperature(cx.lattice, i[0].f32()?, self))])
    }
}

/// [`rainfall`] as a stage: `height` to `rainfall`.
impl Stage for Rainfall {
    fn kind(&self) -> &'static str {
        "rainfall"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["height"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["rainfall"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(self.reach.max(1))
    }
    fn params(&self, h: &mut StableHasher) {
        let [wx, wz] = self.wind;
        for v in [self.base, wx, wz, self.windward, self.shadow] {
            h.write_u32(v.to_bits());
        }
        h.write_u32(self.reach);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        self.check()?;
        let out = rainfall(cx.lattice, i[0].f32()?, self);
        Ok(vec![Layer::F32(inner(&out, cx.region))])
    }
}
