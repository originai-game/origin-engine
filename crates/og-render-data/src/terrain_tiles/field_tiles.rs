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

/// A place a field was edited in, as it was before.
#[derive(Clone, Debug, PartialEq)]
pub struct Dug {
    /// The terrain's space.
    pub lo: Vec2,
    pub hi: Vec2,
    /// The highest its ground was there.
    pub top: f32,
    /// The texels of the field's control map (`None`: not known, or of no map).
    pub control: Option<Arc<[u8]>>,
}

/// Whether both are one array, or none.
fn same(a: Option<&Arc<[u8]>>, b: Option<&Arc<[u8]>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

impl Dug {
    /// `lo`..`hi` of `data`, which is about to be edited only there.
    pub fn new(data: &TerrainData, layout: &TerrainLayout, lo: Vec2, hi: Vec2) -> Dug {
        let ((x0, z0), (x1, z1)) = layout.samples_in(lo, hi);
        let row = |z| (x0..=x1).map(move |x| data.at(x, z));
        let top = (z0..=z1).flat_map(row).fold(f32::NEG_INFINITY, f32::max);
        Dug {
            lo,
            hi,
            top,
            control: data.control.as_ref().map(|c| c.rgba.clone()),
        }
    }

    /// The place round both.
    pub fn and(self, other: Dug) -> Dug {
        Dug {
            lo: self.lo.min(other.lo),
            hi: self.hi.max(other.hi),
            top: self.top.max(other.top),
            control: (self.control).filter(|c| same(Some(c), other.control.as_ref())),
        }
    }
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

    /// The horizon of tile `index` after the edits in `dug`, from `was`, the
    /// one this field gave it before them: that of the whole tile made again,
    /// for what the edits reach of it. `None` when it is the same.
    pub fn horizon_again(&self, index: u32, was: &[u32], dug: &[Dug]) -> Option<Vec<u32>> {
        // In field cells, as high as it was or is.
        let cells = |r: &Dug| {
            let ((x0, z0), (x1, z1)) = self.layout.samples_in(r.lo, r.hi);
            Dug {
                lo: Vec2::new(x0 as f32, z0 as f32),
                hi: Vec2::new(x1 as f32, z1 as f32),
                top: r
                    .top
                    .max(Dug::new(&self.data, &self.layout, r.lo, r.hi).top),
                control: None,
            }
        };
        let dug: Vec<_> = dug.iter().map(cells).collect();
        let field = |c, r| self.data.at(c, r);
        (self.parts().heights).horizon_again(&self.layout, index, field, was, &dug)
    }

    /// [`Self::tile`], from `was`, the one this field gave before the edits
    /// in `dug`: its horizon by [`Self::horizon_again`], its control texels
    /// kept when none of them changed the map.
    pub fn tile_again(&self, index: u32, was: &TerrainTile, dug: &[Dug]) -> TerrainTile {
        let horizon = self.horizon_again(index, &was.horizon, dug);
        let map = self.data.control.as_ref().map(|c| &c.rgba);
        let kept = dug.iter().all(|d| same(d.control.as_ref(), map));
        self.tile_of(
            index,
            horizon.unwrap_or_else(|| was.horizon.to_vec()),
            was.control.clone().filter(|_| kept),
        )
    }

    /// Tile `index` with its `horizon`, and its `control` where it is known.
    fn tile_of(&self, index: u32, horizon: Vec<u32>, control: Option<Arc<[u8]>>) -> TerrainTile {
        let (d, layout, parts) = (&self.data, &self.layout, self.parts());
        TerrainTile::build(
            layout,
            index,
            d.tile_heights(layout, index, &parts.heights),
            horizon,
            parts.holes.as_ref().map(|h| h.tile_mask(layout, index)),
            control.or_else(|| {
                let texels = parts.control.as_ref()?.tile(layout, index);
                Some(TerrainTile::control_mips(layout, &texels))
            }),
        )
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
        Some(self.tile_of(index, std::mem::take(&mut build.horizon), None))
    }

    /// Takes `data`, this field edited inside `lo`..`hi` (the terrain's
    /// space): what was made of it is made again only there. A clone taken
    /// before keeps the field it had.
    pub fn edit(&mut self, data: TerrainData, lo: Vec2, hi: Vec2) {
        let same_holes = same(self.data.holes.as_ref(), data.holes.as_ref());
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
