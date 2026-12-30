//! A material's own maps under what a shape paints: read where each texel
//! lies, at their real size, from the sides of a box that its normal leans
//! on, each side's share turning into the next's round a bend.

use super::{Program, spread};
use crate::cook::formats::texture::{self, Image};
use glam::{Mat3, Vec2, Vec3};
use og_core::color::{linear_to_srgb8, srgb8_to_linear};

/// A `Layer`'s numbers: colour, roughness, metalness, normal, occlusion.
pub(super) const LAYER: usize = 9;
/// How far apart `texture_at` is asked for the way it turns, in metres.
const TURN: f32 = 1e-4;

/// A part's material as `paint` finds it.
pub(crate) struct Under {
    pub color: Option<Image>,
    pub normal: Option<Image>,
    pub normal_scale: f32,
    /// Roughness in green and metalness in blue, each times its factor.
    pub finish: Option<Image>,
    pub occlusion: Option<Image>,
    pub roughness: f32,
    pub metalness: f32,
    /// Times the colour; white for the material the part draws with, whose
    /// own colour the renderer multiplies in.
    pub tint: Vec3,
    /// Repeats a metre.
    pub repeat: Vec2,
    /// Whether the colour's alpha counts.
    pub alpha: bool,
}

/// Where a texel reads the maps, and the way there from the object's axes.
#[derive(Clone, Copy)]
pub(super) struct Read {
    at: Vec3,
    turn: Mat3,
}

impl Under {
    /// The material `m` of a model's JSON, its maps read by the place their
    /// textures have among `images`.
    pub(crate) fn of(
        m: Option<&serde_json::Value>,
        images: &[String],
        repeat: Vec2,
        read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, String> {
        let none = serde_json::Value::Null;
        let m = m.unwrap_or(&none);
        let pbr = &m["pbrMetallicRoughness"];
        let map = |t: &serde_json::Value| -> Result<Option<Image>, String> {
            let Some(i) = t["index"].as_u64() else {
                return Ok(None);
            };
            let file = &images[i as usize];
            let image = texture::decode(&read(file)?).map_err(|e| format!("{file}: {e}"))?;
            Ok(Some(image))
        };
        let number = |v: &serde_json::Value, unset: f64| v.as_f64().unwrap_or(unset) as f32;
        let out = Self {
            tint: Vec3::ONE,
            color: map(&pbr["baseColorTexture"])?,
            normal: map(&m["normalTexture"])?,
            normal_scale: number(&m["normalTexture"]["scale"], 1.0),
            finish: map(&pbr["metallicRoughnessTexture"])?,
            occlusion: map(&m["occlusionTexture"])?,
            roughness: number(&pbr["roughnessFactor"], 1.0),
            metalness: number(&pbr["metallicFactor"], 0.0),
            repeat,
            alpha: !m["alphaMode"].is_null(),
        };
        if out.mapped() && number(&m["extras"]["ogVariation"]["stochastic"], 0.0) > 0.0 {
            return Err("`stochastic` breaks up a repeat as it is drawn, and `texels` makes maps that do not repeat: leave one out".into());
        }
        Ok(out)
    }

    pub(super) fn mapped(&self) -> bool {
        [&self.color, &self.normal, &self.finish, &self.occlusion]
            .iter()
            .any(|m| m.is_some())
    }

    /// Its maps no finer than texels `texel` metres apart can show.
    pub(super) fn shrunk(&self, texel: f64) -> Self {
        let fit = |image: &Option<Image>, srgb: bool| {
            image.as_ref().map(|image| {
                let mut image = image.clone();
                while image.width % 2 == 0
                    && image.height % 2 == 0
                    && texel
                        * f64::from(self.repeat.x * image.width as f32)
                            .min(f64::from(self.repeat.y * image.height as f32))
                        > 1.5
                {
                    image = halved(&image, srgb);
                }
                image
            })
        };
        Self {
            color: fit(&self.color, true),
            normal: fit(&self.normal, false),
            finish: fit(&self.finish, false),
            occlusion: fit(&self.occlusion, false),
            ..*self
        }
    }

    /// The layer at a texel of normal `n` on a face that looks to `flat`,
    /// and its colour's alpha.
    pub(super) fn at(&self, read: &Read, n: Vec3, flat: Vec3) -> ([f32; LAYER], f32) {
        let lean = (read.turn * flat).normalize_or(flat).abs();
        // To the eighth, by products: `powf` is the host's own.
        let share = lean / lean.max_element();
        let share = share * share;
        let share = share * share;
        let share = share * share;
        let share = share / share.element_sum();
        let (mut color, mut finish) = (Vec3::ZERO, Vec3::ZERO);
        let (mut normal, mut alpha) = (Vec3::ZERO, 0.0);
        let q = read.at;
        // As `box_uv` lays them: which way the image runs, and which way up.
        for (axis, uv, along, up) in [
            (0, Vec2::new(q.z, -q.y), Vec3::Z, Vec3::Y),
            (1, Vec2::new(q.x, -q.z), Vec3::X, Vec3::Z),
            (2, Vec2::new(q.x, -q.y), Vec3::X, Vec3::Y),
        ] {
            let s = share[axis];
            if s < 1e-3 {
                continue;
            }
            let uv = uv * self.repeat;
            let read_of = |image: &Option<Image>, srgb| {
                image
                    .as_ref()
                    .map_or([1.0; 4], |image| sample(image, uv, srgb))
            };
            let [r, g, b, a] = read_of(&self.color, true);
            color += s * Vec3::new(r, g, b) * self.tint;
            alpha += s * a;
            let [_, rough, metal, _] = read_of(&self.finish, false);
            let [open, ..] = read_of(&self.occlusion, false);
            finish += s * Vec3::new(rough, metal, open);
            normal += s * match &self.normal {
                None => n,
                Some(image) => {
                    let [x, y, z, _] = sample(image, uv, false).map(|v| v * 2.0 - 1.0);
                    let on = |way: Vec3| {
                        let way = read.turn.transpose() * way;
                        (way - n * n.dot(way)).normalize_or_zero()
                    };
                    let k = self.normal_scale;
                    (on(along) * (x * k) + on(up) * (y * k) + n * z.max(0.02)).normalize_or(n)
                }
            };
        }
        let normal = normal.normalize_or(n);
        let layer = [
            color.x,
            color.y,
            color.z,
            (finish.x * self.roughness).clamp(0.0, 1.0),
            (finish.y * self.metalness).clamp(0.0, 1.0),
            normal.x,
            normal.y,
            normal.z,
            finish.z,
        ];
        (layer, if self.alpha { alpha } else { 1.0 })
    }
}

/// Where each place reads the maps: itself, or where `texture_at` sends it.
pub(super) fn reads(texture: Option<&Program>, place: &[Vec3]) -> Result<Vec<Read>, String> {
    let Some(f) = texture else {
        return Ok((place.iter())
            .map(|&at| Read {
                at,
                turn: Mat3::IDENTITY,
            })
            .collect());
    };
    const ASKED: [Vec3; 7] = [
        Vec3::ZERO,
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ];
    let asked = |k: usize| place[k / 7] + ASKED[k % 7] * TURN;
    let at = spread::<3, 3>(f, place.len() * 7, |k| asked(k).to_array())
        .map_err(|e| format!("`texture_at`: {e}"))?;
    if let Some(k) = at.iter().position(|p| p.iter().any(|x| !x.is_finite())) {
        return Err(format!("`texture_at` is not a number at {}", asked(k)));
    }
    Ok((at.as_chunks::<7>().0.iter())
        .map(|p| {
            let p = p.map(Vec3::from);
            // Of the two sides, the one not in another piece's texture.
            let way = |a: usize| {
                let (on, back) = (p[a] - p[0], p[0] - p[a + 1]);
                let near = on.length_squared() <= back.length_squared();
                (if near { on } else { back }) / TURN
            };
            Read {
                at: p[0],
                turn: Mat3::from_cols(way(1), way(3), way(5)),
            }
        })
        .collect())
}

/// `image` at `uv`, repeated, between its four nearest texels.
fn sample(image: &Image, uv: Vec2, srgb: bool) -> [f32; 4] {
    let size = Vec2::new(image.width as f32, image.height as f32);
    let at = (uv - uv.floor()) * size - 0.5;
    let (low, part) = (at.floor(), at - at.floor());
    let wrap = |x: f32, n: u32| (x as i64).rem_euclid(i64::from(n)) as usize;
    let xs = [wrap(low.x, image.width), wrap(low.x + 1.0, image.width)];
    let ys = [wrap(low.y, image.height), wrap(low.y + 1.0, image.height)];
    let mut out = [0.0; 4];
    for (y, wy) in ys.into_iter().zip([1.0 - part.y, part.y]) {
        for (x, wx) in xs.into_iter().zip([1.0 - part.x, part.x]) {
            let texel = &image.rgba[(y * image.width as usize + x) * 4..][..4];
            for (a, (to, &v)) in out.iter_mut().zip(texel).enumerate() {
                *to += wx * wy * value(v, srgb && a < 3);
            }
        }
    }
    out
}

fn value(v: u8, srgb: bool) -> f32 {
    if srgb {
        srgb8_to_linear(v)
    } else {
        f32::from(v) / 255.0
    }
}

/// `image` at half its size, each texel the mean of four.
fn halved(image: &Image, srgb: bool) -> Image {
    let (w, h) = (image.width as usize / 2, image.height as usize / 2);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            for a in 0..4 {
                let srgb = srgb && a < 3;
                let of = |dx, dy| {
                    let k = ((y * 2 + dy) * w * 2 + x * 2 + dx) * 4 + a;
                    value(image.rgba[k], srgb)
                };
                let mean = (of(0, 0) + of(1, 0) + of(0, 1) + of(1, 1)) / 4.0;
                rgba.push(if srgb {
                    linear_to_srgb8(mean)
                } else {
                    (mean * 255.0).round() as u8
                });
            }
        }
    }
    Image {
        width: w as u32,
        height: h as u32,
        rgba,
    }
}
