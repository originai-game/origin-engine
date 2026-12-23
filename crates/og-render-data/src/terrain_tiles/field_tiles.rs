//! A field in memory's tiles, made where the caller likes: in the frame
//! that draws them, on a thread beside it, or a part at a time.

use super::*;
use crate::terrain_error::Decimation;
use std::sync::OnceLock;

/// A field and what its tiles are made from: made once, by whoever asks
/// first, and shared by every clone. Every way of making a tile gives the
/// same bits.
#[derive(Clone, Debug)]
pub struct FieldTiles {
    data: TerrainData,
    layout: TerrainLayout,
    parts: Arc<OnceLock<Parts>>,
    version: FieldVersion,
}

/// Which field some tiles are of: another after every edit, the same in
/// every clone.
#[derive(Clone, Debug, Default)]
pub struct FieldVersion(Arc<()>);

impl PartialEq for FieldVersion {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What a field's tiles read besides its samples.
#[derive(Clone, Debug)]
struct Parts {
    /// Its levels up to one quad ([`FieldTiles::deep`]): terrains beside it
    /// read it from as far as they see it.
    heights: HeightPyramid,
    control: Option<ControlPyramid>,
    holes: Option<HoleCounts>,
    /// The field's height errors (`terrain_error.rs`).
    errors: Arc<Decimation>,
}

/// A tile of a [`FieldTiles`] part way made ([`FieldTiles::step`]).
#[derive(Clone, Debug)]
pub struct TileBuild {
    index: u32,
    horizon: Vec<u32>,
    row: u32,
}

impl FieldTiles {
    /// Nothing is made yet.
    pub fn new(data: TerrainData, layout: TerrainLayout) -> FieldTiles {
        FieldTiles {
            data,
            layout,
            parts: Default::default(),
            version: Default::default(),
        }
    }

    pub fn version(&self) -> &FieldVersion {
        &self.version
    }

    /// `layout` with every level there is, to the one that is a quad.
    pub(super) fn deep(layout: &TerrainLayout) -> TerrainLayout {
        TerrainLayout {
            levels: 1 + ceil_log2((layout.columns - 1).max(layout.rows - 1)),
            ..*layout
        }
    }

    /// Its samples, and its coarser levels for [`Self::deep`].
    pub(super) fn ground(&self) -> (&TerrainData, &HeightPyramid) {
        (&self.data, &self.parts().heights)
    }

    pub fn layout(&self) -> &TerrainLayout {
        &self.layout
    }

    fn parts(&self) -> &Parts {
        self.parts.get_or_init(|| {
            let (d, layout) = (&self.data, &self.layout);
            let quads = (d.columns.max(d.rows) - 1).max(2);
            let levels = 32 - (quads - 1).leading_zeros();
            let at = |x, z| d.heights[(z * d.columns + x) as usize];
            Parts {
                heights: d.height_pyramid(&Self::deep(layout)),
                control: d
                    .control
                    .as_ref()
                    .and_then(|c| ControlPyramid::new(layout, c)),
                holes: d.hole_counts(),
                errors: Arc::new(Decimation::new(d.columns, d.rows, levels, &at)),
            }
        })
    }

    /// The field's height errors.
    pub fn errors(&self) -> Arc<Decimation> {
        self.parts().errors.clone()
    }

    /// Tile `index`, ready to draw.
    pub fn tile(&self, index: u32) -> TerrainTile {
        let mut build = self.begin(index);
        loop {
            if let Some(tile) = self.step(&mut build) {
                return tile;
            }
        }
    }

    /// Tile `index`, to be made by [`Self::step`]s.
    pub fn begin(&self, index: u32) -> TileBuild {
        TileBuild {
            index,
            horizon: Vec::new(),
            row: 0,
        }
    }

    /// Makes the next part of a tile: what every tile of the field reads
    /// when nothing made it yet, a row of its horizon, or, last, the tile.
    pub fn step(&self, build: &mut TileBuild) -> Option<TerrainTile> {
        if self.parts.get().is_none() {
            self.parts();
            return None;
        }
        let (d, layout, parts) = (&self.data, &self.layout, self.parts());
        let index = build.index;
        if build.row < layout.horizon_side() {
            parts.heights.horizon_row(
                layout,
                index,
                |c, r| d.at(c, r),
                build.row,
                &mut build.horizon,
            );
            build.row += 1;
            return None;
        }
        Some(TerrainTile::build(
            layout,
            index,
            d.tile_heights(layout, index, &parts.heights),
            std::mem::take(&mut build.horizon),
            parts.holes.as_ref().map(|h| h.tile_mask(layout, index)),
            parts.control.as_ref().map(|p| p.tile(layout, index)),
        ))
    }

    /// Takes `data`, this field edited inside `lo`..`hi` (the terrain's
    /// space): what was made of it is made again only there. A clone taken
    /// before keeps the field it had.
    pub fn edit(&mut self, data: TerrainData, lo: Vec2, hi: Vec2) {
        let same_holes = match (&self.data.holes, &data.holes) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.data = data;
        self.version = Default::default();
        let (d, layout) = (&self.data, &self.layout);
        // A clone still being made beside the frame is left to its field.
        let Some(parts) = Arc::make_mut(&mut self.parts).get_mut() else {
            return;
        };
        let (a, b) = layout.samples_in(lo, hi);
        parts
            .heights
            .update(&Self::deep(layout), |c, r| d.at(c, r), a, b);
        if let (Some(p), Some(c)) = (&mut parts.control, &d.control) {
            p.update(layout, c, lo, hi);
        }
        if !same_holes {
            parts.holes = d.hole_counts();
        }
        let top = Vec2::new((d.columns - 1) as f32, (d.rows - 1) as f32);
        let sample = |v: Vec2| ((v + d.size * 0.5) / d.cell()).clamp(Vec2::ZERO, top);
        let (a, b) = (sample(lo).floor(), sample(hi).ceil());
        Arc::make_mut(&mut parts.errors).update(
            &|x, z| d.heights[(z * d.columns + x) as usize],
            (a.x as u32, a.y as u32),
            (b.x as u32, b.y as u32),
        );
    }
}
