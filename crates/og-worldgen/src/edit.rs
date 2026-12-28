//! Edit layers: hand edits laid over generated results that hold when the
//! seed or the stages before them change.
//!
//! An [`EditLayer`] is a list of [`Op`]s (raise or lower, flatten, smooth,
//! a height stamp, paint a material layer, cut or fill holes) limited by
//! its [`Mask`]. Every position is metres in an authored frame whose origin
//! stands at `origin` in the lattice's world frame (a terrain's own centre
//! for `file.terrain` and og.procgen.heightmap), never a sample index, so
//! an edit covers the same ground when the samples, the seed or the
//! upstream stages change. Heights an edit does not state (a flatten or a
//! stamp without `height`) come from the ground it is laid on, so a pad
//! follows the land it was made for.
//!
//! [`apply`] carries out one layer over a [`Surface`] (the heights, the
//! control pages and the holes as they stand). The mask is evaluated once,
//! on the surface the layer receives, and the ops then run in their order,
//! each reading what the one before it wrote.
//!
//! Integer indexing, f64 positions and `+ - * / sqrt`, with og-core's
//! sine and cosine for a stamp's turn: the same bits on every host.

use crate::place::Band;
use crate::region::{Field, Lattice, Region};
use og_core::hash::StableHasher;
use std::ops::Range;
use std::sync::Arc;

/// The most layers a paint op names (the cooked terrain's control map).
pub const MAX_LAYERS: u32 = og_render_data::terrain::MAX_TERRAIN_LAYERS as u32;

/// An outline in the authored frame, metres along x and z.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Circle {
        centre: [f64; 2],
        radius: f64,
    },
    /// Even-odd, at least three corners.
    Polygon {
        points: Vec<[f64; 2]>,
    },
    /// Within `width / 2` of a polyline of at least two points.
    Path {
        points: Vec<[f64; 2]>,
        width: f64,
    },
}

impl Shape {
    /// Metres from the outline: below 0 inside, by how deep.
    pub fn distance(&self, x: f64, z: f64) -> f64 {
        match self {
            Shape::Circle { centre, radius } => {
                let (dx, dz) = (x - centre[0], z - centre[1]);
                (dx * dx + dz * dz).sqrt() - radius
            }
            Shape::Polygon { points } => {
                let n = points.len();
                let mut inside = false;
                let mut near = f64::INFINITY;
                for k in 0..n {
                    let a = points[k];
                    let b = points[(k + n - 1) % n];
                    if (a[1] > z) != (b[1] > z)
                        && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0]
                    {
                        inside = !inside;
                    }
                    near = near.min(segment(a, b, x, z));
                }
                if inside { -near.sqrt() } else { near.sqrt() }
            }
            Shape::Path { points, width } => {
                let near = points
                    .windows(2)
                    .map(|s| segment(s[0], s[1], x, z))
                    .fold(f64::INFINITY, f64::min);
                near.sqrt() - width * 0.5
            }
        }
    }

    /// Its bounding box: min x, min z, max x, max z.
    pub fn bounds(&self) -> [f64; 4] {
        let around = |points: &[[f64; 2]], pad: f64| {
            let mut b = [f64::INFINITY, f64::INFINITY, -f64::INFINITY, -f64::INFINITY];
            for p in points {
                b = [
                    b[0].min(p[0]),
                    b[1].min(p[1]),
                    b[2].max(p[0]),
                    b[3].max(p[1]),
                ];
            }
            [b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad]
        };
        match self {
            Shape::Circle { centre, radius } => around(&[*centre], *radius),
            Shape::Polygon { points } => around(points, 0.0),
            Shape::Path { points, width } => around(points, width * 0.5),
        }
    }

    pub fn check(&self) -> Result<(), String> {
        let finite = |p: &[[f64; 2]]| p.iter().flatten().all(|v| v.is_finite());
        let size = |v: f64| v.is_finite() && v >= 0.0;
        let ok = match self {
            Shape::Circle { centre, radius } => finite(&[*centre]) && size(*radius),
            Shape::Polygon { points } => points.len() >= 3 && finite(points),
            Shape::Path { points, width } => points.len() >= 2 && finite(points) && size(*width),
        };
        if ok {
            Ok(())
        } else {
            Err("a shape needs finite points (a polygon three or more, a path two or more) and a finite radius or width of 0 or more".into())
        }
    }

    pub fn feed(&self, h: &mut StableHasher) {
        let points = |h: &mut StableHasher, p: &[[f64; 2]]| {
            h.write_u32(p.len() as u32);
            for v in p.iter().flatten() {
                h.write_u64(v.to_bits());
            }
        };
        match self {
            Shape::Circle { centre, radius } => {
                h.write_u32(0);
                points(h, &[*centre]);
                h.write_u64(radius.to_bits());
            }
            Shape::Polygon { points: p } => {
                h.write_u32(1);
                points(h, p);
            }
            Shape::Path { points: p, width } => {
                h.write_u32(2);
                points(h, p);
                h.write_u64(width.to_bits());
            }
        }
    }
}

/// The squared distance from `(x, z)` to the segment `a`–`b`.
fn segment(a: [f64; 2], b: [f64; 2], x: f64, z: f64) -> f64 {
    let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
    let len = ex * ex + ez * ez;
    let t = if len > 0.0 {
        (((x - a[0]) * ex + (z - a[1]) * ez) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (dx, dz) = (x - (a[0] + ex * t), z - (a[1] + ez * t));
    dx * dx + dz * dz
}

/// A shape with a soft edge: 1 inside, easing to 0 over `falloff` metres
/// beyond its outline (0: a hard edge).
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub shape: Shape,
    pub falloff: f64,
}

impl Area {
    pub fn weight(&self, x: f64, z: f64) -> f32 {
        self.weight_moved(x, z, 0.0)
    }

    /// Its weight with the outline `out` metres further out.
    fn weight_moved(&self, x: f64, z: f64, out: f64) -> f32 {
        let d = self.shape.distance(x, z) - out;
        if d <= 0.0 {
            1.0
        } else if d >= self.falloff {
            0.0
        } else {
            ease(1.0 - d / self.falloff) as f32
        }
    }

    fn bounds(&self) -> [f64; 4] {
        let [a, b, c, d] = self.shape.bounds();
        let f = self.falloff;
        [a - f, b - f, c + f, d + f]
    }

    fn check(&self) -> Result<(), String> {
        self.shape.check()?;
        if !(self.falloff.is_finite() && self.falloff >= 0.0) {
            return Err(format!(
                "falloff must be finite and 0 or more, got {}",
                self.falloff
            ));
        }
        Ok(())
    }

    fn feed(&self, h: &mut StableHasher) {
        self.shape.feed(h);
        h.write_u64(self.falloff.to_bits());
    }
}

/// `from` moved toward `to` by `w`, exactly `to` at a weight of 1 (a pad's
/// samples stand at one height bit for bit).
fn toward(from: f32, to: f32, w: f32) -> f32 {
    if w >= 1.0 { to } else { from + (to - from) * w }
}

/// Smoothstep of `t` in 0..1.
fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What breaks up a mask's outlines: a noise of `octaves` with features
/// `wavelength` metres across, `stretch` times longer along `azimuth`
/// (degrees clockwise from -z), that moves them by up to `reach` metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breakup {
    pub reach: f32,
    pub wavelength: f32,
    pub octaves: u32,
    pub stretch: f32,
    pub azimuth: f32,
    pub seed: u32,
}

impl Breakup {
    /// How far out the outlines move, by the authored place.
    fn moves(self) -> impl Fn(f64, f64) -> f64 {
        let (sin, cos) = og_core::math::sin_cos(self.azimuth.to_radians());
        let (sin, cos) = (f64::from(sin), f64::from(cos));
        let across = 1.0 / f64::from(self.wavelength);
        let along = across / f64::from(self.stretch);
        move |x, z| {
            let u = (x * sin - z * cos) * along;
            let v = (x * cos + z * sin) * across;
            let n = crate::terrain::fbm(self.seed, u as f32, v as f32, self.octaves, 2.0, 0.5).0;
            f64::from(self.reach) * f64::from(n)
        }
    }

    fn check(&self) -> Result<(), String> {
        let from = |v: f32, least: f32| v.is_finite() && v >= least;
        if from(self.reach, 0.0)
            && from(self.wavelength, 1.0e-3)
            && from(self.stretch, 1.0)
            && self.azimuth.is_finite()
            && (1..=12).contains(&self.octaves)
        {
            Ok(())
        } else {
            Err("mask.breakup needs a reach of 0 or more, a wavelength of 0.001 or more, a stretch of 1 or more, 1 to 12 octaves and a finite azimuth".into())
        }
    }
}

/// Where a layer acts: inside any of its areas (everywhere with none), or
/// outside them all when inverted, times a band of the height and of the
/// slope (degrees) of the surface the layer receives.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub areas: Vec<Area>,
    pub breakup: Option<Breakup>,
    pub invert: bool,
    pub height: Band,
    pub slope: Band,
}

impl Default for Mask {
    fn default() -> Self {
        Mask {
            areas: Vec::new(),
            breakup: None,
            invert: false,
            height: Band {
                min: -1.0e6,
                max: 1.0e6,
                fade: 0.0,
            },
            slope: Band {
                min: 0.0,
                max: 90.0,
                fade: 0.0,
            },
        }
    }
}

impl Mask {
    /// How far each sample of `ground` lies in it, its authored frame's origin
    /// at `origin` in the lattice's world frame.
    pub fn over(&self, lattice: &Lattice, origin: [f64; 2], ground: &Field<f32>) -> Field<f32> {
        let slope = (self.slope.min > 0.0 || self.slope.max < 90.0)
            .then(|| crate::analyse::slope(lattice, ground));
        let moves = self.breakup.map(Breakup::moves);
        Field::from_fn(ground.region, |c, r| {
            let [x, z] = position(lattice, ground.region, origin, c, r, 0.0);
            let mut w = if self.areas.is_empty() {
                1.0
            } else {
                let out = moves.as_ref().map_or(0.0, |m| m(x, z));
                self.areas
                    .iter()
                    .map(|a| a.weight_moved(x, z, out))
                    .fold(0.0f32, f32::max)
            };
            if self.invert {
                w = 1.0 - w;
            }
            w *= self.height.at(ground.at(c, r));
            if let Some(s) = &slope {
                w *= self.slope.at(s.at(c, r));
            }
            w
        })
    }

    pub fn check(&self) -> Result<(), String> {
        let band = |name: &str, b: &Band| {
            if b.min.is_finite()
                && b.max.is_finite()
                && b.min <= b.max
                && b.fade.is_finite()
                && b.fade >= 0.0
            {
                Ok(())
            } else {
                Err(format!(
                    "mask {name}: needs an ascending finite range and a fade of 0 or more"
                ))
            }
        };
        for (i, a) in self.areas.iter().enumerate() {
            a.check().map_err(|e| format!("mask.areas[{i}]: {e}"))?;
        }
        if let Some(b) = &self.breakup {
            b.check()?;
        }
        band("height", &self.height)?;
        band("slope", &self.slope)
    }

    pub fn feed(&self, h: &mut StableHasher) {
        h.write_u32(self.areas.len() as u32);
        self.areas.iter().for_each(|a| a.feed(h));
        h.write_u32(u32::from(self.breakup.is_some()));
        if let Some(b) = &self.breakup {
            for v in [b.reach, b.wavelength, b.stretch, b.azimuth] {
                h.write_u32(v.to_bits());
            }
            h.write_u32(b.octaves);
            h.write_u32(b.seed);
        }
        h.write_u32(u32::from(self.invert));
        for b in [&self.height, &self.slope] {
            for v in [b.min, b.max, b.fade] {
                h.write_u32(v.to_bits());
            }
        }
    }
}

/// Which way a flatten moves the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Both,
    /// Only raises ground below the height (fills).
    Up,
    /// Only lowers ground above it (cuts).
    Down,
}

/// How a stamp's heights meet the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    /// The ground plus the stamp's heights.
    #[default]
    Add,
    /// The higher of the ground and the stamp's surface.
    Raise,
    /// The lower of the two.
    Lower,
    /// The stamp's surface.
    Replace,
}

/// A heightfield laid on the ground: `columns` × `rows` metres (row-major
/// from -z, each from -x) over a `size` rectangle centred on `centre`,
/// turned `rotation` radians about +y.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamp {
    pub centre: [f64; 2],
    pub size: [f64; 2],
    pub rotation: f32,
    pub columns: u32,
    pub rows: u32,
    pub heights: Arc<[f32]>,
    /// The height its zero stands at; `None`: the ground's mean under it
    /// (Add ignores it).
    pub height: Option<f32>,
    /// Multiplies its heights.
    pub scale: f32,
    pub blend: Blend,
    /// Metres inside its rectangle's edge over which it eases in.
    pub falloff: f64,
    pub strength: f32,
}

/// One edit, in a layer's order.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// The ground moved up by `amount` metres (down when negative).
    Raise {
        area: Area,
        amount: f32,
    },
    /// The ground moved toward `height` (`None`: the mean of the ground
    /// inside the outline) by `strength`.
    Flatten {
        area: Area,
        height: Option<f32>,
        strength: f32,
        side: Side,
    },
    /// The ground moved toward its average over `radius` metres by
    /// `strength` (three box passes, about a Gaussian).
    Smooth {
        area: Area,
        radius: f32,
        strength: f32,
    },
    Stamp(Stamp),
    /// The paint overlay moved toward layer `layer` alone by `strength`
    /// (premultiplied: the overlay covers what lies under it by its sum).
    Paint {
        area: Area,
        layer: u32,
        strength: f32,
    },
    /// Cells whose centre weighs at least a half cut out.
    Hole {
        area: Area,
    },
    /// Cells whose centre weighs at least a half filled in.
    Fill {
        area: Area,
    },
}

impl Op {
    pub fn kind(&self) -> &'static str {
        match self {
            Op::Raise { .. } => "raise",
            Op::Flatten { .. } => "flatten",
            Op::Smooth { .. } => "smooth",
            Op::Stamp(_) => "stamp",
            Op::Paint { .. } => "paint",
            Op::Hole { .. } => "hole",
            Op::Fill { .. } => "fill",
        }
    }
}

/// One edit layer: its mask and its ops in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditLayer {
    pub mask: Mask,
    pub ops: Vec<Op>,
}

impl EditLayer {
    /// The control pages its paint needs (0: it does not paint).
    pub fn pages(&self) -> usize {
        self.ops
            .iter()
            .filter_map(|o| match o {
                Op::Paint { layer, .. } => Some(*layer as usize / 4 + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }

    /// Whether it cuts or fills holes.
    pub fn holes(&self) -> bool {
        self.ops
            .iter()
            .any(|o| matches!(o, Op::Hole { .. } | Op::Fill { .. }))
    }

    /// Whether it moves the ground (any op but paint, hole and fill).
    pub fn moves(&self) -> bool {
        self.ops
            .iter()
            .any(|o| !matches!(o, Op::Paint { .. } | Op::Hole { .. } | Op::Fill { .. }))
    }

    /// Refuses a number its ops would not carry out as stated.
    pub fn check(&self) -> Result<(), String> {
        fn unit(name: &str, v: f32) -> Result<(), String> {
            if v.is_finite() && (0.0..=1.0).contains(&v) {
                Ok(())
            } else {
                Err(format!("{name} must be in 0..1, got {v}"))
            }
        }
        self.mask.check()?;
        for (i, op) in self.ops.iter().enumerate() {
            let at = |e: String| format!("edits[{i}] ({}): {e}", op.kind());
            match op {
                Op::Raise { area, amount } => {
                    area.check().map_err(at)?;
                    if !amount.is_finite() {
                        return Err(at(format!("amount must be finite, got {amount}")));
                    }
                }
                Op::Flatten {
                    area,
                    height,
                    strength,
                    ..
                } => {
                    area.check().map_err(at)?;
                    unit("strength", *strength).map_err(at)?;
                    if height.is_some_and(|h| !h.is_finite()) {
                        return Err(at("height must be finite".into()));
                    }
                }
                Op::Smooth {
                    area,
                    radius,
                    strength,
                } => {
                    area.check().map_err(at)?;
                    unit("strength", *strength).map_err(at)?;
                    if !(radius.is_finite() && *radius > 0.0 && *radius <= 1.0e4) {
                        return Err(at(format!(
                            "radius must be above 0 and at most 10000 m, got {radius}"
                        )));
                    }
                }
                Op::Stamp(s) => {
                    unit("strength", s.strength).map_err(at)?;
                    let n = u64::from(s.columns) * u64::from(s.rows);
                    if s.columns < 2 || s.rows < 2 || s.heights.len() as u64 != n {
                        return Err(at(format!(
                            "needs at least 2 × 2 samples and columns × rows ({}) heights, got {}",
                            n,
                            s.heights.len()
                        )));
                    }
                    if s.heights.iter().any(|v| !v.is_finite())
                        || !s.centre.iter().all(|v| v.is_finite())
                        || !s.size.iter().all(|v| v.is_finite() && *v > 0.0)
                        || !s.rotation.is_finite()
                        || !s.scale.is_finite()
                        || s.height.is_some_and(|h| !h.is_finite())
                        || !(s.falloff.is_finite() && s.falloff >= 0.0)
                    {
                        return Err(at("needs finite heights, centre, rotation, scale and height, a size above 0 and a falloff of 0 or more".into()));
                    }
                }
                Op::Paint {
                    area,
                    layer,
                    strength,
                } => {
                    area.check().map_err(at)?;
                    unit("strength", *strength).map_err(at)?;
                    if *layer >= MAX_LAYERS {
                        return Err(at(format!(
                            "layer must be 0..{}, got {layer}",
                            MAX_LAYERS - 1
                        )));
                    }
                }
                Op::Hole { area } | Op::Fill { area } => area.check().map_err(at)?,
            }
        }
        Ok(())
    }

    /// Every number that changes what it does.
    pub fn feed(&self, h: &mut StableHasher) {
        let f = |h: &mut StableHasher, v: f32| h.write_u32(v.to_bits());
        self.mask.feed(h);
        h.write_u32(self.ops.len() as u32);
        for op in &self.ops {
            h.write_str(op.kind());
            match op {
                Op::Raise { area, amount } => {
                    area.feed(h);
                    f(h, *amount);
                }
                Op::Flatten {
                    area,
                    height,
                    strength,
                    side,
                } => {
                    area.feed(h);
                    h.write_u32(u32::from(height.is_some()));
                    f(h, height.unwrap_or(0.0));
                    f(h, *strength);
                    h.write_u32(*side as u32);
                }
                Op::Smooth {
                    area,
                    radius,
                    strength,
                } => {
                    area.feed(h);
                    f(h, *radius);
                    f(h, *strength);
                }
                Op::Stamp(s) => {
                    for v in s.centre.iter().chain(&s.size) {
                        h.write_u64(v.to_bits());
                    }
                    f(h, s.rotation);
                    h.write_u32(s.columns);
                    h.write_u32(s.rows);
                    s.heights.iter().for_each(|v| f(h, *v));
                    h.write_u32(u32::from(s.height.is_some()));
                    f(h, s.height.unwrap_or(0.0));
                    f(h, s.scale);
                    h.write_u32(s.blend as u32);
                    h.write_u64(s.falloff.to_bits());
                    f(h, s.strength);
                }
                Op::Paint {
                    area,
                    layer,
                    strength,
                } => {
                    area.feed(h);
                    h.write_u32(*layer);
                    f(h, *strength);
                }
                Op::Hole { area } | Op::Fill { area } => area.feed(h),
            }
        }
    }
}

/// What an edit layer changes, over one region of the lattice.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    /// Metres, one per sample.
    pub heights: Field<f32>,
    /// Paint-overlay pages of four premultiplied layer weights, one per
    /// sample (their sum is how much of the materials under them is
    /// replaced); empty: nothing painted yet.
    pub overlay: Vec<Field<[u8; 4]>>,
    /// One per cell (one fewer each way than the samples), non-zero cut
    /// out; `None`: no holes yet.
    pub holes: Option<Field<u8>>,
}

/// The samples (or cells, `cells`) along one axis whose authored position
/// lies in `[lo, hi]`: position `(first + i + half) · spacing - origin`.
fn span(
    lo: f64,
    hi: f64,
    spacing: f64,
    origin: f64,
    first: i64,
    n: usize,
    half: f64,
) -> Range<usize> {
    let at = |v: f64| (v + origin) / spacing - half - first as f64;
    let a = at(lo).ceil().max(0.0);
    let b = (at(hi).floor() + 1.0).clamp(0.0, n as f64);
    if a >= b { 0..0 } else { a as usize..b as usize }
}

/// The authored position of haloed sample `[c, r]` (`half`: of a cell's centre).
fn position(
    lattice: &Lattice,
    region: Region,
    origin: [f64; 2],
    c: usize,
    r: usize,
    half: f64,
) -> [f64; 2] {
    let [i, j] = region.index(c, r);
    [
        (i as f64 + half) * lattice.spacing[0] - origin[0],
        (j as f64 + half) * lattice.spacing[1] - origin[1],
    ]
}

/// Carries out `layer` over `surface`, its authored frame's origin at
/// `origin` in the lattice's world frame.
pub fn apply(
    lattice: &Lattice,
    origin: [f64; 2],
    layer: &EditLayer,
    surface: &mut Surface,
) -> Result<(), String> {
    layer.check()?;
    let region = surface.heights.region;
    let (cols, rows) = (region.columns(), region.rows());
    let first = region.index(0, 0);
    let [sx, sz] = lattice.spacing;
    // The mask over the samples the layer receives.
    let mask = layer.mask.over(lattice, origin, &surface.heights);
    // The samples within an authored box, and their weights.
    let samples = |b: [f64; 4]| {
        (
            span(b[0], b[2], sx, origin[0], first[0], cols, 0.0),
            span(b[1], b[3], sz, origin[1], first[1], rows, 0.0),
        )
    };
    for op in &layer.ops {
        match op {
            Op::Raise { area, amount } => {
                let (cr, rr) = samples(area.bounds());
                for r in rr {
                    for c in cr.clone() {
                        let [x, z] = position(lattice, region, origin, c, r, 0.0);
                        let w = area.weight(x, z) * mask.at(c, r);
                        if w > 0.0 {
                            surface.heights.data[r * cols + c] += amount * w;
                        }
                    }
                }
            }
            Op::Flatten {
                area,
                height,
                strength,
                side,
            } => {
                let (cr, rr) = samples(area.bounds());
                let target = match height {
                    Some(h) => *h,
                    None => {
                        let (cr, rr) = samples(area.shape.bounds());
                        let (mut sum, mut n) = (0.0f64, 0u64);
                        for r in rr {
                            for c in cr.clone() {
                                let [x, z] = position(lattice, region, origin, c, r, 0.0);
                                if area.shape.distance(x, z) <= 0.0 {
                                    sum += f64::from(surface.heights.at(c, r));
                                    n += 1;
                                }
                            }
                        }
                        if n == 0 {
                            continue;
                        }
                        (sum / n as f64) as f32
                    }
                };
                for r in rr {
                    for c in cr.clone() {
                        let [x, z] = position(lattice, region, origin, c, r, 0.0);
                        let w = area.weight(x, z) * mask.at(c, r) * strength;
                        let h = &mut surface.heights.data[r * cols + c];
                        let moves = match side {
                            Side::Both => true,
                            Side::Up => *h < target,
                            Side::Down => *h > target,
                        };
                        if w > 0.0 && moves {
                            *h = toward(*h, target, w);
                        }
                    }
                }
            }
            Op::Smooth {
                area,
                radius,
                strength,
            } => smooth(
                lattice,
                origin,
                &mask,
                area,
                *radius,
                *strength,
                &mut surface.heights,
            ),
            Op::Stamp(s) => stamp(lattice, origin, &mask, s, &mut surface.heights),
            Op::Paint {
                area,
                layer,
                strength,
            } => {
                let pages = *layer as usize / 4 + 1;
                while surface.overlay.len() < pages {
                    surface.overlay.push(Field::from_fn(region, |_, _| [0; 4]));
                }
                let (cr, rr) = samples(area.bounds());
                let all = surface.overlay.len() * 4;
                for r in rr {
                    for c in cr.clone() {
                        let [x, z] = position(lattice, region, origin, c, r, 0.0);
                        let w = area.weight(x, z) * mask.at(c, r) * strength;
                        if w <= 0.0 {
                            continue;
                        }
                        for ch in 0..all {
                            let v = &mut surface.overlay[ch / 4].data[r * cols + c][ch % 4];
                            let to = if ch == *layer as usize { 255.0 } else { 0.0 };
                            let f = f32::from(*v);
                            *v = (f + (to - f) * w).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
            Op::Hole { area } | Op::Fill { area } => {
                let cut = u8::from(matches!(op, Op::Hole { .. }));
                let cells = Region {
                    size: [region.size[0] - 1, region.size[1] - 1],
                    ..region
                };
                let holes = surface
                    .holes
                    .get_or_insert_with(|| Field::from_fn(cells, |_, _| 0));
                let (cc, rc) = (cells.columns(), cells.rows());
                let b = area.bounds();
                let cr = span(b[0], b[2], sx, origin[0], first[0], cc, 0.5);
                let rr = span(b[1], b[3], sz, origin[1], first[1], rc, 0.5);
                for r in rr {
                    for c in cr.clone() {
                        let [x, z] = position(lattice, region, origin, c, r, 0.5);
                        // The cell's mask: the least of its corners'.
                        let m = mask
                            .at(c, r)
                            .min(mask.at(c + 1, r))
                            .min(mask.at(c, r + 1))
                            .min(mask.at(c + 1, r + 1));
                        if area.weight(x, z) * m >= 0.5 {
                            holes.data[r * cc + c] = cut;
                        }
                    }
                }
            }
        }
    }
    if surface.heights.data.iter().any(|h| !h.is_finite()) {
        return Err("the edits made a height that is not finite".into());
    }
    Ok(())
}

/// The smooth op: three box passes of half `k` samples per axis over the
/// area's box and the passes' reach, clamped at the region's edge, so the
/// box's samples see the whole region's average.
fn smooth(
    lattice: &Lattice,
    origin: [f64; 2],
    mask: &Field<f32>,
    area: &Area,
    radius: f32,
    strength: f32,
    heights: &mut Field<f32>,
) {
    let region = heights.region;
    let (cols, rows) = (region.columns(), region.rows());
    let first = region.index(0, 0);
    let [sx, sz] = lattice.spacing;
    let half = |s: f64| ((f64::from(radius) / s / 3.0).round() as usize).max(1);
    let (kx, kz) = (half(sx), half(sz));
    let b = area.bounds();
    let cr = span(b[0], b[2], sx, origin[0], first[0], cols, 0.0);
    let rr = span(b[1], b[3], sz, origin[1], first[1], rows, 0.0);
    if cr.is_empty() || rr.is_empty() {
        return;
    }
    // The working box: the area's samples and three passes' reach.
    let (c0, c1) = (cr.start.saturating_sub(3 * kx), (cr.end + 3 * kx).min(cols));
    let (r0, r1) = (rr.start.saturating_sub(3 * kz), (rr.end + 3 * kz).min(rows));
    let (w, h) = (c1 - c0, r1 - r0);
    let mut v: Vec<f64> = (r0..r1)
        .flat_map(|r| (c0..c1).map(move |c| (r, c)))
        .map(|(r, c)| f64::from(heights.at(c, r)))
        .collect();
    let mut line = Vec::new();
    for _ in 0..3 {
        for r in 0..h {
            line.clear();
            line.extend_from_slice(&v[r * w..(r + 1) * w]);
            for c in 0..w {
                let lo = c.saturating_sub(kx);
                let hi = (c + kx).min(w - 1);
                // Clamped at the region's edge; the box's own edge lies
                // past the reach of every sample it writes.
                let pad_lo = kx - (c - lo);
                let pad_hi = kx - (hi - c);
                let mut s = 0.0;
                for &x in &line[lo..=hi] {
                    s += x;
                }
                s += line[lo] * pad_lo as f64 + line[hi] * pad_hi as f64;
                v[r * w + c] = s / (2 * kx + 1) as f64;
            }
        }
        for c in 0..w {
            line.clear();
            line.extend((0..h).map(|r| v[r * w + c]));
            for r in 0..h {
                let lo = r.saturating_sub(kz);
                let hi = (r + kz).min(h - 1);
                let pad_lo = kz - (r - lo);
                let pad_hi = kz - (hi - r);
                let mut s = 0.0;
                for &x in &line[lo..=hi] {
                    s += x;
                }
                s += line[lo] * pad_lo as f64 + line[hi] * pad_hi as f64;
                v[r * w + c] = s / (2 * kz + 1) as f64;
            }
        }
    }
    for r in rr {
        for c in cr.clone() {
            let [x, z] = position(lattice, region, origin, c, r, 0.0);
            let wt = area.weight(x, z) * mask.at(c, r) * strength;
            if wt > 0.0 {
                let k = r * cols + c;
                let mean = v[(r - r0) * w + (c - c0)] as f32;
                heights.data[k] = toward(heights.data[k], mean, wt);
            }
        }
    }
}

/// The stamp op (see [`Stamp`]).
fn stamp(
    lattice: &Lattice,
    origin: [f64; 2],
    mask: &Field<f32>,
    s: &Stamp,
    heights: &mut Field<f32>,
) {
    let region = heights.region;
    let (cols, rows) = (region.columns(), region.rows());
    let first = region.index(0, 0);
    let [sx, sz] = lattice.spacing;
    let (sin, cos) = og_core::math::sin_cos(s.rotation);
    let (sin, cos) = (f64::from(sin), f64::from(cos));
    let [hx, hz] = [s.size[0] * 0.5, s.size[1] * 0.5];
    // The rectangle's box, turned.
    let ex = hx * cos.abs() + hz * sin.abs();
    let ez = hx * sin.abs() + hz * cos.abs();
    let cr = span(
        s.centre[0] - ex,
        s.centre[0] + ex,
        sx,
        origin[0],
        first[0],
        cols,
        0.0,
    );
    let rr = span(
        s.centre[1] - ez,
        s.centre[1] + ez,
        sz,
        origin[1],
        first[1],
        rows,
        0.0,
    );
    // A turn of θ about +y takes +x to (cos θ, -sin θ) in x, z; its local
    // frame is the inverse turn of the offset from the centre.
    let local = |x: f64, z: f64| {
        let (dx, dz) = (x - s.centre[0], z - s.centre[1]);
        (dx * cos - dz * sin, dx * sin + dz * cos)
    };
    let inside: Vec<(usize, usize, f64, f64)> = rr
        .flat_map(|r| cr.clone().map(move |c| (c, r)))
        .filter_map(|(c, r)| {
            let [x, z] = position(lattice, region, origin, c, r, 0.0);
            let (u, v) = local(x, z);
            (u.abs() <= hx && v.abs() <= hz).then_some((c, r, u, v))
        })
        .collect();
    if inside.is_empty() {
        return;
    }
    let base = match (s.blend, s.height) {
        (Blend::Add, _) => 0.0,
        (_, Some(h)) => h,
        (_, None) => {
            let sum: f64 = inside
                .iter()
                .map(|&(c, r, ..)| f64::from(heights.at(c, r)))
                .sum();
            (sum / inside.len() as f64) as f32
        }
    };
    let (n, m) = (s.columns as usize, s.rows as usize);
    let sample = |u: f64, v: f64| {
        let gx = ((u / s.size[0] + 0.5) * (n - 1) as f64).clamp(0.0, (n - 1) as f64);
        let gz = ((v / s.size[1] + 0.5) * (m - 1) as f64).clamp(0.0, (m - 1) as f64);
        let (i, j) = (
            (gx.floor() as usize).min(n - 2),
            (gz.floor() as usize).min(m - 2),
        );
        let (tx, tz) = ((gx - i as f64) as f32, (gz - j as f64) as f32);
        let at = |i: usize, j: usize| s.heights[j * n + i];
        let a = at(i, j) + (at(i + 1, j) - at(i, j)) * tx;
        let b = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * tx;
        a + (b - a) * tz
    };
    for (c, r, u, v) in inside {
        let edge = (hx - u.abs()).min(hz - v.abs());
        let fade = if s.falloff > 0.0 {
            ease(edge / s.falloff) as f32
        } else {
            1.0
        };
        let w = fade * mask.at(c, r) * s.strength;
        if w <= 0.0 {
            continue;
        }
        let k = r * cols + c;
        let ground = heights.data[k];
        let surface = base + sample(u, v) * s.scale;
        let target = match s.blend {
            Blend::Add => ground + sample(u, v) * s.scale,
            Blend::Raise => ground.max(surface),
            Blend::Lower => ground.min(surface),
            Blend::Replace => surface,
        };
        heights.data[k] = toward(ground, target, w);
    }
}
