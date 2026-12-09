//! 2D texture conformance primitives: Oklab colour math, adaptive palettes,
//! painterly texel washes, pixel-art cleanEdge rotation, outlines, and
//! resampling.

use image::ImageEncoder;

pub mod cleanedge;
pub mod colour;
pub mod outline;
pub mod paint;
pub mod palette;
pub mod resample;

/// A cell of a texture: x, y, width, height in texels.
pub type Rect = [u32; 4];

/// An RGBA8 image as `[u8; 4]` pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub w: u32,
    pub h: u32,
    pub px: Vec<[u8; 4]>,
}

impl Rgba {
    pub fn new(w: u32, h: u32) -> Rgba {
        Rgba {
            w,
            h,
            px: vec![[0; 4]; (w * h) as usize],
        }
    }

    pub fn from_image(img: &crate::Image) -> Rgba {
        Rgba {
            w: img.width,
            h: img.height,
            px: img.rgba.as_chunks::<4>().0.to_vec(),
        }
    }

    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        self.px[(y * self.w + x) as usize]
    }

    pub fn crop(&self, r: Rect) -> Rgba {
        let mut out = Rgba::new(r[2], r[3]);
        for y in 0..r[3] {
            for x in 0..r[2] {
                out.px[(y * r[2] + x) as usize] = self.at(r[0] + x, r[1] + y);
            }
        }
        out
    }

    pub fn blit(&mut self, x0: u32, y0: u32, cell: &Rgba) {
        for y in 0..cell.h {
            for x in 0..cell.w {
                self.px[((y0 + y) * self.w + x0 + x) as usize] = cell.at(x, y);
            }
        }
    }

    /// PNG bytes (the cook decodes them as any source image).
    pub fn png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let flat: Vec<u8> = self.px.iter().flatten().copied().collect();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(&flat, self.w, self.h, image::ExtendedColorType::Rgba8)
            .expect("an in-memory PNG");
        out
    }
}
