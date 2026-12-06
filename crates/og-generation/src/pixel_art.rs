//! Deterministic RGBA8 pixel canvas & palette helpers (migrated from
//! `scripts/pixel-art.ts` into `og-generation`).

/// Parses `#RRGGBB` or `RRGGBB` hex colour into `[r, g, b]`.
pub fn parse_hex_rgb(hex: &str) -> [u8; 3] {
    let s = hex.strip_prefix('#').unwrap_or(hex);
    if s.len() < 6 {
        return [0, 0, 0];
    }
    let byte = |off: usize| u8::from_str_radix(&s[off..off + 2], 16).unwrap_or(0);
    [byte(0), byte(2), byte(4)]
}

/// Linearly blends two RGB colours with truncated integer channels.
#[inline]
pub fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    let mix = |x: u8, y: u8| -> u8 {
        (f64::from(x) + (f64::from(y) - f64::from(x)) * t)
            .trunc()
            .clamp(0.0, 255.0) as u8
    };
    [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])]
}

/// Deterministic 2D RGBA8 pixel art canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelCanvas {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl PixelCanvas {
    /// Creates a transparent `width x height` RGBA8 canvas.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0u8; (width as usize) * (height as usize) * 4],
        }
    }

    /// Writes a pixel if `(x, y)` is inside bounds.
    pub fn put(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let off = (y as usize * self.width as usize + x as usize) * 4;
        self.rgba[off..off + 4].copy_from_slice(&rgba);
    }

    /// Reads a pixel (`[0, 0, 0, 0]` if out of bounds).
    pub fn get(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return [0, 0, 0, 0];
        }
        let off = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.rgba[off],
            self.rgba[off + 1],
            self.rgba[off + 2],
            self.rgba[off + 3],
        ]
    }

    /// Fills an axis-aligned rectangle.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgba: [u8; 4]) {
        for j in y..y + h {
            for i in x..x + w {
                self.put(i, j, rgba);
            }
        }
    }

    /// Blits `src` onto `self` at `(x, y)`.
    pub fn blit(&mut self, src: &PixelCanvas, x: i32, y: i32) {
        for j in 0..src.height as i32 {
            for i in 0..src.width as i32 {
                self.put(x + i, y + j, src.get(i, j));
            }
        }
    }

    /// Tight non-transparent bounding rectangle `[x0, y0, x1, y1]`.
    pub fn bounds(&self) -> [u32; 4] {
        let (mut x0, mut y0, mut x1, mut y1) = (self.width, self.height, 0u32, 0u32);
        for y in 0..self.height {
            for x in 0..self.width {
                if self.rgba[(y as usize * self.width as usize + x as usize) * 4 + 3] != 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        [x0, y0, x1, y1]
    }

    /// Crops the canvas to `[x0, y0, x1, y1]`.
    pub fn crop(&self, rect: [u32; 4]) -> Self {
        let [x0, y0, x1, y1] = rect;
        let w = x1.saturating_sub(x0);
        let h = y1.saturating_sub(y0);
        let mut out = Self::new(w, h);
        for y in 0..h {
            for x in 0..w {
                out.put(
                    x as i32,
                    y as i32,
                    self.get((x + x0) as i32, (y + y0) as i32),
                );
            }
        }
        out
    }

    /// Adds a 1-pixel dark 4-connected outline around opaque pixels.
    pub fn outlined(&mut self, outline_rgb: [u8; 3]) {
        let src = self.rgba.clone();
        let w = self.width as i32;
        let h = self.height as i32;
        for y in 0..h {
            for x in 0..w {
                if src[(y as usize * self.width as usize + x as usize) * 4 + 3] != 0 {
                    continue;
                }
                for [dx, dy] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0
                        && nx < w
                        && ny >= 0
                        && ny < h
                        && src[(ny as usize * self.width as usize + nx as usize) * 4 + 3] != 0
                    {
                        self.put(x, y, [outline_rgb[0], outline_rgb[1], outline_rgb[2], 255]);
                        break;
                    }
                }
            }
        }
    }

    /// Quantizes every opaque pixel to the nearest colour in `palette` (Euclidean RGB).
    pub fn quantize_palette(&mut self, palette: &[[u8; 3]]) {
        if palette.is_empty() {
            return;
        }
        for px in self.rgba.as_chunks_mut::<4>().0 {
            if px[3] == 0 {
                continue;
            }
            let mut best = palette[0];
            let mut best_d = u32::MAX;
            for &c in palette {
                let dr = px[0].abs_diff(c[0]) as u32;
                let dg = px[1].abs_diff(c[1]) as u32;
                let db = px[2].abs_diff(c[2]) as u32;
                let d = dr * dr + dg * dg + db * db;
                if d < best_d {
                    best_d = d;
                    best = c;
                }
            }
            px[0] = best[0];
            px[1] = best[1];
            px[2] = best[2];
        }
    }
}
