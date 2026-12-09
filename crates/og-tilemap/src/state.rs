//! A placed map's current cells: terrain resolution, deterministic edits,
//! snapshots, collision rectangles and draw chunks.

use crate::map::{
    FLIP_DIAGONAL, FLIP_X, FLIP_Y, Orientation, TILE_MASK, TilemapAsset, cell_center,
};
use crate::tileset::{Collision, Terrain, Tileset};
use glam::Vec2;
use og_core::{Error, ErrorKind, Result};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

mod outline_grid;
mod outlines;
pub use outline_grid::polygon_outline;
pub use outlines::{
    MapOutline, cell_blocked, cell_polygons, chunk_cell_polygons, chunk_outline, chunk_polygons,
};

/// Chunks are this many cells square.
pub const CHUNK: u32 = 16;

struct LayerState {
    /// As set: tile layers' cell encoding, terrain layers 0/1.
    cells: Vec<u32>,
    /// What is drawn: (tile id + 1) | flips, 0 empty.
    resolved: Vec<u32>,
    terrain: Option<Terrain>,
    /// Sparse diff of cells whose current value differs from `asset.layers[li].cells`,
    /// kept sorted by cell index so `MapState::encode` is `O(|edits|)`.
    edits: BTreeMap<u32, u32>,
    /// The generation of the layer's and each chunk's drawn tiles
    /// ([`MapState::chunk_version`]).
    version: u64,
    chunk_versions: Vec<u64>,
}

/// A generation no drawn tiles had before: process-wide, so no two
/// changes, in any states, share one.
fn generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The current cells of a placed map. Equal edit sequences from the same
/// asset give equal states and equal [`MapState::encode`] bytes.
pub struct MapState {
    asset: TilemapAsset,
    tilesets: Vec<Arc<Tileset>>,
    layers: Vec<LayerState>,
    chunks_x: u32,
}

impl PartialEq for MapState {
    /// Equal cells (versions are not state).
    fn eq(&self, other: &MapState) -> bool {
        self.asset == other.asset
            && self.layers.len() == other.layers.len()
            && self
                .layers
                .iter()
                .zip(&other.layers)
                .all(|(a, b)| a.cells == b.cells)
    }
}

impl std::fmt::Debug for MapState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MapState")
            .field("width", &self.asset.width)
            .field("height", &self.asset.height)
            .field("layers", &self.layers.len())
            .finish()
    }
}

fn invalid(msg: impl Into<String>) -> Error {
    Error::new(ErrorKind::Invalid, msg)
}

/// One tile to draw: its bottom-left corner and size in map-local world
/// units, and its atlas region (flips applied).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileQuad {
    pub min: Vec2,
    pub size: Vec2,
    pub uv: [f32; 4],
    /// Whether the tile's UVs are diagonally transposed (Tiled `FLIP_DIAGONAL`).
    pub diagonal: bool,
}

/// An animated tile of a chunk: which quad, its frames' regions and durations.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimatedQuad {
    pub quad: u32,
    pub frames: Arc<[[f32; 4]]>,
    pub durations: Arc<[f32]>,
    pub total_duration: f32,
}

/// The tiles of one chunk.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChunkQuads {
    pub quads: Vec<TileQuad>,
    pub animated: Vec<AnimatedQuad>,
}

/// The frame shown at `time_seconds` of a looping animation with precomputed `total` duration.
#[inline]
pub fn animated_frame_with_total(durations: &[f32], total: f32, time_seconds: f32) -> usize {
    if durations.is_empty() || total <= 0.0 {
        return 0;
    }
    let mut t = time_seconds.rem_euclid(total);
    for (i, &d) in durations.iter().enumerate() {
        if t < d {
            return i;
        }
        t -= d;
    }
    durations.len() - 1
}

/// The frame shown at `time_seconds` of a looping animation.
pub fn animated_frame(durations: &[f32], time_seconds: f32) -> usize {
    let total: f32 = durations.iter().sum();
    animated_frame_with_total(durations, total, time_seconds)
}

impl MapState {
    /// The map as authored, terrain layers resolved. `tilesets` are the
    /// loaded tilesets in the order of `asset.tilesets` (an embedded one is
    /// passed as itself).
    pub fn new(asset: &TilemapAsset, tilesets: &[Arc<Tileset>]) -> Result<MapState> {
        asset.validate()?;
        if tilesets.len() != asset.tilesets.len() {
            return Err(invalid(format!(
                "the map has {} tileset(s), {} were given",
                asset.tilesets.len(),
                tilesets.len()
            )));
        }
        let chunks_x = asset.width.div_ceil(CHUNK);
        let chunks = (chunks_x * asset.height.div_ceil(CHUNK)) as usize;
        let mut layers = Vec::with_capacity(asset.layers.len());
        for l in &asset.layers {
            let ts = &tilesets[l.tileset as usize];
            let terrain = match &l.terrain {
                None => {
                    if let Some(c) = l.cells.iter().find(|&&c| c & TILE_MASK > ts.count()) {
                        return Err(invalid(format!(
                            "layer '{}' uses tile {}, its tileset has {}",
                            l.name,
                            (c & TILE_MASK) - 1,
                            ts.count()
                        )));
                    }
                    None
                }
                Some(name) => Some(
                    ts.terrains
                        .iter()
                        .find(|t| &t.name == name)
                        .cloned()
                        .ok_or_else(|| {
                            invalid(format!(
                                "layer '{}' names terrain '{name}', which its tileset ({}) does not declare",
                                l.name, ts.texture
                            ))
                        })?,
                ),
            };
            layers.push(LayerState {
                cells: l.cells.clone(),
                resolved: l.cells.clone(),
                terrain,
                edits: BTreeMap::new(),
                version: 0,
                chunk_versions: vec![0; chunks],
            });
        }
        let mut s = MapState {
            asset: asset.clone(),
            tilesets: tilesets.to_vec(),
            layers,
            chunks_x,
        };
        for i in 0..s.layers.len() {
            if s.layers[i].terrain.is_some() {
                for y in 0..asset.height {
                    for x in 0..asset.width {
                        s.resolve(i, x, y);
                    }
                }
                // The asset's tiles: generation 0, whatever resolving bumped.
                s.layers[i].version = 0;
                s.layers[i].chunk_versions.fill(0);
            }
        }
        Ok(s)
    }

    /// This state on `asset`, a [`TilemapAsset::resized`] copy of its own
    /// moved by (dx, dy): every cell as set (edits included) moves with the
    /// asset's, terrain layers re-tile, and every chunk takes a new
    /// generation, so whatever was drawn from it is redrawn.
    pub fn resize(&self, asset: &TilemapAsset, dx: i32, dy: i32) -> Result<MapState> {
        if asset.layers.len() != self.layers.len() {
            return Err(invalid("a resized map keeps its layers"));
        }
        let mut s = MapState::new(asset, &self.tilesets)?;
        let (ow, oh, nw, nh) = (
            self.asset.width as i64,
            self.asset.height as i64,
            asset.width as i64,
            asset.height as i64,
        );
        for ((l, old), asset_layer) in s.layers.iter_mut().zip(&self.layers).zip(&asset.layers) {
            l.cells.fill(0);
            for y in 0..oh {
                let ny = y + dy as i64;
                if !(0..nh).contains(&ny) {
                    continue;
                }
                for x in 0..ow {
                    let nx = x + dx as i64;
                    if (0..nw).contains(&nx) {
                        l.cells[(ny * nw + nx) as usize] = old.cells[(y * ow + x) as usize];
                    }
                }
            }
            l.edits.clear();
            for (i, (&c, &o)) in l.cells.iter().zip(&asset_layer.cells).enumerate() {
                if c != o {
                    l.edits.insert(i as u32, c);
                }
            }
            if l.terrain.is_none() {
                l.resolved.clone_from(&l.cells);
            }
        }
        for i in 0..s.layers.len() {
            if s.layers[i].terrain.is_some() {
                s.layers[i].resolved.fill(0);
                for y in 0..asset.height {
                    for x in 0..asset.width {
                        s.resolve(i, x, y);
                    }
                }
            }
            let g = generation();
            s.layers[i].version = g;
            s.layers[i].chunk_versions.fill(g);
        }
        Ok(s)
    }

    /// The asset this state started from.
    pub fn asset(&self) -> &TilemapAsset {
        &self.asset
    }

    /// The tileset of layer `layer`.
    pub fn tileset(&self, layer: usize) -> Option<&Arc<Tileset>> {
        let l = self.asset.layers.get(layer)?;
        self.tilesets.get(l.tileset as usize)
    }

    fn index(&self, x: u32, y: u32) -> Option<usize> {
        (x < self.asset.width && y < self.asset.height).then(|| (y * self.asset.width + x) as usize)
    }

    fn filled(&self, layer: usize, x: i64, y: i64, edge: bool) -> bool {
        if x < 0 || y < 0 || x >= self.asset.width as i64 || y >= self.asset.height as i64 {
            return edge;
        }
        self.layers[layer].cells[(y as u32 * self.asset.width + x as u32) as usize] != 0
    }

    /// Re-resolves one terrain cell; bumps its chunk when it changed.
    fn resolve(&mut self, layer: usize, x: u32, y: u32) {
        let Some(i) = self.index(x, y) else { return };
        let Some(t) = &self.layers[layer].terrain else {
            return;
        };
        let edge = t.edge_filled;
        let value = if self.layers[layer].cells[i] == 0 {
            0
        } else {
            let (x, y) = (x as i64, y as i64);
            let f = |dx: i64, dy: i64| self.filled(layer, x + dx, y + dy, edge);
            // N, NE, E, SE, S, SW, W, NW with y down.
            let n = [
                f(0, -1),
                f(1, -1),
                f(1, 0),
                f(1, 1),
                f(0, 1),
                f(-1, 1),
                f(-1, 0),
                f(-1, -1),
            ];
            t.resolve(n) + 1
        };
        if self.layers[layer].resolved[i] != value {
            self.layers[layer].resolved[i] = value;
            self.bump(layer, x, y);
        }
    }

    fn bump(&mut self, layer: usize, x: u32, y: u32) {
        let c = ((y / CHUNK) * self.chunks_x + x / CHUNK) as usize;
        let l = &mut self.layers[layer];
        let g = generation();
        l.chunk_versions[c] = g;
        l.version = g;
    }

    /// The tile id at (x, y), -1 when empty: a terrain layer's tile as
    /// auto-tiling resolved it from the neighbours. -1 outside the map or
    /// for an unknown layer.
    pub fn get(&self, layer: usize, x: u32, y: u32) -> i32 {
        let (Some(l), Some(i)) = (self.layers.get(layer), self.index(x, y)) else {
            return -1;
        };
        (l.resolved[i] & TILE_MASK) as i32 - 1
    }

    /// The tile drawn at (x, y) with its flips (terrain layers resolved).
    pub fn tile(&self, layer: usize, x: u32, y: u32) -> Option<(u32, bool, bool)> {
        let c = self.layers.get(layer)?.resolved[self.index(x, y)?];
        (c & TILE_MASK != 0).then(|| ((c & TILE_MASK) - 1, c & FLIP_X != 0, c & FLIP_Y != 0))
    }

    /// Sets a cell. Tile layers: a tile id, or -1 to empty it. Terrain
    /// layers: 1 fills, 0 clears, and the 3×3 neighbourhood is re-resolved.
    pub fn set(&mut self, layer: usize, x: u32, y: u32, value: i32) -> Result<()> {
        let name = self
            .asset
            .layers
            .get(layer)
            .map(|l| l.name.clone())
            .ok_or_else(|| invalid(format!("layer {layer}: the map has {}", self.layers.len())))?;
        let i = self.index(x, y).ok_or_else(|| {
            invalid(format!(
                "cell ({x}, {y}) is outside the {}×{} map",
                self.asset.width, self.asset.height
            ))
        })?;
        if self.layers[layer].terrain.is_some() {
            let v = match value {
                0 => 0,
                1 => 1,
                _ => {
                    return Err(invalid(format!(
                        "layer '{name}' is a terrain layer: set 1 to fill or 0 to clear, not {value}"
                    )));
                }
            };
            if self.layers[layer].cells[i] == v {
                return Ok(());
            }
            self.layers[layer].cells[i] = v;
            if v == self.asset.layers[layer].cells[i] {
                self.layers[layer].edits.remove(&(i as u32));
            } else {
                self.layers[layer].edits.insert(i as u32, v);
            }
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx >= 0 && ny >= 0 {
                        self.resolve(layer, nx as u32, ny as u32);
                    }
                }
            }
            return Ok(());
        }
        let count = self.tilesets[self.asset.layers[layer].tileset as usize].count();
        let v = if value < 0 {
            0
        } else if (value as u32) < count {
            value as u32 + 1
        } else {
            return Err(invalid(format!(
                "tile {value} is not in layer '{name}''s tileset ({count} tiles)"
            )));
        };
        if self.layers[layer].cells[i] != v {
            self.layers[layer].cells[i] = v;
            if v == self.asset.layers[layer].cells[i] {
                self.layers[layer].edits.remove(&(i as u32));
            } else {
                self.layers[layer].edits.insert(i as u32, v);
            }
            self.layers[layer].resolved[i] = v;
            self.bump(layer, x, y);
        }
        Ok(())
    }

    /// Writes a row-major block of `width`-wide cells at (x, y), as `set` on
    /// each but checking every value before writing any and re-tiling a
    /// terrain layer once, over the block and its border. Cells past the
    /// map's edge are skipped.
    pub fn fill(&mut self, layer: usize, x: u32, y: u32, width: u32, values: &[i32]) -> Result<()> {
        let name = self
            .asset
            .layers
            .get(layer)
            .map(|l| l.name.clone())
            .ok_or_else(|| invalid(format!("layer {layer}: the map has {}", self.layers.len())))?;
        if width == 0 || !values.len().is_multiple_of(width as usize) {
            return Err(invalid(format!(
                "a fill of {} cells is not whole rows of width {width}",
                values.len()
            )));
        }
        let terrain = self.layers[layer].terrain.is_some();
        let count = self.tilesets[self.asset.layers[layer].tileset as usize].count();
        let mut stored = Vec::with_capacity(values.len());
        for &value in values {
            stored.push(if terrain {
                match value {
                    0 | 1 => value as u32,
                    _ => {
                        return Err(invalid(format!(
                            "layer '{name}' is a terrain layer: fill with 1 or 0, not {value}"
                        )));
                    }
                }
            } else if value < 0 {
                0
            } else if (value as u32) < count {
                value as u32 + 1
            } else {
                return Err(invalid(format!(
                    "tile {value} is not in layer '{name}''s tileset ({count} tiles)"
                )));
            });
        }
        let rows = (values.len() / width as usize) as u32;
        for (k, &v) in stored.iter().enumerate() {
            let (cx, cy) = (
                x as u64 + (k as u64 % width as u64),
                y as u64 + (k as u64 / width as u64),
            );
            if cx >= self.asset.width as u64 || cy >= self.asset.height as u64 {
                continue;
            }
            let (cx, cy) = (cx as u32, cy as u32);
            let i = (cy * self.asset.width + cx) as usize;
            if self.layers[layer].cells[i] == v {
                continue;
            }
            self.layers[layer].cells[i] = v;
            if v == self.asset.layers[layer].cells[i] {
                self.layers[layer].edits.remove(&(i as u32));
            } else {
                self.layers[layer].edits.insert(i as u32, v);
            }
            if !terrain {
                self.layers[layer].resolved[i] = v;
                self.bump(layer, cx, cy);
            }
        }
        if terrain && rows > 0 {
            let x1 = (x as u64 + width as u64).min(self.asset.width as u64) as u32;
            let y1 = (y as u64 + rows as u64).min(self.asset.height as u64) as u32;
            for cy in y.saturating_sub(1)..=y1.min(self.asset.height.saturating_sub(1)) {
                for cx in x.saturating_sub(1)..=x1.min(self.asset.width.saturating_sub(1)) {
                    self.resolve(layer, cx, cy);
                }
            }
        }
        Ok(())
    }

    /// The generation of layer `layer`'s drawn tiles: 0 as the asset
    /// draws them; each change (an edit, a resize, a restored edit) takes
    /// one no drawn tiles had before, so equal generations of one asset's
    /// layer draw equal tiles.
    pub fn layer_version(&self, layer: usize) -> u64 {
        self.layers.get(layer).map_or(0, |l| l.version)
    }

    /// The generation of chunk (cx, cy) of `layer`'s drawn tiles, as
    /// [`MapState::layer_version`]'s: it changes only when a cell of the
    /// chunk draws differently.
    pub fn chunk_version(&self, layer: usize, cx: u32, cy: u32) -> u64 {
        if cx >= self.chunks_x {
            return 0;
        }
        self.layers
            .get(layer)
            .and_then(|l| l.chunk_versions.get((cy * self.chunks_x + cx) as usize))
            .copied()
            .unwrap_or(0)
    }

    /// The chunk grid's size.
    pub fn chunks(&self) -> (u32, u32) {
        (self.chunks_x, self.asset.height.div_ceil(CHUNK))
    }

    /// The cells that differ from the asset's, little-endian: width,
    /// height, layer count, edit count, then (layer, index, value) in order.
    pub fn encode(&self, out: &mut Vec<u8>) {
        let count: usize = self.layers.iter().map(|l| l.edits.len()).sum();
        out.reserve(16 + count * 12);
        for v in [
            self.asset.width,
            self.asset.height,
            self.layers.len() as u32,
            count as u32,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for (li, l) in self.layers.iter().enumerate() {
            let l_bytes = (li as u32).to_le_bytes();
            for (&i, &v) in &l.edits {
                out.extend_from_slice(&l_bytes);
                out.extend_from_slice(&i.to_le_bytes());
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }

    /// The state [`MapState::encode`] wrote, over the same asset and tilesets.
    pub fn decode(
        asset: &TilemapAsset,
        tilesets: &[Arc<Tileset>],
        bytes: &[u8],
    ) -> Result<MapState> {
        let bad = |m: &str| Error::new(ErrorKind::Parse, format!("tilemap state: {m}"));
        let word = |i: usize| -> Result<u32> {
            bytes
                .get(i * 4..i * 4 + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .ok_or_else(|| bad("cut short"))
        };
        let mut s = MapState::new(asset, tilesets)?;
        if word(0)? != asset.width
            || word(1)? != asset.height
            || word(2)? as usize != s.layers.len()
        {
            return Err(bad("it was saved for a map of another size or layer count"));
        }
        let n = word(3)? as usize;
        if bytes.len() != 16 + n * 12 {
            return Err(bad("its length does not match its edit count"));
        }
        let cells = (asset.width * asset.height) as usize;
        for k in 0..n {
            let (l, i, v) = (
                word(4 + k * 3)? as usize,
                word(5 + k * 3)? as usize,
                word(6 + k * 3)?,
            );
            if l >= s.layers.len() || i >= cells {
                return Err(bad("an edit is outside the map"));
            }
            s.layers[l].cells[i] = v;
            if v == asset.layers[l].cells[i] {
                s.layers[l].edits.remove(&(i as u32));
            } else {
                s.layers[l].edits.insert(i as u32, v);
            }
            if s.layers[l].terrain.is_none() && s.layers[l].resolved[i] != v {
                s.layers[l].resolved[i] = v;
                s.bump(l, i as u32 % asset.width, i as u32 / asset.width);
            }
        }
        for li in 0..s.layers.len() {
            if s.layers[li].terrain.is_some() {
                for y in 0..asset.height {
                    for x in 0..asset.width {
                        s.resolve(li, x, y);
                    }
                }
            }
        }
        Ok(s)
    }
}

fn flipped(mut uv: [f32; 4], fx: bool, fy: bool) -> [f32; 4] {
    if fx {
        uv.swap(0, 2);
    }
    if fy {
        uv.swap(1, 3);
    }
    uv
}

/// The quads of chunk (cx, cy) of `layer` (map-local, without the layer's
/// offset or parallax, which the drawer adds), with flips applied to the
/// regions and the animated tiles' frames.
// A guarded entry into the engine's `tilemap` module (wasm-modules.json).
#[inline(never)]
pub fn chunk_quads(
    state: &MapState,
    layer: usize,
    cx: u32,
    cy: u32,
    texture_w: u32,
    texture_h: u32,
) -> ChunkQuads {
    let mut out = ChunkQuads::default();
    let Some(ts) = state.tileset(layer).cloned() else {
        return out;
    };
    let size = state.asset.tile_size();
    // Off the orthogonal grid a tile's image is drawn at its own size (a
    // taller one stands up from its cell), centred on the cell and resting
    // on its bottom.
    let ortho = state.asset.orientation == Orientation::Orthogonal;
    let px = state.asset.unit / state.asset.tile_width_px.max(1) as f32;
    let image = Vec2::new(ts.tile_width as f32, ts.tile_height as f32) * px;
    type Frames = (Arc<[[f32; 4]]>, Arc<[f32]>);
    let mut anims: BTreeMap<(u32, bool, bool, bool), Frames> = BTreeMap::new();
    let (w, h) = (state.asset.width, state.asset.height);
    for y in cy * CHUNK..((cy + 1) * CHUNK).min(h) {
        for x in cx * CHUNK..((cx + 1) * CHUNK).min(w) {
            let Some((t, fx, fy)) = state.tile(layer, x, y) else {
                continue;
            };
            let diagonal = state.layers[layer].resolved[(y * w + x) as usize] & FLIP_DIAGONAL != 0;
            let (ux, uy) = if diagonal { (fy, fx) } else { (fx, fy) };
            let index = out.quads.len() as u32;
            out.quads.push(TileQuad {
                min: if ortho {
                    Vec2::new(x as f32 * size.x, -((y + 1) as f32) * size.y)
                } else {
                    let c = cell_center(&state.asset, x, y);
                    Vec2::new(c.x - image.x * 0.5, c.y - size.y * 0.5)
                },
                size: if ortho { size } else { image },
                uv: flipped(ts.uv(t, texture_w, texture_h), ux, uy),
                diagonal,
            });
            if let Some(a) = ts.tiles.get(&t).and_then(|d| d.anim.as_ref()) {
                let (frames, durations) = anims
                    .entry((t, fx, fy, diagonal))
                    .or_insert_with(|| {
                        (
                            a.frames
                                .iter()
                                .map(|&f| flipped(ts.uv(f, texture_w, texture_h), ux, uy))
                                .collect(),
                            a.durations.iter().copied().collect(),
                        )
                    })
                    .clone();
                let total_duration = durations.iter().sum();
                out.animated.push(AnimatedQuad {
                    quad: index,
                    frames,
                    durations,
                    total_duration,
                });
            }
        }
    }
    out
}

/// The chunks of `layer` a map-local world rectangle (y up) touches, row by
/// row from the top. Supports all five map orientations (orthogonal,
/// isometric, staggered, pointy-top hex and flat-top hex) and tall tilesets.
pub fn chunks_in(
    state: &MapState,
    layer: usize,
    view_min: Vec2,
    view_max: Vec2,
) -> impl Iterator<Item = (u32, u32)> + use<> {
    let mut out = Vec::new();
    if layer >= state.layers.len()
        || !view_min.is_finite()
        || !view_max.is_finite()
        || view_min.x > view_max.x
        || view_min.y > view_max.y
    {
        return out.into_iter();
    }
    let ts = state.asset.tile_size();
    let off = state.asset.layers[layer].offset;
    let mut lo = view_min - off;
    let mut hi = view_max - off;

    // Off the orthogonal grid, tiles draw at their tileset image size resting on
    // their cell bottom; expand the search rectangle so tall/wide tiles whose
    // cell lies just outside the viewport still include their chunk.
    if state.asset.orientation != Orientation::Orthogonal
        && let Some(tileset) = state.tileset(layer)
    {
        let px = state.asset.unit / state.asset.tile_width_px.max(1) as f32;
        let extra_x = ((tileset.tile_width as f32 * px - ts.x) * 0.5).max(0.0);
        let extra_y = (tileset.tile_height as f32 * px - ts.y).max(0.0);
        lo.x -= extra_x;
        hi.x += extra_x;
        lo.y -= extra_y;
    }

    let (w, h) = (state.asset.width as i64, state.asset.height as i64);
    let to_cell = |p: Vec2| -> (f32, f32) {
        match state.asset.orientation {
            Orientation::Orthogonal => (p.x / ts.x, -p.y / ts.y),
            Orientation::Isometric => {
                let u = (p.x - h as f32 * ts.x * 0.5) / ts.x;
                let v = -p.y / ts.y;
                (u + v, v - u)
            }
            Orientation::Staggered => (p.x / ts.x, -p.y / (0.5 * ts.y)),
            Orientation::Hexagonal { flat: false } => (p.x / ts.x, -p.y / (0.75 * ts.y)),
            Orientation::Hexagonal { flat: true } => (p.x / (0.75 * ts.x), -p.y / ts.y),
        }
    };

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for corner in [
        Vec2::new(lo.x, lo.y),
        Vec2::new(hi.x, lo.y),
        Vec2::new(lo.x, hi.y),
        Vec2::new(hi.x, hi.y),
    ] {
        let (gx, gy) = to_cell(corner);
        min_x = min_x.min(gx);
        max_x = max_x.max(gx);
        min_y = min_y.min(gy);
        max_y = max_y.max(gy);
    }

    let margin: i64 = match state.asset.orientation {
        Orientation::Orthogonal => 0,
        _ => 2,
    };
    let x0 = (min_x.floor() as i64 - margin).max(0);
    let x1 = (max_x.floor() as i64 + margin).min(w - 1);
    let y0 = (min_y.floor() as i64 - margin).max(0);
    let y1 = (max_y.floor() as i64 + margin).min(h - 1);
    if x0 <= x1 && y0 <= y1 {
        let (cx0, cx1) = (x0 as u32 / CHUNK, x1 as u32 / CHUNK);
        let (cy0, cy1) = (y0 as u32 / CHUNK, y1 as u32 / CHUNK);
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                out.push((cx, cy));
            }
        }
    }
    out.into_iter()
}
