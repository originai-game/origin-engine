use super::*;

/// The tiles handed over for a terrain, by index.
pub(crate) type Handed = og_core::IdMap<u32, Arc<TerrainTile>>;

/// Where a terrain's tiles come from: a whole field in memory, or tiles
/// handed over one by one (streaming).
#[derive(Clone, Debug)]
pub(crate) enum TerrainSource {
    /// The field, its height range (measured once, when it was set), its
    /// tiles, or why it cannot be drawn (checked once, when the field was
    /// set, since every frame asks for its layout: [`Self::layout`]), and
    /// those handed over (`None`: the renderer makes what it draws).
    Data(
        TerrainData,
        (f32, f32),
        Result<Box<FieldTiles>, String>,
        Option<Handed>,
    ),
    Stream {
        layout: TerrainLayout,
        range: (f32, f32),
        tiles: Handed,
    },
}

impl TerrainSource {
    /// A field in memory, its range measured.
    pub(crate) fn data(d: TerrainData) -> TerrainSource {
        let range = d.range();
        let tiles = field_layout(&d).map(|layout| Box::new(FieldTiles::new(d.clone(), layout)));
        TerrainSource::Data(d, range, tiles, None)
    }

    /// Takes `d`, a field of the same shape as this one's edited inside
    /// `lo`..`hi` (the terrain's space): what was made of the old one stays
    /// but there.
    pub(crate) fn edit(&mut self, d: TerrainData, lo: Vec2, hi: Vec2) {
        // A decoded stream may use a different grid from the default field.
        // Changing it invalidates every resident tile and its cover on a brush stroke.
        let whole = self
            .layout()
            .or_else(|_| field_layout(&d))
            .and_then(|layout| d.check().map(|_| layout));
        let range = d.range();
        let (tiles, mut handed) = match self {
            TerrainSource::Data(_, _, tiles, handed) => {
                if let (Ok(t), Ok(_)) = (&mut *tiles, &whole) {
                    t.edit(d.clone(), lo, hi);
                } else {
                    *tiles = whole.map(|layout| Box::new(FieldTiles::new(d.clone(), layout)));
                }
                (tiles.clone(), handed.take())
            }
            TerrainSource::Stream { tiles, .. } => (
                whole.map(|layout| Box::new(FieldTiles::new(d.clone(), layout))),
                Some(std::mem::take(tiles)),
            ),
        };
        if let (Some(handed), Ok(t)) = (&mut handed, &tiles) {
            crate::terrain_tiles::edited_tiles(t.layout(), lo, hi, |i| {
                handed.remove(&i);
            });
        }
        *self = TerrainSource::Data(d, range, tiles, handed);
    }

    /// The tiles handed over (`None`: the renderer makes them).
    pub(crate) fn handed(&self) -> Option<&Handed> {
        match self {
            TerrainSource::Data(.., handed) => handed.as_ref(),
            TerrainSource::Stream { tiles, .. } => Some(tiles),
        }
    }

    /// Its height errors' blocks for `layout` (`terrain_error.rs`): a
    /// field's, built the first time; a streamed terrain's, its tiles'
    /// (each tile's, at its own level; a finer one where it has come).
    pub(crate) fn error_blocks(
        &self,
        layout: &TerrainLayout,
    ) -> Vec<crate::terrain_error::ErrorBlock> {
        use crate::terrain_error::{Decimation, ERROR_BLOCK, ErrorBlock};
        let cell = layout.cell();
        let half = layout.size * 0.5;
        let metres = |x: u32, z: u32| Vec2::new(x as f32, z as f32) * cell - half;
        match self {
            TerrainSource::Data(_, _, Ok(field), _) => field
                .errors()
                .blocks()
                .map(|(lo, hi, step, error)| ErrorBlock {
                    lo: metres(lo.0, lo.1),
                    hi: metres(hi.0, hi.1),
                    step,
                    error,
                })
                .collect(),
            TerrainSource::Data(..) => Vec::new(),
            TerrainSource::Stream { tiles, .. } => {
                let t = layout.tile;
                let mut out = Vec::new();
                for (&index, tile) in tiles.iter() {
                    let Some((k, tx, tz)) = layout.locate(index) else {
                        continue;
                    };
                    let step = layout.step(k);
                    let fine = |g: u32, n: u32| (g as u64 * step as u64).min(n as u64 - 1) as u32;
                    let errors = tile.errors(layout, index);
                    let mut at = 0usize;
                    for (j, b) in Decimation::tile_shape(t) {
                        let span = ERROR_BLOCK << j;
                        for bz in 0..b {
                            for bx in 0..b {
                                let error = errors[at];
                                at += 1;
                                let (x0, z0) = (tx * t + bx * span, tz * t + bz * span);
                                let (x1, z1) =
                                    ((x0 + span).min((tx + 1) * t), (z0 + span).min((tz + 1) * t));
                                out.push(ErrorBlock {
                                    lo: metres(fine(x0, layout.columns), fine(z0, layout.rows)),
                                    hi: metres(fine(x1, layout.columns), fine(z1, layout.rows)),
                                    step: k + j,
                                    error,
                                });
                            }
                        }
                    }
                }
                out
            }
        }
    }

    /// The tile size a field in memory is drawn with: [`TERRAIN_TILE`], or
    /// larger for a field too big for the tile table.
    pub(crate) fn layout(&self) -> Result<TerrainLayout, String> {
        match self {
            TerrainSource::Stream { layout, .. } => Ok(*layout),
            TerrainSource::Data(_, _, tiles, _) => {
                tiles.as_ref().map(|t| *t.layout()).map_err(String::clone)
            }
        }
    }

    pub(crate) fn range(&self) -> (f32, f32) {
        match self {
            TerrainSource::Stream { range, .. } => *range,
            TerrainSource::Data(_, range, ..) => *range,
        }
    }
}

/// A field's layout ([`TerrainSource::layout`]), after [`TerrainData::check`].
fn field_layout(d: &TerrainData) -> Result<TerrainLayout, String> {
    d.check()?;
    let mut tile = TERRAIN_TILE;
    loop {
        match d.layout(tile) {
            Ok(l) => return Ok(l),
            Err(e) if tile >= 1024 => return Err(e),
            Err(_) => tile *= 2,
        }
    }
}
