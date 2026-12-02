//! Procedural textures and the noise they are made of: one texture
//! builder ([`texture`], [`texels`]) over any [`Texel`], one integer hash
//! ([`hash2`], [`hash01`]), value noise ([`noise2`], tiling [`tiling_noise`])
//! and its octaves ([`fbm`], [`tiling_fbm`]), and the generated images the
//! scenes share: masks ([`stripes`], [`ramp`]), effect sprites ([`smoke_texture`],
//! [`flame_sheet`], [`spark_texture`], [`beam_texture`]) and the decal sheet
//! ([`decal_sheet`]).

use og_render::{ColorSpace, Mips, RenderScene, TextureData, TextureHandle};

/// What a texture generator returns per texel: 8-bit RGBA as it is, 8-bit
/// RGB opaque, or 0..1 floats (clamped and rounded; RGB opaque).
pub trait Texel {
    fn rgba8(self) -> [u8; 4];
}

impl Texel for [u8; 4] {
    fn rgba8(self) -> [u8; 4] {
        self
    }
}

impl Texel for [u8; 3] {
    fn rgba8(self) -> [u8; 4] {
        [self[0], self[1], self[2], 255]
    }
}

impl Texel for [f32; 4] {
    fn rgba8(self) -> [u8; 4] {
        self.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

impl Texel for [f32; 3] {
    fn rgba8(self) -> [u8; 4] {
        [self[0], self[1], self[2], 1.0].rgba8()
    }
}

/// A `width` × `height` texture of `f(x, y)` over its texel indices (rows
/// top to bottom), mipmapped.
pub fn texels<T: Texel>(
    width: u32,
    height: u32,
    color_space: ColorSpace,
    f: impl Fn(u32, u32) -> T,
) -> TextureData {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            rgba.extend(f(x, y).rgba8());
        }
    }
    TextureData {
        width,
        height,
        rgba,
        color_space,
        mips: Mips::Generate,
    }
}

/// A `size`² texture of `f(u, v)` over its texel centres' uvs (0..1, v
/// down), mipmapped.
pub fn texture<T: Texel>(
    size: u32,
    color_space: ColorSpace,
    f: impl Fn(f32, f32) -> T,
) -> TextureData {
    let at = |i: u32| (i as f32 + 0.5) / size as f32;
    texels(size, size, color_space, |x, y| f(at(x), at(y)))
}

/// Hermite smoothstep of `x` from `e0` to `e1`.
pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The integer hash every placement and noise here is drawn from.
fn mix(a: u32, b: u32, seed: u32) -> u32 {
    let h = a.wrapping_mul(0x8da6_b343) ^ b.wrapping_mul(0xd816_3841) ^ seed;
    let h = (h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b);
    h ^ (h >> 16)
}

/// A lattice point (`x`, `y`) under `seed` hashed to 0..=1.
pub fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    (mix(x as u32, y as u32, seed) & 0xffff) as f32 / 65535.0
}

/// The `salt`th number of item `i`, in 0..1 (deterministic jitter,
/// colours and placements).
pub fn hash01(i: u32, salt: u32) -> f32 {
    (mix(i, salt, 0x9e37_79b9) >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise in 0..1 over the lattice `at` gives.
fn value_noise(x: f32, y: f32, at: impl Fn(i32, i32) -> f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * ux;
    let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * ux;
    top + (bottom - top) * uy
}

/// Smooth 2D value noise in 0..1, one cell a unit.
pub fn noise2(x: f32, y: f32, seed: u32) -> f32 {
    value_noise(x, y, |i, j| hash2(i, j, seed))
}

/// [`noise2`] on a lattice that wraps every `period` cells (it tiles).
pub fn tiling_noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    value_noise(x, y, |i, j| {
        hash2(i.rem_euclid(period), j.rem_euclid(period), seed)
    })
}

/// Four octaves of tiling noise over the unit square, `period` cells
/// first (0..15/16).
pub fn tiling_fbm(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let mut value = 0.0;
    let mut amp = 0.5;
    let mut p = period;
    for o in 0..4 {
        value += tiling_noise(u * p as f32, v * p as f32, p, seed + o) * amp;
        p *= 2;
        amp *= 0.5;
    }
    value
}

/// Four octaves of [`noise2`] (0..15/16).
pub fn fbm(x: f32, y: f32, seed: u32) -> f32 {
    let mut v = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for o in 0..4 {
        v += noise2(x * f, y * f, seed + o) * amp;
        f *= 2.0;
        amp *= 0.5;
    }
    v
}

/// `n` stripes along u (across v with `across`): white on, black off (a
/// mask in every channel).
pub fn stripes(size: u32, n: f32, across: bool) -> TextureData {
    texture(size, ColorSpace::Linear, |u, v| {
        let t = if across { v } else { u };
        let on = if (t * n).fract() < 0.5 { 1.0 } else { 0.0 };
        [on, on, on, 1.0]
    })
}

/// A ramp down the image (v) in every channel: 0 at the top, 1 at the bottom.
pub fn ramp(size: u32) -> TextureData {
    texture(size, ColorSpace::Linear, |_, v| [v, v, v, v])
}

/// A soft, billowing smoke puff (white, alpha-shaped).
pub fn smoke_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(64, ColorSpace::Srgb, |u, v| {
        let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
        let n = fbm(u * 4.0, v * 4.0, 7);
        let a = (1.0 - smooth(0.35, 1.0, d + (n - 0.5) * 0.5)) * (0.55 + 0.45 * n);
        let shade = (200.0 + 55.0 * n) as u8;
        [shade, shade, shade, (a.clamp(0.0, 1.0) * 255.0) as u8]
    }))
}

/// A 4x4 sheet of flame frames: a teardrop whose flicker drifts per frame.
pub fn flame_sheet(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(256, ColorSpace::Srgb, |u, v| {
        let (fu, fv) = ((u * 4.0).fract(), (v * 4.0).fract());
        let frame = (u * 4.0) as u32 + 4 * (v * 4.0) as u32;
        let t = frame as f32 / 16.0;
        let x = (fu - 0.5) * 2.0;
        let y = 1.0 - fv;
        let width = (1.0 - y).powf(0.6) * 0.75 * (1.0 - y * 0.2);
        let wobble = (fbm(fu * 3.0, fv * 3.0 - t * 4.0, 11) - 0.5) * 0.5;
        let inside = 1.0 - smooth(width * 0.6, width + 0.05, (x + wobble * y).abs());
        let a = inside * smooth(0.0, 0.15, y) * (1.0 - smooth(0.75, 1.0, y));
        let heat = (1.0 - y) * inside;
        let r = 255.0;
        let g = 90.0 + 165.0 * heat.powf(1.5);
        let b = 30.0 + 200.0 * heat.powi(4);
        [r as u8, g as u8, b as u8, (a.clamp(0.0, 1.0) * 255.0) as u8]
    }))
}

/// A bright point with a soft halo.
pub fn spark_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(32, ColorSpace::Srgb, |u, v| {
        let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
        let a = (1.0 - d).clamp(0.0, 1.0).powi(2) + (1.0 - smooth(0.0, 0.25, d)) * 0.5;
        [255, 255, 255, (a.min(1.0) * 255.0) as u8]
    }))
}

/// Energy stripes along u (beams scroll it).
pub fn beam_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(128, ColorSpace::Srgb, |u, v| {
        let core = 1.0 - smooth(0.05, 0.45, (v - 0.5).abs());
        let pulse = 0.55 + 0.45 * (u * std::f32::consts::TAU * 3.0).sin().abs();
        let n = fbm(u * 8.0, v * 2.0, 3);
        let a = core * (0.5 + 0.5 * pulse) * (0.7 + 0.3 * n);
        [255, 255, 255, (a.clamp(0.0, 1.0) * 255.0) as u8]
    }))
}

/// A 2x2 decal sheet: a scorch mark ([`DECAL_SCORCH`]), a glowing rune
/// circle ([`DECAL_RUNE`]), cracks and a paint splat.
pub fn decal_sheet(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(512, ColorSpace::Srgb, |u, v| {
        let (qu, qv) = ((u * 2.0).fract(), (v * 2.0).fract());
        let q = (u >= 0.5) as u32 + 2 * (v >= 0.5) as u32;
        let (x, y) = (qu - 0.5, qv - 0.5);
        let d = (x * x + y * y).sqrt() * 2.0;
        let n = fbm(qu * 6.0, qv * 6.0, 21 + q);
        match q {
            // Scorch: dark, ragged edge.
            0 => {
                let a = 1.0 - smooth(0.45, 0.95, d + (n - 0.5) * 0.6);
                [18, 14, 12, (a * 235.0) as u8]
            }
            // Rune circle: rings and spokes.
            1 => {
                let ring = (1.0 - smooth(0.0, 0.04, (d - 0.8).abs()))
                    .max(1.0 - smooth(0.0, 0.03, (d - 0.55).abs()));
                let ang = y.atan2(x);
                let spokes = (1.0 - smooth(0.0, 0.08, (ang * 3.0).sin().abs()))
                    * smooth(0.55, 0.6, d)
                    * (1.0 - smooth(0.75, 0.8, d));
                let a = ring.max(spokes);
                [120, 220, 255, (a * 255.0) as u8]
            }
            // Cracks: thin dark lines from a noise field's ridges.
            2 => {
                let r = (fbm(qu * 3.0, qv * 3.0, 5) - 0.5).abs();
                let a = (1.0 - smooth(0.0, 0.035, r)) * (1.0 - smooth(0.6, 1.0, d));
                [25, 22, 20, (a * 240.0) as u8]
            }
            // Paint splat.
            _ => {
                let a = 1.0 - smooth(0.5, 0.65, d + (n - 0.5) * 0.7);
                [220, 40, 60, (a * 255.0) as u8]
            }
        }
    }))
}

/// [`decal_sheet`]'s scorch mark and rune circle (uv rectangles).
pub const DECAL_SCORCH: [f32; 4] = [0.0, 0.0, 0.5, 0.5];
pub const DECAL_RUNE: [f32; 4] = [0.5, 0.0, 1.0, 0.5];
