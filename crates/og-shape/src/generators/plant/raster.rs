//! A small triangle rasteriser for the leaf-cluster atlas: triangles in a
//! tile's pixels, nearest to the viewer kept per sample, each carrying a
//! colour and a texture coordinate an optional alpha texture cuts.

/// One corner: its place in the tile's samples (x right, y down), its
/// depth (larger is nearer the viewer), colour and texture coordinate.
#[derive(Clone, Copy, Debug)]
pub(super) struct Corner {
    pub at: [f64; 2],
    pub depth: f64,
    pub color: [f64; 3],
    pub uv: [f64; 2],
}

/// A square of samples: per sample the nearest depth, colour and whether
/// anything covers it.
pub(super) struct Target {
    pub side: usize,
    pub depth: Vec<f64>,
    pub color: Vec<[f64; 3]>,
    pub covered: Vec<bool>,
}

/// An RGBA8 texture (rows from the top) a triangle's coverage is cut by:
/// alpha below half is a hole; its sRGB colour (as luminance, near white),
/// made linear as a material samples it, multiplies the corners'.
pub(super) struct Cut<'a> {
    pub side: usize,
    pub rgba: &'a [u8],
}

impl Target {
    pub fn new(side: usize) -> Self {
        Target {
            side,
            depth: vec![f64::NEG_INFINITY; side * side],
            color: vec![[0.0; 3]; side * side],
            covered: vec![false; side * side],
        }
    }

    /// Forgets what was drawn.
    pub fn clear(&mut self) {
        self.depth.fill(f64::NEG_INFINITY);
        self.covered.fill(false);
    }

    /// Draws the triangle `t`, cut by `cut` where given.
    pub fn triangle(&mut self, t: [Corner; 3], cut: Option<&Cut>) {
        let [a, b, c] = t;
        let area =
            (b.at[0] - a.at[0]) * (c.at[1] - a.at[1]) - (b.at[1] - a.at[1]) * (c.at[0] - a.at[0]);
        if area.abs() < 1e-12 {
            return;
        }
        let lo = |k: usize| a.at[k].min(b.at[k]).min(c.at[k]).floor().max(0.0) as usize;
        let hi =
            |k: usize| (a.at[k].max(b.at[k]).max(c.at[k]).ceil().max(0.0) as usize).min(self.side);
        for y in lo(1)..hi(1) {
            for x in lo(0)..hi(0) {
                let p = [x as f64 + 0.5, y as f64 + 0.5];
                let edge = |u: &Corner, v: &Corner| {
                    (v.at[0] - u.at[0]) * (p[1] - u.at[1]) - (v.at[1] - u.at[1]) * (p[0] - u.at[0])
                };
                let (w0, w1, w2) = (
                    edge(&b, &c) / area,
                    edge(&c, &a) / area,
                    edge(&a, &b) / area,
                );
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let depth = w0 * a.depth + w1 * b.depth + w2 * c.depth;
                let i = y * self.side + x;
                if depth <= self.depth[i] {
                    continue;
                }
                let mut tint = 1.0;
                if let Some(cut) = cut {
                    let u = w0 * a.uv[0] + w1 * b.uv[0] + w2 * c.uv[0];
                    let v = w0 * a.uv[1] + w1 * b.uv[1] + w2 * c.uv[1];
                    let tx = ((u.clamp(0.0, 1.0) * cut.side as f64) as usize).min(cut.side - 1);
                    let ty = ((v.clamp(0.0, 1.0) * cut.side as f64) as usize).min(cut.side - 1);
                    let texel = &cut.rgba[(ty * cut.side + tx) * 4..][..4];
                    if texel[3] < 128 {
                        continue;
                    }
                    tint = f64::from(og_core::color::srgb8_to_linear(texel[0]));
                }
                self.depth[i] = depth;
                self.covered[i] = true;
                self.color[i] = std::array::from_fn(|k| {
                    (w0 * a.color[k] + w1 * b.color[k] + w2 * c.color[k]) * tint
                });
            }
        }
    }
}
