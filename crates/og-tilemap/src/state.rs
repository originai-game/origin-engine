//! A placed map's current cells: terrain resolution, deterministic edits,
//! snapshots, collision rectangles and draw chunks.

use crate::map::{
    FLIP_X, FLIP_Y, Orientation, TILE_MASK, TilemapAsset, cell_center, each_neighbour,
};
use crate::tileset::{Collision, Terrain, Tileset};
use glam::Vec2;
use og_core::{Error, ErrorKind, Result};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

mod outlines;
pub use outlines::{MapOutline, chunk_outline, chunk_polygons};

/// Chunks are this many cells square.
pub const CHUNK: u32 = 16;

struct LayerState {
    /// As set: tile layers' cell encoding, terrain layers 0/1.
    cells: Vec<u32>,
    /// What is drawn: (tile id + 1) | flips, 0 empty.
    resolved: Vec<u32>,
    terrain: Option<Terrain>,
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

/// Rectangle in map-local world units (y up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

/// One tile to draw: its bottom-left corner and size in map-local world
/// units, and its atlas region (flips applied).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileQuad {
    pub min: Vec2,
    pub size: Vec2,
    pub uv: [f32; 4],
}

/// An animated tile of a chunk: which quad, its frames' regions and durations.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimatedQuad {
    pub quad: u32,
    pub frames: Arc<[[f32; 4]]>,
    pub durations: Arc<[f32]>,
}

/// The tiles of one chunk.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChunkQuads {
    pub quads: Vec<TileQuad>,
    pub animated: Vec<AnimatedQuad>,
}

/// The frame shown at `time_seconds` of a looping animation.
pub fn animated_frame(durations: &[f32], time_seconds: f32) -> usize {
    let total: f32 = durations.iter().sum();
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
        for (l, old) in s.layers.iter_mut().zip(&self.layers) {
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
        let mut edits: Vec<(u32, u32, u32)> = Vec::new();
        for (li, (l, a)) in self.layers.iter().zip(&self.asset.layers).enumerate() {
            for (i, (&c, &o)) in l.cells.iter().zip(&a.cells).enumerate() {
                if c != o {
                    edits.push((li as u32, i as u32, c));
                }
            }
        }
        for v in [
            self.asset.width,
            self.asset.height,
            self.layers.len() as u32,
            edits.len() as u32,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for (l, i, v) in edits {
            out.extend_from_slice(&l.to_le_bytes());
            out.extend_from_slice(&i.to_le_bytes());
            out.extend_from_slice(&v.to_le_bytes());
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

    fn cell_rect(&self, layer: usize, x: u32, y: u32) -> Rect {
        let ts = self.asset.tile_size();
        let off = self.asset.layers[layer].offset;
        Rect {
            min: Vec2::new(x as f32 * ts.x, -((y + 1) as f32) * ts.y) + off,
            max: Vec2::new((x + 1) as f32 * ts.x, -(y as f32) * ts.y) + off,
        }
    }
}

/// The collision rectangles of `layer` in map-local world units (y up),
/// including the layer's offset: full-tile solids merged greedily into
/// rectangles (runs along rows, then equal runs of consecutive rows),
/// partial rectangles one per tile (identical full-width neighbours on a
/// row merged). Ordered top to bottom, then left to right.
///
/// On an isometric, staggered or hex map: each solid cell's box (the
/// bounding box of its [`map_colliders`] shape), row by row.
pub fn collision_rects(state: &MapState, layer: usize) -> Vec<Rect> {
    if state.asset.orientation != Orientation::Orthogonal {
        return cell_shapes(state, layer, true)
            .into_iter()
            .map(|(r, _)| r)
            .collect();
    }
    let Some(ts) = state.tileset(layer).cloned() else {
        return Vec::new();
    };
    let (w, h) = (state.asset.width, state.asset.height);
    let size = state.asset.tile_size();
    let (sx, sy) = (
        size.x / ts.tile_width as f32,
        size.y / ts.tile_height as f32,
    );
    // (top row, x0) → rect, for ordering.
    let mut out: Vec<(u32, u32, Rect)> = Vec::new();
    // Open full-tile rects by (x0, x1): (first row, last row).
    let mut open: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let close = |out: &mut Vec<(u32, u32, Rect)>, (x0, x1): (u32, u32), y0: u32, y1: u32| {
        let a = state.cell_rect(layer, x0, y1);
        let b = state.cell_rect(layer, x1, y0);
        out.push((
            y0,
            x0,
            Rect {
                min: a.min,
                max: b.max,
            },
        ));
    };
    for y in 0..h {
        let mut runs: Vec<(u32, u32)> = Vec::new();
        let mut x = 0;
        while x < w {
            let full = |x: u32| {
                state
                    .tile(layer, x, y)
                    .is_some_and(|(t, _, _)| ts.collision(t) == Some(Collision::Full))
            };
            if full(x) {
                let x0 = x;
                while x + 1 < w && full(x + 1) {
                    x += 1;
                }
                runs.push((x0, x));
            }
            x += 1;
        }
        let keep: Vec<(u32, u32)> = runs.clone();
        let ended: Vec<((u32, u32), u32)> = open
            .iter()
            .filter(|(k, _)| !keep.contains(k))
            .map(|(k, v)| (*k, *v))
            .collect();
        for (k, y0) in ended {
            open.remove(&k);
            close(&mut out, k, y0, y - 1);
        }
        for r in runs {
            open.entry(r).or_insert(y);
        }
        // Partial rects on this row.
        let partial = |x: u32| -> Option<(f32, f32, f32, f32)> {
            let (t, fx, fy) = state.tile(layer, x, y)?;
            let Some(Collision::Rect {
                x: rx,
                y: ry,
                w: rw,
                h: rh,
            }) = ts.collision(t)
            else {
                return None;
            };
            let (tw, th) = (ts.tile_width as f32, ts.tile_height as f32);
            Some((
                if fx { tw - rx - rw } else { rx },
                if fy { th - ry - rh } else { ry },
                rw,
                rh,
            ))
        };
        let spans = |r: (f32, f32, f32, f32)| r.0 <= 0.0 && r.2 >= ts.tile_width as f32;
        let mut x = 0;
        while x < w {
            if let Some(r) = partial(x) {
                let (rx, ry, rw, rh) = r;
                let mut x1 = x;
                if spans(r) {
                    while x1 + 1 < w
                        && partial(x1 + 1).is_some_and(|n| spans(n) && n.1 == ry && n.3 == rh)
                    {
                        x1 += 1;
                    }
                }
                let cell = state.cell_rect(layer, x, y);
                let min_x = cell.min.x + rx * sx;
                let top = cell.max.y - ry * sy;
                let max_x = if x1 > x {
                    state.cell_rect(layer, x1, y).max.x
                } else {
                    min_x + rw * sx
                };
                out.push((
                    y,
                    x,
                    Rect {
                        min: Vec2::new(min_x, top - rh * sy),
                        max: Vec2::new(max_x, top),
                    },
                ));
                x = x1;
            }
            x += 1;
        }
    }
    let rest: Vec<((u32, u32), u32)> = open.into_iter().collect();
    for (k, y0) in rest {
        close(&mut out, k, y0, h - 1);
    }
    og_core::sort::sort_by(&mut out, |a, b| {
        (a.0, a.1)
            .cmp(&(b.0, b.1))
            .then(a.2.min.y.total_cmp(&b.2.min.y).reverse())
    });
    out.into_iter().map(|(_, _, r)| r).collect()
}

/// [`collision_rects`] of every layer with `collision`, in layer order.
pub fn collision_rects_all(state: &MapState) -> Vec<Rect> {
    (0..state.asset.layers.len())
        .filter(|&l| state.asset.layers[l].collision)
        .flat_map(|l| collision_rects(state, l))
        .collect()
}

/// The shape of a [`MapCollider`] in its rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapShape {
    /// The rectangle itself.
    Box,
    /// The diamond whose corners are the rectangle's edge middles (an
    /// isometric or staggered cell).
    Diamond,
    /// The hexagon of a hex cell in the rectangle: pointy-top, or flat-top.
    Hexagon { flat: bool },
}

/// One static collider of a placed map: its rectangle, its shape there,
/// and the collision layers and mask (og.Collider's bits) its map layer
/// gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapCollider {
    pub rect: Rect,
    pub shape: MapShape,
    pub layers: u32,
    pub mask: u32,
}

/// The collision shapes of `layer` on an isometric, staggered or hex map:
/// a solid tile is its cell's diamond or hexagon, a tile's collision
/// rectangle a box in its drawn image (as [`chunk_quads`] places it), row
/// by row; the layer's offset included.
fn cell_shapes(state: &MapState, layer: usize, full: bool) -> Vec<(Rect, MapShape)> {
    let Some(ts) = state.tileset(layer).cloned() else {
        return Vec::new();
    };
    let size = state.asset.tile_size();
    let off = state.asset.layers[layer].offset;
    let shape = match state.asset.orientation {
        Orientation::Hexagonal { flat } => MapShape::Hexagon { flat },
        _ => MapShape::Diamond,
    };
    let px = state.asset.unit / state.asset.tile_width_px.max(1) as f32;
    let image = Vec2::new(ts.tile_width as f32, ts.tile_height as f32) * px;
    let mut out = Vec::new();
    for y in 0..state.asset.height {
        for x in 0..state.asset.width {
            let Some((t, fx, fy)) = state.tile(layer, x, y) else {
                continue;
            };
            let c = cell_center(&state.asset, x, y) + off;
            match ts.collision(t) {
                Some(Collision::Full) if full => out.push((
                    Rect {
                        min: c - size * 0.5,
                        max: c + size * 0.5,
                    },
                    shape,
                )),
                Some(Collision::Rect {
                    x: rx,
                    y: ry,
                    w: rw,
                    h: rh,
                }) => {
                    let (tw, th) = (ts.tile_width as f32, ts.tile_height as f32);
                    let rx = if fx { tw - rx - rw } else { rx };
                    let ry = if fy { th - ry - rh } else { ry };
                    let left = c.x - image.x * 0.5 + rx * px;
                    let top = c.y - size.y * 0.5 + image.y - ry * px;
                    out.push((
                        Rect {
                            min: Vec2::new(left, top - rh * px),
                            max: Vec2::new(left + rw * px, top),
                        },
                        MapShape::Box,
                    ));
                }
                _ => {}
            }
        }
    }
    out
}

/// One merged collider of a collision layer off the orthogonal grid: a
/// connected region of solid cells (sharing sides), as triangles whose
/// outline is the region's (holes included).
#[derive(Clone, Debug, PartialEq)]
pub struct MapRegion {
    /// The point the positions are relative to, map-local with the layer's
    /// offset: the region's lowest-left corner of the quarter-tile lattice.
    pub origin: Vec2,
    /// The cells' corners, each once, relative to `origin`: whole
    /// quarter-tiles, so cells that share a corner give it the same
    /// coordinates, and two regions of one shape the same positions.
    pub positions: Vec<Vec2>,
    /// Every cell as a fan of triangles over `positions`,
    /// counter-clockwise (y up), cell by cell in fill order.
    pub triangles: Vec<[u32; 3]>,
    /// How many cells it merges.
    pub cells: u32,
    pub layers: u32,
    pub mask: u32,
}

/// The merged solid regions of every collision layer off the orthogonal
/// grid without `cell_colliders` (each region one collider, its outline:
/// a static map then costs physics per region, not per cell), layer by
/// layer, each layer's in row-major order of their first cell. A region
/// takes the full-tile solid cells connected through
/// [`neighbours`](crate::neighbours); partial collision rectangles stay
/// boxes ([`map_colliders`]). Empty on an orthogonal map, whose solid cells
/// merge into rectangles instead.
pub fn map_regions(state: &MapState, default_layers: u32) -> Vec<MapRegion> {
    let asset = &state.asset;
    if asset.orientation == Orientation::Orthogonal {
        return Vec::new();
    }
    let (w, h) = (asset.width, asset.height);
    let step = asset.tile_size() * 0.25;
    // Each corner of a cell, from its centre, in whole lattice steps: the
    // cells' centres and corners all lie on the quarter-tile lattice.
    let corners: &[(i64, i64)] = match asset.orientation {
        Orientation::Hexagonal { flat: false } => {
            &[(0, 2), (-2, 1), (-2, -1), (0, -2), (2, -1), (2, 1)]
        }
        Orientation::Hexagonal { flat: true } => {
            &[(2, 0), (1, 2), (-1, 2), (-2, 0), (-1, -2), (1, -2)]
        }
        _ => &[(2, 0), (0, 2), (-2, 0), (0, -2)],
    };
    let n = corners.len();
    let centre = |x: u32, y: u32| {
        let c = cell_center(asset, x, y);
        ((c.x / step.x).round() as i64, (c.y / step.y).round() as i64)
    };
    let mut out = Vec::new();
    for (i, l) in asset.layers.iter().enumerate() {
        if !l.collision || l.cell_colliders {
            continue;
        }
        let Some(ts) = state.tileset(i).cloned() else {
            continue;
        };
        let solid: Vec<bool> = (0..w * h)
            .map(|k| {
                state
                    .tile(i, k % w, k / w)
                    .is_some_and(|(t, _, _)| ts.collision(t) == Some(Collision::Full))
            })
            .collect();
        let layers = if l.collider_layers != 0 {
            l.collider_layers
        } else {
            default_layers
        };
        let mask = if l.collider_mask != 0 {
            l.collider_mask
        } else {
            u32::MAX
        };
        let mut seen = vec![false; (w * h) as usize];
        // A lattice point's id in the region being built (0: none yet),
        // over the region's bounding box; reused, cleared after each.
        let mut ids: Vec<u32> = Vec::new();
        for start in 0..(w * h) as usize {
            if seen[start] || !solid[start] {
                continue;
            }
            // The region's cells, breadth first from the first.
            seen[start] = true;
            let mut cells = vec![(start as u32 % w, start as u32 / w)];
            let mut next = 0;
            while next < cells.len() {
                let (x, y) = cells[next];
                next += 1;
                each_neighbour(asset, x, y, |nx, ny| {
                    let k = (ny * w + nx) as usize;
                    if !seen[k] && solid[k] {
                        seen[k] = true;
                        cells.push((nx, ny));
                    }
                });
            }
            let centres: Vec<(i64, i64)> = cells.iter().map(|&(x, y)| centre(x, y)).collect();
            let (mut lo, mut hi) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
            for &(cx, cy) in &centres {
                lo = (lo.0.min(cx - 2), lo.1.min(cy - 2));
                hi = (hi.0.max(cx + 2), hi.1.max(cy + 2));
            }
            let span = (hi.0 - lo.0 + 1) as usize;
            ids.clear();
            ids.resize(span * (hi.1 - lo.1 + 1) as usize, 0);
            // Corners in the order the cells first reach them.
            let mut points: Vec<(i64, i64)> = Vec::new();
            let mut triangles = Vec::with_capacity(cells.len() * (n - 2));
            let mut cell = vec![0u32; n];
            for &(cx, cy) in &centres {
                for (k, &(dx, dy)) in corners.iter().enumerate() {
                    let (px, py) = (cx + dx, cy + dy);
                    let slot = &mut ids[(py - lo.1) as usize * span + (px - lo.0) as usize];
                    if *slot == 0 {
                        points.push((px, py));
                        *slot = points.len() as u32;
                    }
                    cell[k] = *slot - 1;
                }
                for k in 1..n - 1 {
                    triangles.push([cell[0], cell[k], cell[k + 1]]);
                }
            }
            let ox = points.iter().map(|p| p.0).min().unwrap_or(0);
            let oy = points.iter().map(|p| p.1).min().unwrap_or(0);
            out.push(MapRegion {
                origin: Vec2::new(ox as f32 * step.x, oy as f32 * step.y) + l.offset,
                positions: points
                    .iter()
                    .map(|&(px, py)| {
                        Vec2::new((px - ox) as f32 * step.x, (py - oy) as f32 * step.y)
                    })
                    .collect(),
                triangles,
                cells: cells.len() as u32,
                layers,
                mask,
            });
        }
    }
    out
}

/// [`collision_rects_all`] with each rectangle's layers and mask: its map
/// layer's `collider_layers` (0: `default_layers`, the owner's) and
/// `collider_mask` (0: every layer).
pub fn map_colliders(state: &MapState, default_layers: u32) -> Vec<MapCollider> {
    let mut out = Vec::new();
    for (i, l) in state.asset.layers.iter().enumerate() {
        if !l.collision {
            continue;
        }
        let layers = if l.collider_layers != 0 {
            l.collider_layers
        } else {
            default_layers
        };
        let mask = if l.collider_mask != 0 {
            l.collider_mask
        } else {
            u32::MAX
        };
        if state.asset.orientation == Orientation::Orthogonal {
            out.extend(
                collision_rects(state, i)
                    .into_iter()
                    .map(|rect| MapCollider {
                        rect,
                        shape: MapShape::Box,
                        layers,
                        mask,
                    }),
            );
        } else {
            // Merged layers' solid cells are their regions (map_regions).
            out.extend(
                cell_shapes(state, i, l.cell_colliders)
                    .into_iter()
                    .map(|(rect, shape)| MapCollider {
                        rect,
                        shape,
                        layers,
                        mask,
                    }),
            );
        }
    }
    out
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
    let mut anims: BTreeMap<(u32, bool, bool), Frames> = BTreeMap::new();
    let (w, h) = (state.asset.width, state.asset.height);
    for y in cy * CHUNK..((cy + 1) * CHUNK).min(h) {
        for x in cx * CHUNK..((cx + 1) * CHUNK).min(w) {
            let Some((t, fx, fy)) = state.tile(layer, x, y) else {
                continue;
            };
            let index = out.quads.len() as u32;
            out.quads.push(TileQuad {
                min: if ortho {
                    Vec2::new(x as f32 * size.x, -((y + 1) as f32) * size.y)
                } else {
                    let c = cell_center(&state.asset, x, y);
                    Vec2::new(c.x - image.x * 0.5, c.y - size.y * 0.5)
                },
                size: if ortho { size } else { image },
                uv: flipped(ts.uv(t, texture_w, texture_h), fx, fy),
            });
            if let Some(a) = ts.tiles.get(&t).and_then(|d| d.anim.as_ref()) {
                let (frames, durations) = anims
                    .entry((t, fx, fy))
                    .or_insert_with(|| {
                        (
                            a.frames
                                .iter()
                                .map(|&f| flipped(ts.uv(f, texture_w, texture_h), fx, fy))
                                .collect(),
                            a.durations.iter().copied().collect(),
                        )
                    })
                    .clone();
                out.animated.push(AnimatedQuad {
                    quad: index,
                    frames,
                    durations,
                });
            }
        }
    }
    out
}

/// The chunks of `layer` a map-local world rectangle (y up) touches, row by
/// row from the top.
pub fn chunks_in(
    state: &MapState,
    layer: usize,
    view_min: Vec2,
    view_max: Vec2,
) -> impl Iterator<Item = (u32, u32)> + use<> {
    let mut out = Vec::new();
    if layer < state.layers.len() {
        let size = state.asset.tile_size();
        let off = state.asset.layers[layer].offset;
        let (lo, hi) = (view_min - off, view_max - off);
        let x0 = (lo.x / size.x).floor().max(0.0);
        let x1 = (hi.x / size.x).floor().min(state.asset.width as f32 - 1.0);
        let y0 = (-hi.y / size.y).floor().max(0.0);
        let y1 = (-lo.y / size.y)
            .floor()
            .min(state.asset.height as f32 - 1.0);
        if x0 <= x1 && y0 <= y1 {
            let (cx0, cx1) = (x0 as u32 / CHUNK, x1 as u32 / CHUNK);
            let (cy0, cy1) = (y0 as u32 / CHUNK, y1 as u32 / CHUNK);
            for cy in cy0..=cy1 {
                for cx in cx0..=cx1 {
                    out.push((cx, cy));
                }
            }
        }
    }
    out.into_iter()
}
