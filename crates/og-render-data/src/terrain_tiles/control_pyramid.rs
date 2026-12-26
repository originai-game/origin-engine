//! A terrain's control map resampled for its tiles.

use super::*;

/// A terrain's control map resampled for its tiles: level 0 at
/// `control` texels per tile (bilinear between the map's texel centres),
/// each level after it halved (2 × 2 means, rounded); one such pyramid per
/// page of four channels.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlPyramid {
    pages: Vec<Vec<ControlLevel>>,
}

/// One level of a page: its tiles' `width` × `height` texels, and `border`
/// more on every side, read from the map's halo where it has one.
#[derive(Clone, Debug, PartialEq)]
struct ControlLevel {
    width: i64,
    height: i64,
    border: i64,
    rgba: Vec<u8>,
}

impl ControlLevel {
    /// Level `k` of `layout`, blank. Every level keeps the one texel past
    /// its tiles that they are drawn with, and each needs two finer ones.
    fn new(layout: &TerrainLayout, k: u32) -> ControlLevel {
        let (tx, tz) = layout.tiles(k);
        let (width, height) = (
            i64::from(layout.control * tx),
            i64::from(layout.control * tz),
        );
        let border = 1i64 << (layout.levels - 1 - k);
        ControlLevel {
            width,
            height,
            border,
            rgba: vec![0; ((width + 2 * border) * (height + 2 * border) * 4) as usize],
        }
    }

    /// Where texel (`x`, `y`) starts, clamped to the border's last.
    fn at(&self, x: i64, y: i64) -> usize {
        let b = self.border;
        let x = x.clamp(-b, self.width + b - 1) + b;
        let y = y.clamp(-b, self.height + b - 1) + b;
        ((y * (self.width + 2 * b) + x) * 4) as usize
    }

    fn texel(&self, x: i64, y: i64) -> &[u8] {
        let at = self.at(x, y);
        &self.rgba[at..at + 4]
    }

    /// Writes the texels `x0..=x1` × `y0..=y1`, held to the level, from `f`.
    fn fill(&mut self, x: (i64, i64), y: (i64, i64), f: impl Fn(i64, i64) -> [u8; 4]) {
        let b = self.border;
        for j in y.0.max(-b)..=y.1.min(self.height + b - 1) {
            for i in x.0.max(-b)..=x.1.min(self.width + b - 1) {
                let at = self.at(i, j);
                self.rgba[at..at + 4].copy_from_slice(&f(i, j));
            }
        }
    }

    /// The next coarser level's texel (`i`, `j`): the mean of the 2 × 2 of
    /// this one under it, rounded.
    fn mean(&self, i: i64, j: i64) -> [u8; 4] {
        std::array::from_fn(|ch| {
            let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .iter()
                .map(|(x, y)| u32::from(self.texel(2 * i + x, 2 * j + y)[ch]))
                .sum();
            ((sum + 2) / 4) as u8
        })
    }
}

impl ControlPyramid {
    /// `None` for a layout without a control map.
    pub fn new(layout: &TerrainLayout, map: &TerrainControl) -> Option<ControlPyramid> {
        if layout.control == 0 {
            return None;
        }
        let blank = (0..layout.levels).map(|k| ControlLevel::new(layout, k));
        let mut pyramid = ControlPyramid {
            pages: vec![blank.collect(); map.stored() as usize],
        };
        pyramid.fill(
            layout,
            map,
            (i64::MIN / 4, i64::MAX / 4),
            (i64::MIN / 4, i64::MAX / 4),
        );
        Some(pyramid)
    }

    /// Resamples level 0's texels `x.0..=x.1` × `y.0..=y.1` from `map` and
    /// what they reach on every level after it.
    fn fill(&mut self, layout: &TerrainLayout, map: &TerrainControl, x: (i64, i64), y: (i64, i64)) {
        for (p, levels) in self.pages.iter_mut().enumerate() {
            let map = map.page(p as u32);
            levels[0].fill(x, y, |i, j| Self::base(layout, &map, i, j));
            let (mut x, mut y) = (x, y);
            for k in 1..levels.len() {
                let (done, rest) = levels.split_at_mut(k);
                let (finer, level) = (&done[k - 1], &mut rest[0]);
                // The texels past the finer level's last read its last.
                let up = |r: (i64, i64), last: i64| {
                    let to = if r.1 >= last { i64::MAX / 4 } else { r.1 >> 1 };
                    (r.0.min(last) >> 1, to)
                };
                x = up(x, finer.width + finer.border - 1);
                y = up(y, finer.height + finer.border - 1);
                level.fill(x, y, |i, j| finer.mean(i, j));
            }
        }
    }

    /// Level 0's texel (`i`, `j`) of one page's map: bilinear between the
    /// map's texel centres.
    pub(super) fn base(layout: &TerrainLayout, map: &TerrainControl, i: i64, j: i64) -> [u8; 4] {
        let quads = Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
        let texel = |x: i64, y: i64, k: usize| {
            let x = x.clamp(0, map.width as i64 - 1) as usize;
            let y = y.clamp(0, map.height as i64 - 1) as usize;
            map.rgba[(y * map.width as usize + x) * 4 + k] as f32
        };
        // The texel's centre in field cells, then in the map's texels.
        let s = (Vec2::new(i as f32, j as f32) + 0.5) * layout.tile as f32 / layout.control as f32;
        let (per, first) = map.placed(layout.columns, layout.rows, layout.halo);
        // Past the edges, the halo's texels or the last.
        let s = match map.per_sample(layout.columns, layout.rows, layout.halo) {
            Some(_) => s,
            None => s.clamp(Vec2::ZERO, quads),
        };
        let t = s * per + first;
        let f0 = t.floor();
        let f = t - f0;
        let (x0, y0) = (f0.x as i64, f0.y as i64);
        std::array::from_fn(|k| {
            let a = texel(x0, y0, k) + (texel(x0 + 1, y0, k) - texel(x0, y0, k)) * f.x;
            let b = texel(x0, y0 + 1, k) + (texel(x0 + 1, y0 + 1, k) - texel(x0, y0 + 1, k)) * f.x;
            (a + (b - a) * f.y).round().clamp(0.0, 255.0) as u8
        })
    }

    /// Resamples what an edit of `map` (the edited map) inside `lo`..`hi`
    /// (the terrain's space) reaches on every level: the pyramid is then
    /// [`ControlPyramid::new`]'s of the edited map.
    pub fn update(&mut self, layout: &TerrainLayout, map: &TerrainControl, lo: Vec2, hi: Vec2) {
        // The edit in cells, widened by the two map texels a bilinear read
        // spans, then in level 0's texels (each `tile / control` cells).
        let (texels, _) = map.placed(layout.columns, layout.rows, layout.halo);
        let to = |p: Vec2| (p + layout.size * 0.5) / layout.cell();
        let per = layout.tile as f32 / layout.control as f32;
        let a = ((to(lo) - 2.0 / texels) / per - 0.5).floor() - 1.0;
        let b = ((to(hi) + 2.0 / texels) / per - 0.5).ceil() + 1.0;
        self.fill(
            layout,
            map,
            (a.x as i64, b.x as i64),
            (a.y as i64, b.y as i64),
        );
    }

    /// The `(control + 2)²` texels of a tile (its texels and a border of
    /// one: its neighbours', or past the terrain's edge its halo's, else
    /// its last), page after page.
    pub fn tile(&self, layout: &TerrainLayout, index: u32) -> Vec<u8> {
        let (k, tx, tz) = layout.locate(index).unwrap_or((0, 0, 0));
        let c = layout.control as i64;
        let side = layout.control_side() as usize;
        let mut out = Vec::with_capacity(side * side * 4 * self.pages.len());
        for page in &self.pages {
            for j in -1..=c {
                for i in -1..=c {
                    let texel = page[k as usize].texel(tx as i64 * c + i, tz as i64 * c + j);
                    out.extend_from_slice(texel);
                }
            }
        }
        out
    }
}
