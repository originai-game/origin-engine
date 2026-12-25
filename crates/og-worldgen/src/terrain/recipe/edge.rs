//! The edge stage: the ground eased to one height where the world ends.

use super::*;
use og_core::bounds::{Form, Region as Outline};
use og_core::glam::{DVec3, Vec3};
use og_core::math::smoothstep01;
use og_core::noise::Fbm;

/// Where the ground ends and what it eases to. Metres about the terrain's
/// centre.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub form: Form,
    /// The outline's corners along x and z (none: the terrain's own).
    pub min: Option<[f32; 2]>,
    pub max: Option<[f32; 2]>,
    /// A polygon's corners, x then z, from the middle of `min` and `max`.
    pub corners: Vec<f32>,
    /// The height at the outline and past it.
    pub height: f32,
    /// The share of the ground left on top of `height`.
    pub keep: f32,
    /// Metres inside the outline over which it eases.
    pub width: f32,
    /// Metres the edge wanders in from the outline at most, over bays of
    /// `wavelength`.
    pub wander: f32,
    pub wavelength: f32,
}

impl Edge {
    pub(super) fn check(&self) -> Result<(), String> {
        let within = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        for (key, v, lo, hi) in [
            ("height", self.height, -1e5, 1e5),
            ("keep", self.keep, 0.0, 1.0),
            ("width", self.width, 0.0, 1e5),
            ("wander", self.wander, 0.0, 1e5),
            ("wavelength", self.wavelength, 1.0, 1e6),
        ] {
            if !within(v, lo, hi) {
                return Err(format!("{key}: expected a number in {lo}..={hi}, got {v}"));
            }
        }
        let ends = self.min.iter().chain(&self.max).flatten();
        if !ends.chain(&self.corners).all(|v| within(*v, -1e7, 1e7)) {
            return Err("min, max and corners must be finite".into());
        }
        if self.form == Form::Polygon && self.corners.len() < 6 {
            return Err("corners: a polygon needs three or more".into());
        }
        Ok(())
    }

    /// The outline over a terrain of `size` metres, its height unbounded.
    fn outline(&self, size: [f32; 2]) -> Outline {
        let own = size.map(|v| v * 0.5);
        let [x0, z0] = self.min.unwrap_or(own.map(|v| -v));
        let [x1, z1] = self.max.unwrap_or(own);
        let (lo, hi) = (Vec3::new(x0, -1e9, z0), Vec3::new(x1, 1e9, z1));
        Outline::new(lo, hi, self.form, &[0, 2], &self.corners)
    }
}

pub(super) struct EdgeStage {
    pub(super) edge: Edge,
    /// The lattice position of the terrain's centre.
    pub(super) origin: [f64; 2],
    pub(super) size: [f32; 2],
}

impl Stage for EdgeStage {
    fn kind(&self) -> &'static str {
        "edge"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["heights"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["heights", "levelled"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    fn params(&self, h: &mut StableHasher) {
        let e = &self.edge;
        h.write_u32(e.form as u32);
        for end in [e.min, e.max] {
            option(h, end.map(|v| v[0]));
            option(h, end.map(|v| v[1]));
        }
        h.write_u32(e.corners.len() as u32);
        float(h, &e.corners);
        float(h, &[e.height, e.keep, e.width, e.wander, e.wavelength]);
        float(h, &self.size);
        h.write_u64(self.origin[0].to_bits());
        h.write_u64(self.origin[1].to_bits());
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let (e, ground, r) = (&self.edge, i[0].f32()?, cx.region);
        let outline = e.outline(self.size);
        let bays = Fbm {
            seed: cx.seed ^ 0x6564_6765,
            octaves: 4,
            frequency: 1.0 / e.wavelength,
            ..Fbm::default()
        };
        let most = f64::from(e.width) + f64::from(e.wander);
        let weigh = |col: usize, row: usize| -> f32 {
            let [x, z] = cx.lattice.position(r.index(col, row));
            let (x, z) = (x - self.origin[0], z - self.origin[1]);
            let mut inside = outline.inside(DVec3::new(x, 0.0, z), most);
            if inside >= most {
                return 0.0;
            }
            if inside > 0.0 && e.wander > 0.0 {
                // Four octaves seldom leave a third of -1 to 1.
                let bay = (0.5 + 1.5 * bays.at_world(x, z)).clamp(0.0, 1.0);
                inside -= f64::from(e.wander * bay);
            }
            if inside <= 0.0 {
                return 1.0;
            }
            smoothstep01((1.0 - inside / f64::from(e.width).max(1e-9)) as f32)
        };
        let lines: Vec<usize> = (0..r.rows()).collect();
        let weights: Vec<f32> = og_lanes::map(og_lanes::Site::Worldgen, &lines, 8, |&row| {
            (0..r.columns())
                .map(|col| weigh(col, row))
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
        let eased = ground.data.iter().zip(&weights).map(|(&h, &w)| {
            // Past the outline the height itself, bit for bit.
            if w >= 1.0 {
                e.height + h * e.keep
            } else {
                h + (e.height + h * e.keep - h) * w
            }
        });
        let eased = eased.collect();
        let levelled = weights.iter().map(|w| w * (1.0 - e.keep)).collect();
        Ok(vec![heights(cx, eased), heights(cx, levelled)])
    }
}
