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
/// alpha below half is a hole; its sRGB colour, made linear as a material
/// samples it, multiplies the corners'.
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
                let mut tint = [1.0; 3];
                if let Some(cut) = cut {
                    let u = w0 * a.uv[0] + w1 * b.uv[0] + w2 * c.uv[0];
                    let v = w0 * a.uv[1] + w1 * b.uv[1] + w2 * c.uv[1];
                    let tx = ((u.clamp(0.0, 1.0) * cut.side as f64) as usize).min(cut.side - 1);
                    let ty = ((v.clamp(0.0, 1.0) * cut.side as f64) as usize).min(cut.side - 1);
                    let texel = &cut.rgba[(ty * cut.side + tx) * 4..][..4];
                    if texel[3] < 128 {
                        continue;
                    }
                    tint = std::array::from_fn(|k| {
                        f64::from(og_core::color::srgb8_to_linear(texel[k]))
                    });
                }
                self.depth[i] = depth;
                self.covered[i] = true;
                self.color[i] = std::array::from_fn(|k| {
                    (w0 * a.color[k] + w1 * b.color[k] + w2 * c.color[k]) * tint[k]
                });
            }
        }
    }
}

/// A small square of samples that keeps only what is covered: a
/// [`Target`]'s `covered`, for the thousands of clusters a crown measures.
#[derive(Default)]
pub(super) struct Seen([u16; Seen::SIDE]);

impl Seen {
    pub const SIDE: usize = 16;

    pub fn count(&self) -> u32 {
        self.0.iter().map(|row| row.count_ones()).sum()
    }

    /// Covers what [`Target::triangle`] would.
    pub fn triangle(&mut self, [a, b, c]: [[f64; 2]; 3], uv: [[f64; 2]; 3], cut: Option<&Cut>) {
        // Only the samples inside its box: most triangles hold none.
        let lo = |k: usize| (a[k].min(b[k]).min(c[k]) - 0.5 - 1e-9).ceil().max(0.0) as usize;
        let hi = |k: usize| {
            let past = a[k].max(b[k]).max(c[k]) + 0.5 + 1e-9;
            (past.max(0.0) as usize).min(Self::SIDE)
        };
        let (x0, x1) = (lo(0), hi(0));
        if x0 >= x1 {
            return;
        }
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-12 {
            return;
        }
        let (y0, y1) = (lo(1), hi(1));
        for (y, row) in self.0.iter_mut().enumerate().take(y1).skip(y0) {
            for x in x0..x1 {
                if *row & (1 << x) != 0 {
                    continue;
                }
                let p = [x as f64 + 0.5, y as f64 + 0.5];
                let edge = |u: [f64; 2], v: [f64; 2]| {
                    (v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0])
                };
                let w = [edge(b, c), edge(c, a), edge(a, b)];
                if w.iter().any(|w| w * area < 0.0) {
                    continue;
                }
                if let Some(cut) = cut {
                    let [u, v] = [0, 1].map(|k| {
                        w[0] / area * uv[0][k] + w[1] / area * uv[1][k] + w[2] / area * uv[2][k]
                    });
                    let texel =
                        |v: f64| ((v.clamp(0.0, 1.0) * cut.side as f64) as usize).min(cut.side - 1);
                    if cut.rgba[(texel(v) * cut.side + texel(u)) * 4 + 3] < 128 {
                        continue;
                    }
                }
                *row |= 1 << x;
            }
        }
    }
}
