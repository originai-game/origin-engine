//! Painted 2D: the look's `Stylise` paint fields read as texel space,
//! so the stroke follows the sprite, not the screen.
//! The same steps as the frame's paint pass (stylise.wgsl `paint`), one
//! algorithm on both sides so the frame and the cook agree:
//!
//! 1. the structure tensor: Sobel derivatives of the linear colour, their
//!    outer products summed over the channels, smoothed by a Gaussian
//!    (σ [`TENSOR_SIGMA`], radius [`TENSOR_RADIUS`]); its eigenvectors give
//!    the local stroke direction and its anisotropy how coherent the
//!    structure is (Kyprianidis, Kang and Döllner, "Image and video
//!    abstraction by anisotropic Kuwahara filtering", 2009);
//! 2. the anisotropic Kuwahara filter with eight sectors and polynomial
//!    weights (Kyprianidis 2010), its ellipse stretched along the stroke
//!    and squeezed across it by the anisotropy: the port of Garrett
//!    Gunnell's (Acerola) `AnisotropicKuwahara.shader`, MIT, the notice in
//!    `third_party/acerola-postprocessing`. Coherent structure (an edge,
//!    a thin line, an eye's contour) gets a thin ellipse along itself and
//!    keeps its shape; incoherent texture (grass, noise) a round one and is
//!    painted over;
//! 3. pigment pooling at the edges of regions as a pigment density (MNPR,
//!    Montesdeoca et al. 2018: the colour raised to 1 + density), the
//!    density from the smoothed tensor's edge strength;
//! 4. brush strokes ([`Paint::strokes`], the frame's `brush`): the filter's
//!    masses read displaced along the stroke (a ragged edge where two
//!    meet) and value noise smeared along it at two scales, the stroke's
//!    load of paint and its bristles ([`STROKE_LENGTH`] and the rest, as
//!    stylise.wgsl's);
//! 5. colour bleeding from a ring two radii out, and the canvas's grain;
//! 6. the watercolour wash over the painted texels ([`Wash`], the frame's
//!    `watercolor` pass): a pigment density about 1 (Bousseau et al. 2006,
//!    C' = C(1 - (1 - C)(d - 1)) relative to the paper), weighed by the
//!    pigment load so bare paper stays clean, from the pigment settling
//!    in the paper's pits and thinning on its peaks (granulation, in the
//!    paper's own clusters, broken by a grain a few texels across) and a
//!    slow value noise (turbulence); MNPR's edge darkening in a rim at the
//!    wash's outer boundaries (the sprite's edge, and a step between two
//!    colour regions, never a seam between like colours); the dry brush
//!    leaving the paper's peaks bare in that rim and on the light-catching
//!    tones; and the texels read displaced by the paper's relief and a
//!    slow waver (wobble).
//!
//! Radii are in the texture's texels, the canvas `paintCanvasScale`
//! canvas texels per texel from each cell's corner. A transparent texel
//! stays transparent and lends no colour: where the frame reads a
//! neighbour off the shape, this reads the texel itself.

use super::colour;

/// The structure tensor's Gaussian (texels), as stylise.wgsl's.
pub const TENSOR_SIGMA: f64 = 2.0;
/// The tensor's window radius (texels), as stylise.wgsl's.
pub const TENSOR_RADIUS: i64 = 3;
/// The sector weights' sharpness (Acerola's `_Q`).
pub const SHARPNESS: f64 = 8.0;
/// How hard the sectors' variances choose (Acerola's `_Hardness`).
pub const HARDNESS: f64 = 8.0;
/// Where the polynomial sector weights cross zero (Acerola's default).
pub const ZERO_CROSSING: f64 = 0.58;

/// The smallest α (`paintAnisotropy` 1): a coherent line's ellipse is a
/// fifth of the radius across, thin enough to keep a one-pixel line; below
/// it weakly oriented noise (anisotropy about 0.3) is drawn as needles
/// too and keeps its spread instead of being painted over.
pub const ALPHA_FLOOR: f64 = 0.25;

/// The ellipse's tuning α from `paintAnisotropy` (0 to 1): none is a
/// circle (`None`), 0.5 Kyprianidis' α = 1, 1 the thinnest ellipse along
/// coherent structure ([`ALPHA_FLOOR`]).
pub fn alpha(anisotropy: f64) -> Option<f64> {
    (anisotropy > 0.0).then(|| ((1.0 - anisotropy.min(1.0)) / anisotropy).max(ALPHA_FLOOR))
}

/// Precomputed 7-tap 1D Gaussian weights (`TENSOR_RADIUS = 3`, `TENSOR_SIGMA = 2.0`),
/// plus their normalized 2D product table, computed once per process.
fn tensor_gauss() -> &'static ([f64; 7], [[f64; 7]; 7], f64) {
    static TABLE: std::sync::OnceLock<([f64; 7], [[f64; 7]; 7], f64)> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut g1 = [0.0f64; 7];
        for i in -TENSOR_RADIUS..=TENSOR_RADIUS {
            g1[(i + TENSOR_RADIUS) as usize] =
                og_core::math::double::exp(-((i * i) as f64) / (2.0 * TENSOR_SIGMA * TENSOR_SIGMA));
        }
        let mut g2 = [[0.0f64; 7]; 7];
        let mut weight = 0.0;
        for j in -TENSOR_RADIUS..=TENSOR_RADIUS {
            for i in -TENSOR_RADIUS..=TENSOR_RADIUS {
                let g = og_core::math::double::exp(
                    -((i * i + j * j) as f64) / (2.0 * TENSOR_SIGMA * TENSOR_SIGMA),
                );
                g2[(j + TENSOR_RADIUS) as usize][(i + TENSOR_RADIUS) as usize] = g;
                weight += g;
            }
        }
        (g1, g2, weight)
    })
}

/// The smoothed structure tensor (E, F, G: Sx·Sx, Sx·Sy, Sy·Sy) at a texel,
/// from `src`, which gives the linear colour at any texel.
pub fn tensor(x: i64, y: i64, src: &dyn Fn(i64, i64) -> [f64; 3]) -> [f64; 3] {
    const N: i64 = TENSOR_RADIUS + 1;
    const SIDE: usize = (2 * N + 1) as usize;
    let mut block = [[0.0f64; 3]; SIDE * SIDE];
    for j in -N..=N {
        let row = ((j + N) as usize) * SIDE;
        for i in -N..=N {
            block[row + (i + N) as usize] = src(x + i, y + j);
        }
    }
    let at = |i: i64, j: i64| block[((j + N) as usize) * SIDE + (i + N) as usize];
    let (_, g2, weight) = tensor_gauss();
    let mut sum = [0.0f64; 3];
    for j in -TENSOR_RADIUS..=TENSOR_RADIUS {
        let g_row = &g2[(j + TENSOR_RADIUS) as usize];
        for i in -TENSOR_RADIUS..=TENSOR_RADIUS {
            let g = g_row[(i + TENSOR_RADIUS) as usize];
            let (mut e, mut f, mut gg) = (0.0, 0.0, 0.0);
            for k in 0..3 {
                let c = |a: i64, b: i64| at(i + a, j + b)[k];
                let sx = ((c(1, -1) + 2.0 * c(1, 0) + c(1, 1))
                    - (c(-1, -1) + 2.0 * c(-1, 0) + c(-1, 1)))
                    / 4.0;
                let sy = ((c(-1, 1) + 2.0 * c(0, 1) + c(1, 1))
                    - (c(-1, -1) + 2.0 * c(0, -1) + c(1, -1)))
                    / 4.0;
                e += sx * sx;
                f += sx * sy;
                gg += sy * sy;
            }
            sum[0] += e * g;
            sum[1] += f * g;
            sum[2] += gg * g;
        }
    }
    sum.map(|v| v / *weight)
}

/// The tensor's stroke frame: the direction along the structure (unit),
/// its anisotropy (0 isotropic to 1 a single direction) and the edge
/// strength (√λ1, the larger eigenvalue's root).
pub fn orientation(t: [f64; 3]) -> ([f64; 2], f64, f64) {
    let [e, f, g] = t;
    let root = ((e - g) * (e - g) + 4.0 * f * f).sqrt();
    let l1 = 0.5 * (e + g + root);
    let l2 = 0.5 * (e + g - root);
    let v = [l1 - e, -f];
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    let dir = if len > 1e-12 {
        [v[0] / len, v[1] / len]
    } else {
        [0.0, 1.0]
    };
    let a = if l1 + l2 > 1e-12 {
        (l1 - l2) / (l1 + l2)
    } else {
        0.0
    };
    (dir, a, l1.max(0.0).sqrt())
}

/// The anisotropic Kuwahara filter of radius `radius` at a texel (Acerola's
/// fourth pass): `alpha` from [`alpha`] (`None`: round), `frame` from
/// [`orientation`], `tap` the linear colour of a texel that takes part
/// (`None`: left out: transparent, or across an object's edge).
pub fn kuwahara(
    radius: f64,
    alpha: Option<f64>,
    frame: ([f64; 2], f64),
    tap: &dyn Fn(i64, i64) -> Option<[f64; 3]>,
) -> Option<[f64; 3]> {
    let (dir, aniso) = frame;
    let (a, b) = match alpha {
        Some(al) => (
            radius * ((al + aniso) / al).clamp(0.1, 2.0),
            radius * (al / (al + aniso)).clamp(0.1, 2.0),
        ),
        None => (radius, radius),
    };
    // phi = -atan2(t.y, t.x): the rotation taking the stroke onto x.
    let (cos_phi, sin_phi) = (dir[0], -dir[1]);
    let max_x = (a * a * cos_phi * cos_phi + b * b * sin_phi * sin_phi).sqrt() as i64;
    let max_y = (a * a * sin_phi * sin_phi + b * b * cos_phi * cos_phi).sqrt() as i64;
    let zeta = 1.0 / radius.max(1.0);
    static ZC: std::sync::OnceLock<(f64, f64)> = std::sync::OnceLock::new();
    let &(sin_zc, cos_zc) = ZC.get_or_init(|| og_core::math::double::sin_cos(ZERO_CROSSING));
    let eta = (zeta + cos_zc) / (sin_zc * sin_zc);
    let mut m = [[0.0f64; 4]; 8];
    let mut s = [[0.0f64; 3]; 8];
    for y in -max_y..=max_y {
        for x in -max_x..=max_x {
            let (fx, fy) = (x as f64, y as f64);
            // SR (x, y): rotated by phi, scaled to the unit ellipse / 2.
            let mut v = [
                (cos_phi * fx - sin_phi * fy) * 0.5 / a,
                (sin_phi * fx + cos_phi * fy) * 0.5 / b,
            ];
            if v[0] * v[0] + v[1] * v[1] > 0.25 {
                continue;
            }
            let Some(c) = tap(x, y) else { continue };
            let c = c.map(|v| v.clamp(0.0, 1.0));
            let mut w = [0.0f64; 8];
            let mut sum = 0.0;
            for half in 0..2 {
                let vxx = zeta - eta * v[0] * v[0];
                let vyy = zeta - eta * v[1] * v[1];
                let z = [
                    (v[1] + vxx).max(0.0),
                    (-v[0] + vyy).max(0.0),
                    (-v[1] + vxx).max(0.0),
                    (v[0] + vyy).max(0.0),
                ];
                for (q, z) in z.iter().enumerate() {
                    w[q * 2 + half] = z * z;
                    sum += z * z;
                }
                let r = std::f64::consts::FRAC_1_SQRT_2;
                v = [r * (v[0] - v[1]), r * (v[0] + v[1])];
            }
            let g =
                og_core::math::double::exp(-3.125 * (v[0] * v[0] + v[1] * v[1])) / sum.max(1e-12);
            for k in 0..8 {
                let wk = w[k] * g;
                for i in 0..3 {
                    m[k][i] += c[i] * wk;
                    s[k][i] += c[i] * c[i] * wk;
                }
                m[k][3] += wk;
            }
        }
    }
    let mut out = [0.0f64; 4];
    for k in 0..8 {
        if m[k][3] <= 0.0 {
            continue;
        }
        let mean = [m[k][0] / m[k][3], m[k][1] / m[k][3], m[k][2] / m[k][3]];
        let sigma2: f64 = (0..3)
            .map(|i| (s[k][i] / m[k][3] - mean[i] * mean[i]).abs())
            .sum();
        let w =
            1.0 / (1.0 + og_core::math::double::pow(HARDNESS * 1000.0 * sigma2, 0.5 * SHARPNESS));
        for i in 0..3 {
            out[i] += mean[i] * w;
        }
        out[3] += w;
    }
    (out[3] > 0.0).then(|| [out[0], out[1], out[2]].map(|v| (v / out[3]).clamp(0.0, 1.0)))
}

/// Pigment pooling at an edge of strength `edge` (√λ1): the colour raised
/// to one plus the density, so a region's rim dries darker and keeps its
/// hue (MNPR's pigment density), 0 leaving it.
pub fn pool(c: [f64; 3], darkening: f64, edge: f64) -> [f64; 3] {
    let density = darkening * (edge * 2.0).clamp(0.0, 1.0);
    c.map(|v| og_core::math::double::pow(v.max(0.0), 1.0 + density))
}

/// The brush strokes' constants, as stylise.wgsl's `STROKE_*`: taps along
/// a streak, a body's length and width in radii, a bristle's width and
/// length in texels, the lay's turning cell in texels, its mean angle and
/// its turn in radians, and the ragged edge's reach in radii.
pub const STROKE_TAPS: i32 = 9;
pub const STROKE_LENGTH: f64 = 5.0;
pub const STROKE_SHORT: f64 = 1.75;
pub const STROKE_BODY: f64 = 0.9;
pub const STROKE_BRISTLE: f64 = 1.25;
pub const STROKE_BRISTLE_LENGTH: f64 = 10.0;
pub const STROKE_LAY_CELL: f64 = 192.0;
pub const STROKE_LAY: f64 = 0.3;
pub const STROKE_TURN: f64 = 1.0;
pub const STROKE_EDGE: f64 = 0.9;

/// The shaders' `value_noise2` (noise.wgsl): the library's value noise on
/// the lattice's layer `layer`, its z a whole cell so the fade drops out.
fn value_noise2(p: [f64; 2], layer: i32) -> f64 {
    f64::from(og_render_data::particles::value_noise3(
        glam::Vec3::new(p[0] as f32, p[1] as f32, layer as f32),
        0,
    ))
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far a texel's stroke follows structure (stylise.wgsl
/// `stroke_follow`): 0 the lay, 1 the image's.
pub fn stroke_follow(aniso: f64, edge: f64) -> f64 {
    smooth(0.3, 0.8, aniso) * smooth(0.03, 0.15, edge)
}

/// The stroke's direction at texel centre `p` (stylise.wgsl `stroke_dir`):
/// the structure's where it is coherent, the slowly turning lay elsewhere.
pub fn stroke_dir(p: [f64; 2], dir: [f64; 2], aniso: f64, edge: f64) -> [f64; 2] {
    let turn = STROKE_LAY
        + (value_noise2([p[0] / STROKE_LAY_CELL, p[1] / STROKE_LAY_CELL], 61) - 0.5) * STROKE_TURN;
    let (sin_turn, cos_turn) = og_core::math::double::sin_cos(turn);
    let lay = [cos_turn, sin_turn];
    let s = if dir[0] * lay[0] + dir[1] * lay[1] < 0.0 {
        -1.0
    } else {
        1.0
    };
    let k = stroke_follow(aniso, edge);
    let d = [0, 1].map(|i| lay[i] + (dir[i] * s - lay[i]) * k);
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if len > 1e-3 { d.map(|v| v / len) } else { lay }
}

/// Where the filter reads a texel's colour mass (stylise.wgsl
/// `stroke_edge`): the stroke's ragged edge, in whole texels.
pub fn stroke_edge(p: [f64; 2], radius: f64, strokes: f64, d: [f64; 2]) -> (i64, i64) {
    let cell = p.map(|v| v / (radius * STROKE_BODY * 2.0));
    let n = [value_noise2(cell, 64) - 0.5, value_noise2(cell, 65) - 0.5];
    let reach = radius * STROKE_EDGE * strokes * 2.0;
    let across = [-d[1], d[0]];
    let o = [0, 1].map(|i| (d[i] * n[0] + across[i] * n[1] * 0.33) * reach);
    (o[0].round() as i64, o[1].round() as i64)
}

/// Value noise of `cell` integrated along `d` over `length` about `p`
/// (stylise.wgsl `stroke_streak`).
fn stroke_streak(p: [f64; 2], d: [f64; 2], length: f64, cell: f64, layer: i32) -> f64 {
    let mut sum = 0.0;
    for i in 0..STROKE_TAPS {
        let t = (f64::from(i) / f64::from(STROKE_TAPS - 1) - 0.5) * length;
        sum += value_noise2([(p[0] + d[0] * t) / cell, (p[1] + d[1] * t) / cell], layer);
    }
    let cells = (length / cell).clamp(1.0, f64::from(STROKE_TAPS));
    (sum / f64::from(STROKE_TAPS) - 0.5) * 5.0 * cells.sqrt()
}

/// The painted colour `c` with its stroke's body and bristles (stylise.wgsl
/// `brush`): long along structure, a short dab where there is none.
pub fn brush(
    c: [f64; 3],
    p: [f64; 2],
    radius: f64,
    strokes: f64,
    d: [f64; 2],
    follow: f64,
) -> [f64; 3] {
    let length = radius * (STROKE_SHORT + (STROKE_LENGTH - STROKE_SHORT) * follow);
    let body = stroke_streak(p, d, length, radius * STROKE_BODY, 62);
    let bristle = stroke_streak(p, d, STROKE_BRISTLE_LENGTH, STROKE_BRISTLE, 63);
    let load = (body * 0.2 + bristle * 0.08).clamp(-0.45, 0.45) * strokes;
    c.map(|v| (v * (1.0 + load)).max(0.0))
}

/// Canvas texels per cell of the turbulence's noise, as stylise.wgsl's
/// `WASH_TURBULENCE_CELL`.
pub const WASH_TURBULENCE_CELL: f64 = 96.0;
/// Density per unit of that noise about 0.5 (`WASH_TURBULENCE_GAIN`).
pub const WASH_TURBULENCE_GAIN: f64 = 1.5;
/// Canvas texels per cell of the granulation's grain (`WASH_GRAIN_CELL`).
pub const WASH_GRAIN_CELL: f64 = 2.5;
/// Canvas texels per cell of a flat paper's tooth, without a canvas
/// (`WASH_TOOTH_CELL`).
pub const WASH_TOOTH_CELL: f64 = 6.0;
/// Canvas texels per cell of the waver's noise (`WASH_WOBBLE_CELL`).
pub const WASH_WOBBLE_CELL: f64 = 14.0;
/// Waver per unit of the paper's relief gradient (`WASH_RELIEF_GAIN`).
pub const WASH_RELIEF_GAIN: f64 = 4.0;
/// Texels from the texel to the colour step's nearest box
/// (`WASH_STEP_REACH`).
pub const WASH_STEP_REACH: f64 = 4.5;
/// Texels within which the shape's edge counts as near
/// (`WASH_BOUNDARY_REACH`).
pub const WASH_BOUNDARY_REACH: i64 = 2;
/// The pigment load a rim starts to pool at, and pools fully at
/// (`WASH_POOL_LOAD`).
pub const WASH_POOL_LOAD: (f64, f64) = (0.1, 0.35);
/// The most a wash is thinned (`og_render::MAX_WASH_DILUTION`).
pub const MAX_WASH_DILUTION: f64 = 0.9;

/// The watercolour wash's fields (`Stylise.watercolor*`), at their frame
/// meaning.
#[derive(Clone, Debug, PartialEq)]
pub struct Wash {
    pub edge: f64,
    pub granulation: f64,
    pub turbulence: f64,
    pub dry_brush: f64,
    pub wobble: f64,
    pub dilution: f64,
    /// The paper's colour, linear.
    pub paper: [f64; 3],
}

impl Default for Wash {
    fn default() -> Self {
        Wash {
            edge: 0.0,
            granulation: 0.0,
            turbulence: 0.0,
            dry_brush: 0.0,
            wobble: 0.0,
            dilution: 0.0,
            paper: [1.0; 3],
        }
    }
}

impl Wash {
    pub fn active(&self) -> bool {
        self.edge > 0.0
            || self.granulation > 0.0
            || self.turbulence > 0.0
            || self.dry_brush > 0.0
            || self.wobble > 0.0
            || self.dilution > 0.0
    }

    /// Whether the wash reads the paper's grain.
    pub fn reads_paper(&self) -> bool {
        self.granulation > 0.0 || self.dry_brush > 0.0 || self.wobble > 0.0
    }
}

/// A hash of an integer cell, 0 to 1 (stylise.wgsl `wash_hash`).
fn wash_hash(c: [i64; 3], seed: u32) -> f64 {
    let [x, y, z] = c.map(|v| v as i32 as u32);
    let mut h = x.wrapping_mul(0x8da6_b343)
        ^ y.wrapping_mul(0xd816_3841)
        ^ z.wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    f64::from(h & 0xff_ffff) / 16_777_215.0
}

/// Smooth value noise, 0 to 1 about 0.5, one cell per unit (stylise.wgsl
/// `wash_noise`).
fn wash_noise(p: [f64; 3], seed: u32) -> f64 {
    let i = p.map(|v| v.floor() as i64);
    let u = p.map(|v| {
        let f = v - v.floor();
        f * f * (3.0 - 2.0 * f)
    });
    (0..8)
        .map(|k| {
            let o = [k & 1, (k >> 1) & 1, k >> 2];
            let w: f64 = (0..3)
                .map(|a| if o[a] == 1 { u[a] } else { 1.0 - u[a] })
                .product();
            wash_hash([i[0] + o[0], i[1] + o[1], i[2] + o[2]], seed) * w
        })
        .sum()
}

/// The paint fields, at their frame meaning.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paint {
    pub radius: f64,
    pub anisotropy: f64,
    pub edge: f64,
    pub bleed: f64,
    /// Brush strokes, 0 to 1 (`paintStrokes`), drawn with the radius.
    pub strokes: f64,
    /// The canvas's grain (its red channel, linear) and size.
    pub canvas: Option<(Vec<f64>, u32, u32)>,
    pub canvas_strength: f64,
    pub canvas_scale: f64,
    pub wash: Wash,
}

impl Paint {
    pub fn active(&self) -> bool {
        self.radius > 0.0
            || self.bleed > 0.0
            || self.edge > 0.0
            || (self.canvas.is_some() && self.canvas_strength > 0.0)
            || self.wash.active()
    }

    pub fn describe(&self) -> String {
        let mut v = Vec::new();
        if self.radius > 0.0 {
            v.push(format!(
                "anisotropic Kuwahara radius {} texels",
                self.radius
            ));
            if self.anisotropy > 0.0 {
                v.push(format!("anisotropy {}", self.anisotropy));
            }
            if self.strokes > 0.0 {
                v.push(format!("brush strokes {}", self.strokes));
            }
        }
        if self.bleed > 0.0 {
            v.push(format!("bleed {}", self.bleed));
        }
        if self.edge > 0.0 {
            v.push(format!("pigment pooling {}", self.edge));
        }
        if self.canvas.is_some() && self.canvas_strength > 0.0 {
            v.push(format!("canvas grain {}", self.canvas_strength));
        }
        let w = &self.wash;
        for (name, value) in [
            ("wash edge darkening", w.edge),
            ("granulation", w.granulation),
            ("turbulence", w.turbulence),
            ("dry brush", w.dry_brush),
            ("wobble", w.wobble),
            ("dilution", w.dilution),
        ] {
            if value > 0.0 {
                v.push(format!("{name} {value}"));
            }
        }
        v.join(", ")
    }

    /// The watercolour wash over the painted texels `lin` (linear), the
    /// frame's `watercolor` pass in texel space: `opaque` says which texels
    /// belong to the shape, and a read off it takes the texel asked from.
    /// The shape's edge is the wash's outer boundary (the frame's object
    /// edge), the one wash seeded 0.
    fn wash(
        &self,
        lin: &[[f64; 3]],
        w: u32,
        h: u32,
        opaque: &dyn Fn(i64, i64) -> bool,
    ) -> Vec<[f64; 3]> {
        let ws = &self.wash;
        let paper = ws.paper.map(|v| v.max(1e-3));
        // The paper's relief: its height about its mean in units of twice
        // its spread, -1 in the deepest pits to 1 on the peaks (stylise.wgsl
        // `paper_relief`); flat without a canvas.
        let relief_at = self.canvas.as_ref().map(|(grain, gw, gh)| {
            let n = grain.len().max(1) as f64;
            let mean = grain.iter().sum::<f64>() / n;
            let sd = (grain.iter().map(|g| (g - mean) * (g - mean)).sum::<f64>() / n).sqrt();
            let scale = self.canvas_scale;
            move |x: f64, y: f64| {
                ((sample_repeat(grain, *gw, *gh, x * scale, y * scale) - mean)
                    / (2.0 * sd).max(1e-3))
                .clamp(-1.0, 1.0)
            }
        });
        let relief = |x: f64, y: f64| match &relief_at {
            Some(at) => at(x, y),
            // A flat paper's tooth, in the relief's units.
            None => {
                let s = self.canvas_scale / WASH_TOOTH_CELL;
                ((wash_noise([x * s, y * s, 0.0], 17) - 0.5) * 4.0).clamp(-1.0, 1.0)
            }
        };
        let texel = |x: i64, y: i64| lin[(y as u32 * w + x as u32) as usize];
        let load = |x: i64, y: i64, from: (i64, i64)| -> [f64; 3] {
            let (x, y) = if opaque(x, y) { (x, y) } else { from };
            texel(x, y)
        };
        // The painted texels at a position (bilinear, within the shape).
        let read = |sx: f64, sy: f64, from: (i64, i64)| -> [f64; 3] {
            let (sx, sy) = (sx - 0.5, sy - 0.5);
            let (x0, y0) = (sx.floor(), sy.floor());
            let (tx, ty) = (sx - x0, sy - y0);
            let (x0, y0) = (x0 as i64, y0 as i64);
            let mut c = [0.0; 3];
            for (dx, dy, wgt) in [
                (0, 0, (1.0 - tx) * (1.0 - ty)),
                (1, 0, tx * (1.0 - ty)),
                (0, 1, (1.0 - tx) * ty),
                (1, 1, tx * ty),
            ] {
                let t = load(x0 + dx, y0 + dy, from);
                for k in 0..3 {
                    c[k] += t[k] * wgt;
                }
            }
            c
        };
        // A 3 x 3 Sobel's gradient of the painted texels at (x, y).
        let sobel = |x: i64, y: i64, from: (i64, i64)| -> f64 {
            let t = |dx: i64, dy: i64| load(x + dx, y + dy, from);
            let mut s = 0.0;
            for k in 0..3 {
                let sx = (t(1, -1)[k] + 2.0 * t(1, 0)[k] + t(1, 1)[k])
                    - (t(-1, -1)[k] + 2.0 * t(-1, 0)[k] + t(-1, 1)[k]);
                let sy = (t(-1, 1)[k] + 2.0 * t(0, 1)[k] + t(1, 1)[k])
                    - (t(-1, -1)[k] + 2.0 * t(0, -1)[k] + t(1, -1)[k]);
                s += sx * sx + sy * sy;
            }
            s.sqrt() * 0.25
        };
        let smoothstep = |a: f64, b: f64, x: f64| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        // The fine edge: the gradient blurred over the texel's 3 x 3 (a
        // binomial weight), a soft band where the colour changes.
        let fine_edge = |o: (i64, i64), from: (i64, i64)| -> f64 {
            let mut g = 0.0;
            for dy in -1..=1_i64 {
                for dx in -1..=1_i64 {
                    let wgt = ((2 - dx.abs()) * (2 - dy.abs())) as f64;
                    g += sobel(o.0 + dx, o.1 + dy, from) * wgt;
                }
            }
            smoothstep(0.02, 0.22, g / 16.0)
        };
        // The colour step across the texel: the texels averaged over six
        // on one side against six on the other, along x and y, the larger;
        // a seam between like colours is none.
        let step = |sx: f64, sy: f64, from: (i64, i64)| -> f64 {
            let mut step: f64 = 0.0;
            for axis in [(1.0, 0.0), (0.0, 1.0)] {
                let (mut l, mut r) = ([0.0; 3], [0.0; 3]);
                for k in 0..3 {
                    let reach = WASH_STEP_REACH + 2.0 * k as f64;
                    let a = read(sx - axis.0 * reach, sy - axis.1 * reach, from);
                    let b = read(sx + axis.0 * reach, sy + axis.1 * reach, from);
                    for i in 0..3 {
                        l[i] += a[i];
                        r[i] += b[i];
                    }
                }
                let d: f64 = (0..3).map(|i| (l[i] - r[i]) * (l[i] - r[i])).sum();
                step = step.max(d.sqrt() / 3.0);
            }
            step
        };
        // How far the shape's edge is, 1 to WASH_BOUNDARY_REACH texels, or
        // one more when none is that near.
        let near = |o: (i64, i64)| -> f64 {
            for r in 1..=WASH_BOUNDARY_REACH {
                if !opaque(o.0 + r, o.1)
                    || !opaque(o.0 - r, o.1)
                    || !opaque(o.0, o.1 + r)
                    || !opaque(o.0, o.1 - r)
                {
                    return r as f64;
                }
            }
            (WASH_BOUNDARY_REACH + 1) as f64
        };
        let mut out = lin.to_vec();
        for y in 0..i64::from(h) {
            for x in 0..i64::from(w) {
                if !opaque(x, y) {
                    continue;
                }
                let at = (x, y);
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let q = [px * self.canvas_scale, py * self.canvas_scale, 0.0];
                let rel = relief(px, py);
                // Wobble: the texels read where the relief and the waver
                // displace them.
                let mut off = [0.0, 0.0];
                if ws.wobble > 0.0 {
                    let cell = q.map(|v| v / WASH_WOBBLE_CELL);
                    let wave = [
                        wash_noise(cell, 7) * 2.0 - 1.0,
                        wash_noise(cell, 11) * 2.0 - 1.0,
                    ];
                    let slope = [
                        (relief(px + 1.0, py) - relief(px - 1.0, py)) * 0.5,
                        (relief(px, py + 1.0) - relief(px, py - 1.0)) * 0.5,
                    ];
                    for a in 0..2 {
                        off[a] = ws.wobble
                            * (wave[a] * 2.0 + slope[a] * WASH_RELIEF_GAIN).clamp(-1.0, 1.0);
                    }
                }
                let (sx, sy) = (px + off[0], py + off[1]);
                let o = (sx.floor() as i64, sy.floor() as i64);
                let c = read(sx, sy, at);
                // The pigment's transmittance over the paper, thinned by
                // the dilution (a layer 1 - dilution as dense), and its
                // load.
                let thin = 1.0 - ws.dilution.clamp(0.0, MAX_WASH_DILUTION);
                let t = [0, 1, 2]
                    .map(|k| og_core::math::double::pow((c[k] / paper[k]).clamp(0.0, 1.0), thin));
                let pig = 1.0 - t[0].min(t[1]).min(t[2]);
                // The wash's edge, where pigment pools and the dry brush
                // skips: the fine edge where the colour steps, and the
                // shape's edge within two texels.
                let mut edge = 0.0;
                if ws.edge > 0.0 || ws.dry_brush > 0.0 {
                    let gate = smoothstep(0.08, 0.2, step(sx, sy, at));
                    edge = (fine_edge(o, at) * gate).max((1.5 - near(o) * 0.5).clamp(0.0, 1.0));
                }
                // The pigment density: granulation (the pigment settling in
                // the paper's pits, broken by the grain) and turbulence,
                // each weighed by the pigment load.
                let mut d = 1.0;
                let grain = wash_noise(q.map(|v| v / WASH_GRAIN_CELL), 13);
                if ws.granulation > 0.0 {
                    let settle = ((grain - 0.5) * 0.8 - rel * 2.0).clamp(-1.0, 1.0);
                    d += ws.granulation * smoothstep(0.1, 0.6, pig) * settle;
                }
                if ws.turbulence > 0.0 {
                    let n = wash_noise(q.map(|v| v / WASH_TURBULENCE_CELL), 3) * 0.6
                        + wash_noise(q.map(|v| v / (WASH_TURBULENCE_CELL * 0.5)), 5) * 0.4;
                    d += ws.turbulence
                        * smoothstep(0.05, 0.4, pig)
                        * ((n - 0.5) * WASH_TURBULENCE_GAIN).clamp(-1.0, 1.0);
                }
                let mut t2 = t.map(|t| (t * (1.0 - (1.0 - t) * (d - 1.0))).clamp(0.0, 1.0));
                // Dry brush: the paper's peaks (its relief past half a
                // spread, broken by the grain) left bare at the wash's
                // edge and on the light-catching tones.
                if ws.dry_brush > 0.0 {
                    let tooth = smoothstep(0.3, 0.9, rel + (grain - 0.5) * 0.4);
                    let luma = 0.2126 * t2[0] + 0.7152 * t2[1] + 0.0722 * t2[2];
                    let light = smoothstep(0.65, 0.95, luma);
                    let k = ws.dry_brush * (light * 0.7).max(edge) * tooth;
                    t2 = t2.map(|v| v + (1.0 - v) * k);
                }
                let mut c = [0, 1, 2].map(|k| t2[k] * paper[k]);
                if ws.edge > 0.0 && edge > 0.0 {
                    // Pigment pools where there is pigment: the rim's
                    // side on the paper or a pale wash stays clean.
                    let pool = edge * smoothstep(WASH_POOL_LOAD.0, WASH_POOL_LOAD.1, pig);
                    c = c.map(|v| og_core::math::double::pow(v.max(0.0), 1.0 + ws.edge * pool));
                }
                out[(y as u32 * w + x as u32) as usize] = c;
            }
        }
        out
    }

    /// Paints one `w` x `h` cell of RGBA texels in place.
    pub fn apply(&self, px: &mut [[u8; 4]], w: u32, h: u32) {
        let lin: Vec<[f64; 3]> = px
            .iter()
            .map(|p| {
                [
                    colour::to_linear(p[0]),
                    colour::to_linear(p[1]),
                    colour::to_linear(p[2]),
                ]
            })
            .collect();
        let opaque = |x: i64, y: i64| -> bool {
            x >= 0
                && y >= 0
                && x < i64::from(w)
                && y < i64::from(h)
                && px[(y as u32 * w + x as u32) as usize][3] > 0
        };
        let texel = |x: i64, y: i64| lin[(y as u32 * w + x as u32) as usize];
        // `load`: the texel, or the one asked from where the shape is not.
        let load = |x: i64, y: i64, from: (i64, i64)| -> [f64; 3] {
            let (x, y) = if opaque(x, y) { (x, y) } else { from };
            texel(x, y)
        };
        let alpha = alpha(self.anisotropy);
        let needs_tensor = self.radius > 0.0 || self.edge > 0.0;
        // Precompute interior Sobel structure tensors once (for pixels whose
        // 9x9 neighborhood is 100% opaque, `load(a, b, at)` equals `texel(a, b)`
        // identically, avoiding 49 redundant 3x3 Sobel passes per pixel).
        let (interior_sobel, interior_mask) = if needs_tensor && w >= 9 && h >= 9 {
            let wu = w as usize;
            let hu = h as usize;
            let mut sobel_buf = vec![[0.0f64; 3]; wu * hu];
            for y in 1..hu - 1 {
                for x in 1..wu - 1 {
                    let mut e = 0.0;
                    let mut f = 0.0;
                    let mut gg = 0.0;
                    for k in [0usize, 1, 2] {
                        let c = |ox: usize, oy: usize| lin[oy * wu + ox][k];
                        let sx = ((c(x + 1, y - 1) + 2.0 * c(x + 1, y) + c(x + 1, y + 1))
                            - (c(x - 1, y - 1) + 2.0 * c(x - 1, y) + c(x - 1, y + 1)))
                            / 4.0;
                        let sy = ((c(x - 1, y + 1) + 2.0 * c(x, y + 1) + c(x + 1, y + 1))
                            - (c(x - 1, y - 1) + 2.0 * c(x, y - 1) + c(x + 1, y - 1)))
                            / 4.0;
                        e += sx * sx;
                        f += sx * sy;
                        gg += sy * sy;
                    }
                    sobel_buf[y * wu + x] = [e, f, gg];
                }
            }
            // Integral sum of transparent pixels so any 9x9 window's full
            // opacity is checked in O(1).
            let mut transp_sat = vec![0u32; (wu + 1) * (hu + 1)];
            for y in 0..hu {
                let mut row_sum = 0u32;
                for x in 0..wu {
                    if px[y * wu + x][3] == 0 {
                        row_sum += 1;
                    }
                    transp_sat[(y + 1) * (wu + 1) + (x + 1)] =
                        transp_sat[y * (wu + 1) + (x + 1)] + row_sum;
                }
            }
            (sobel_buf, transp_sat)
        } else {
            (Vec::new(), Vec::new())
        };
        let (_, g2, g_weight) = tensor_gauss();
        let mut out = lin.clone();
        for y in 0..i64::from(h) {
            for x in 0..i64::from(w) {
                if !opaque(x, y) {
                    continue;
                }
                let at = (x, y);
                let src = |a: i64, b: i64| load(a, b, at);
                let mut c = texel(x, y);
                let (dir, aniso, edge) = if needs_tensor {
                    let t = if !interior_sobel.is_empty()
                        && x >= 4
                        && y >= 4
                        && x + 4 < i64::from(w)
                        && y + 4 < i64::from(h)
                    {
                        let wu = w as usize;
                        let sw = wu + 1;
                        let x0 = (x - 4) as usize;
                        let y0 = (y - 4) as usize;
                        let x1 = (x + 5) as usize;
                        let y1 = (y + 5) as usize;
                        let transp = interior_mask[y1 * sw + x1] + interior_mask[y0 * sw + x0]
                            - interior_mask[y0 * sw + x1]
                            - interior_mask[y1 * sw + x0];
                        if transp == 0 {
                            let mut sum = [0.0f64; 3];
                            for j in -TENSOR_RADIUS..=TENSOR_RADIUS {
                                let g_row = &g2[(j + TENSOR_RADIUS) as usize];
                                let row_base = (y + j) as usize * wu;
                                for i in -TENSOR_RADIUS..=TENSOR_RADIUS {
                                    let g = g_row[(i + TENSOR_RADIUS) as usize];
                                    let s = interior_sobel[row_base + (x + i) as usize];
                                    sum[0] += s[0] * g;
                                    sum[1] += s[1] * g;
                                    sum[2] += s[2] * g;
                                }
                            }
                            sum.map(|v| v / *g_weight)
                        } else {
                            tensor(x, y, &src)
                        }
                    } else {
                        tensor(x, y, &src)
                    };
                    orientation(t)
                } else {
                    ([0.0, 1.0], 0.0, 0.0)
                };
                if self.radius > 0.0 {
                    let strokes = self.strokes.clamp(0.0, 1.0);
                    let p = [x as f64 + 0.5, y as f64 + 0.5];
                    let d = stroke_dir(p, dir, aniso, edge);
                    // A ragged stroke reads its mass from beside the texel.
                    let (sx, sy) = if strokes > 0.0 {
                        let (ox, oy) = stroke_edge(p, self.radius, strokes, d);
                        (x + ox, y + oy)
                    } else {
                        (x, y)
                    };
                    let tap = |dx: i64, dy: i64| {
                        opaque(sx + dx, sy + dy).then(|| texel(sx + dx, sy + dy))
                    };
                    if let Some(k) = kuwahara(self.radius, alpha, (dir, aniso), &tap) {
                        c = k;
                    }
                    if strokes > 0.0 {
                        c = brush(c, p, self.radius, strokes, d, stroke_follow(aniso, edge));
                    }
                }
                if self.bleed > 0.0 {
                    let d = self.radius.max(1.0) as i64 * 2;
                    let ring = [src(x + d, y), src(x - d, y), src(x, y + d), src(x, y - d)];
                    for k in [0usize, 1, 2] {
                        let around = ring.iter().map(|r| r[k]).sum::<f64>() * 0.25;
                        c[k] += (around - c[k]) * self.bleed * 0.5;
                    }
                }
                if self.edge > 0.0 {
                    c = pool(c, self.edge, edge);
                }
                if let Some((grain, gw, gh)) = &self.canvas
                    && self.canvas_strength > 0.0
                {
                    let g = sample_repeat(
                        grain,
                        *gw,
                        *gh,
                        (x as f64 + 0.5) * self.canvas_scale,
                        (y as f64 + 0.5) * self.canvas_scale,
                    );
                    let k = 1.0 + (g * 0.5 + 0.5 - 1.0) * self.canvas_strength;
                    c = c.map(|v| v * k);
                }
                out[(y as u32 * w + x as u32) as usize] = c;
            }
        }
        if self.wash.active() {
            out = self.wash(&out, w, h, &opaque);
        }
        for (p, c) in px.iter_mut().zip(out) {
            if p[3] > 0 {
                p[0] = colour::to_srgb8(c[0]);
                p[1] = colour::to_srgb8(c[1]);
                p[2] = colour::to_srgb8(c[2]);
            }
        }
    }
}

/// A bilinear, repeating sample of a grain texture at texel coordinates.
fn sample_repeat(g: &[f64], w: u32, h: u32, x: f64, y: f64) -> f64 {
    let (fx, fy) = (x - 0.5, y - 0.5);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let at = |x: f64, y: f64| {
        let xi = (x as i64).rem_euclid(i64::from(w)) as u32;
        let yi = (y as i64).rem_euclid(i64::from(h)) as u32;
        g[(yi * w + xi) as usize]
    };
    let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1.0, y0) * tx;
    let bottom = at(x0, y0 + 1.0) * (1.0 - tx) + at(x0 + 1.0, y0 + 1.0) * tx;
    top * (1.0 - ty) + bottom * ty
}
