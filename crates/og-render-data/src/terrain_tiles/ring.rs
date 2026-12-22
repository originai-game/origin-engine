//! A field's halo as the cover reads it on the GPU: the samples and cells
//! past its edges alone, after the tiles' slots in the heights buffer
//! (`cover_ground.wgsl` `ring_height`, `ring_byte`).
//!
//! First a height per sample, then per cell a byte for each control
//! channel (with [`TerrainLayout::halo_control`]) and one for its hole
//! (with [`TerrainLayout::holes`]), packed as [`pack_hole_words`] packs a
//! mask: every word is a number an f32 holds exactly. Both run over the
//! rows before the field, the ends of its own rows, then the rows after.

use super::*;

/// How many of a `nx` × `nz` grid's points lie in the `halo` around it.
fn around(nx: u32, nz: u32, halo: u32) -> u32 {
    (nx + 2 * halo) * (nz + 2 * halo) - nx * nz
}

/// The points of the halo around a `nx` × `nz` grid (from the grid's
/// first), in the order the buffer keeps them.
fn points(nx: u32, nz: u32, halo: u32) -> impl Iterator<Item = (i64, i64)> {
    let (nx, nz, h) = (i64::from(nx), i64::from(nz), i64::from(halo));
    (-h..nz + h).flat_map(move |r| {
        (-h..nx + h)
            .filter(move |c| !(0..nz).contains(&r) || !(0..nx).contains(c))
            .map(move |c| (c, r))
    })
}

impl TerrainLayout {
    /// Control channels the ring holds a cell of.
    pub fn ring_channels(&self) -> u32 {
        if self.halo_control { 4 * self.pages } else { 0 }
    }

    /// Words of the ring (0 without a halo).
    pub fn ring_words(&self) -> u32 {
        let cells = around(self.columns - 1, self.rows - 1, self.halo);
        let bytes = cells * (self.ring_channels() + u32::from(self.holes));
        around(self.columns, self.rows, self.halo) + bytes.div_ceil(HOLE_CELLS_PER_WORD)
    }
}

impl TerrainData {
    /// Its halo's words for `layout` ([`TerrainLayout::ring_words`]).
    pub fn ring(&self, layout: &TerrainLayout) -> Vec<f32> {
        let Some(halo) = &self.halo else {
            return Vec::new();
        };
        let mut out: Vec<f32> = points(self.columns, self.rows, halo.samples)
            .map(|(c, r)| self.at(c, r))
            .collect();
        let pages: Vec<TerrainControl> = match &self.control {
            Some(c) if layout.halo_control => (0..layout.pages).map(|p| c.page(p)).collect(),
            _ => Vec::new(),
        };
        let (cx, cz) = self.cells();
        let s = i64::from(halo.samples);
        let across = i64::from(cx) + 2 * s;
        let mut bytes = Vec::new();
        for (c, r) in points(cx, cz, halo.samples) {
            for page in &pages {
                bytes.extend(ControlPyramid::base(layout, page, c, r));
            }
            if layout.holes {
                let cut = |m: &Arc<[u8]>| m[((r + s) * across + c + s) as usize] != 0;
                bytes.push(if halo.holes.as_ref().is_some_and(cut) {
                    255
                } else {
                    0
                });
            }
        }
        out.extend(pack_hole_words(&bytes));
        out
    }
}
