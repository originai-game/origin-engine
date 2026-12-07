//! Terrain tiles and environment map loaders.

use super::*;

// ── phase 2: terrain ─────────────────────────────────────────────────────

/// One layer of a cooked terrain: its textures (asset ids, loaded by the
/// host) and the rest of og-render's layer.
#[derive(Clone, Debug, PartialEq)]
pub struct CookedTerrainLayer {
    pub albedo: Option<String>,
    pub normal: Option<String>,
    /// The layer without its textures (`albedo` and `normal` are `None`).
    pub layer: og_render_data::TerrainLayer,
}

/// A cooked terrain (`og.Terrain`): og-render's tile layout, the range of
/// its heights, its layers and settings, and its tiles still compressed,
/// each decoded on its own ([`CookedTerrain::tile`], or inflated elsewhere
/// and finished by [`CookedTerrain::tile_from`]): a streamer decodes the
/// tiles a camera needs, physics the whole field ([`CookedTerrain::field`]).
/// Cloning shares the compressed tiles.
#[derive(Clone, Debug)]
pub struct CookedTerrain {
    /// The asset id.
    pub id: String,
    pub layout: og_render_data::TerrainLayout,
    /// The lowest and highest height (metres above the origin).
    pub range: (f32, f32),
    pub layers: Vec<CookedTerrainLayer>,
    pub height_blend: f32,
    pub lod: og_render_data::TerrainLod,
    pub cast_shadows: bool,
    /// Whether the game gets a height-field collider for it.
    pub collision: bool,
    /// A generated terrain's sea level (`generate.sea`), metres above its
    /// origin.
    pub sea_level: Option<f32>,
    /// A generated terrain's rivers and lakes (its water stage), about its
    /// centre.
    pub water: std::sync::Arc<TerrainWater>,
    /// A generated terrain's cliff faces (its cliffs stage), about its
    /// centre: drawn as stamps of it.
    pub cliffs: std::sync::Arc<Vec<TerrainCliff>>,
    /// The range the tiles' 16-bit heights span (TerrainMeta's `steps_*`).
    steps: (f32, f32),
    tiles: std::sync::Arc<TerrainTiles>,
}

/// A generated terrain's rivers and lakes, in metres about its centre
/// (its entity's frame).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerrainWater {
    /// Each river's points from its source down.
    pub rivers: Vec<Vec<format::TerrainRiverRow>>,
    /// Each lake's level, area and depth and its surface's triangles.
    pub lakes: Vec<TerrainLake>,
}

/// One generated lake.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerrainLake {
    pub level: f32,
    pub area: f32,
    pub depth: f32,
    pub positions: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// One generated cliff face: its vertices (position, normal, uv),
/// triangles and the terrain layer it is drawn with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerrainCliff {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub layer: Option<u32>,
    /// Metres per colour band of its rock.
    pub bed: f32,
}

#[derive(Debug)]
struct TerrainTiles {
    rows: Vec<format::TerrainTileRow>,
    heights: Vec<u8>,
    control: Vec<u8>,
}

impl CookedTerrain {
    fn bad(&self, reason: impl Into<String>) -> LoadError {
        LoadError::Invalid {
            path: self.id.clone(),
            reason: reason.into(),
        }
    }

    /// The LZ4-compressed bytes of a tile: its 16-bit heights (then its
    /// horizon's words) and, with a control map, its texels.
    pub fn tile_compressed(&self, index: u32) -> Option<(&[u8], Option<&[u8]>)> {
        let t = self.tiles.rows.get(index as usize)?;
        let h = self
            .tiles
            .heights
            .get(t.offset as usize..(t.offset + t.bytes) as usize)?;
        let c =
            if self.layout.control > 0 {
                Some(self.tiles.control.get(
                    t.control_offset as usize..(t.control_offset + t.control_bytes) as usize,
                )?)
            } else {
                None
            };
        Some((h, c))
    }

    /// The bytes of a tile's inflated heights stream: its 16-bit heights,
    /// then its horizon's words and, with holes, its hole mask (a byte per
    /// sample's cell, `og_render_data::HoleCounts::tile_mask`).
    fn stream_bytes(&self) -> usize {
        let samples = (self.layout.heights_side() as usize).pow(2);
        let mask = if self.layout.holes { samples } else { 0 };
        samples * 2 + self.layout.horizon_words() as usize * 4 + mask
    }

    /// A tile's heights in metres from its inflated stream.
    pub fn heights_from(&self, index: u32, raw: &[u8]) -> Result<Vec<f32>, LoadError> {
        let samples = (self.layout.heights_side() as usize).pow(2);
        if raw.len() != self.stream_bytes() {
            return Err(self.bad(format!("tile {index} holds the wrong number of heights")));
        }
        let (lo, hi) = self.steps;
        let span = hi - lo;
        Ok(raw[..samples * 2]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|v| lo + u16::from_le_bytes(*v) as f32 / 65535.0 * span)
            .collect())
    }

    /// A tile's hole mask from its inflated stream (`None` without holes).
    pub fn holes_from<'a>(&self, raw: &'a [u8]) -> Option<&'a [u8]> {
        let samples = (self.layout.heights_side() as usize).pow(2);
        let at = samples * 2 + self.layout.horizon_words() as usize * 4;
        self.layout
            .holes
            .then(|| raw.get(at..at + samples))
            .flatten()
    }

    /// A tile ready to draw from its inflated bytes (normals and mips
    /// built here).
    pub fn tile_from(
        &self,
        index: u32,
        heights: &[u8],
        control: Option<&[u8]>,
    ) -> Result<og_render_data::TerrainTile, LoadError> {
        let h = self.heights_from(index, heights)?;
        let c = match (self.layout.control, control) {
            (0, _) => None,
            (_, Some(c)) => {
                let side = self.layout.control_side() as usize;
                if c.len() != side * side * 4 * self.layout.pages.max(1) as usize {
                    return Err(
                        self.bad(format!("tile {index}'s control texels are the wrong size"))
                    );
                }
                Some(c.to_vec())
            }
            (_, None) => return Err(self.bad(format!("tile {index} has no control texels"))),
        };
        let side = self.layout.heights_side() as usize;
        let horizon = heights[side * side * 2..][..self.layout.horizon_words() as usize * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        Ok(og_render_data::TerrainTile::build(
            &self.layout,
            index,
            h,
            horizon,
            self.holes_from(heights).map(<[u8]>::to_vec),
            c,
        ))
    }

    fn inflate_heights_only(&self, index: u32) -> Result<Vec<u8>, LoadError> {
        let (h, _) = self
            .tile_compressed(index)
            .ok_or_else(|| self.bad(format!("tile {index} is out of range")))?;
        og_blob::lz4::decompress(h, self.stream_bytes())
            .map_err(|_| self.bad(format!("tile {index} does not inflate")))
    }

    fn inflate_control_only(&self, index: u32) -> Result<Option<Vec<u8>>, LoadError> {
        let (_, c) = self
            .tile_compressed(index)
            .ok_or_else(|| self.bad(format!("tile {index} is out of range")))?;
        match c {
            None => Ok(None),
            Some(c) => {
                let side = self.layout.control_side() as usize;
                let bytes = side * side * 4 * self.layout.pages.max(1) as usize;
                Ok(Some(og_blob::lz4::decompress(c, bytes).map_err(|_| {
                    self.bad(format!("tile {index}'s control does not inflate"))
                })?))
            }
        }
    }

    fn inflate(&self, index: u32) -> Result<(Vec<u8>, Option<Vec<u8>>), LoadError> {
        Ok((
            self.inflate_heights_only(index)?,
            self.inflate_control_only(index)?,
        ))
    }

    /// Inflates and decodes a tile.
    pub fn tile(&self, index: u32) -> Result<og_render_data::TerrainTile, LoadError> {
        let (h, c) = self.inflate(index)?;
        self.tile_from(index, &h, c.as_deref())
    }

    /// A tile's `(tile + 3)²` heights in metres and, with holes, its hole
    /// mask (no normals, zero control-map decompression).
    pub fn tile_heights(&self, index: u32) -> Result<(Vec<f32>, Option<Vec<u8>>), LoadError> {
        let h = self.inflate_heights_only(index)?;
        Ok((
            self.heights_from(index, &h)?,
            self.holes_from(&h).map(<[u8]>::to_vec),
        ))
    }

    /// Decodes ONLY level-0 heights and holes (for physics, NavMesh, and
    /// raycast) without decompressing any splat control maps.
    pub fn height_field(&self) -> Result<og_render_data::TerrainData, LoadError> {
        let l = &self.layout;
        let (cols, rows) = (l.columns as usize, l.rows as usize);
        let t = l.tile as usize;
        let side = l.heights_side() as usize;
        let (tx, tz) = l.tiles(0);
        let mut heights = vec![0.0f32; cols * rows];
        let mut holes = vec![0u8; (cols - 1) * (rows - 1)];
        for z in 0..tz as usize {
            for x in 0..tx as usize {
                let index = l.index(0, x as u32, z as u32);
                let raw = self.inflate_heights_only(index)?;
                let h = self.heights_from(index, &raw)?;
                let mask = self.holes_from(&raw);
                let n = (t + 1).min(cols - x * t);
                for j in 0..=t {
                    let r = z * t + j;
                    if r >= rows {
                        break;
                    }
                    let src = &h[(j + 1) * side + 1..][..n];
                    heights[r * cols + x * t..][..n].copy_from_slice(src);
                    if let Some(mask) = mask
                        && r + 1 < rows
                    {
                        let m = n.min(cols - 1 - x * t);
                        holes[r * (cols - 1) + x * t..][..m]
                            .copy_from_slice(&mask[(j + 1) * side + 1..][..m]);
                    }
                }
            }
        }
        let data = og_render_data::TerrainData {
            size: l.size,
            columns: l.columns,
            rows: l.rows,
            heights: heights.into(),
            control: None,
            holes: l.holes.then(|| holes.into()),
        };
        data.check().map_err(|e| self.bad(e))?;
        Ok(data)
    }

    /// Decodes ONLY the level-0 splat control map on demand (for rendering)
    /// without decompressing height streams.
    pub fn splat_control(&self) -> Result<Option<og_render_data::TerrainControl>, LoadError> {
        let l = &self.layout;
        let c = l.control as usize;
        if c == 0 {
            return Ok(None);
        }
        let t = l.tile as usize;
        let (tx, tz) = l.tiles(0);
        let cside = l.control_side() as usize;
        let (cw, ch) = (c * tx as usize, c * tz as usize);
        let pages = l.pages.max(1) as usize;
        let mut rgba = vec![0u8; cw * ch * 4 * pages];
        for z in 0..tz as usize {
            for x in 0..tx as usize {
                let index = l.index(0, x as u32, z as u32);
                if let Some(cz) = self.inflate_control_only(index)? {
                    for p in 0..pages {
                        for j in 0..c {
                            let src = p * cside * cside * 4 + ((j + 1) * cside + 1) * 4;
                            let dst = p * cw * ch * 4 + ((z * c + j) * cw + x * c) * 4;
                            rgba[dst..dst + c * 4].copy_from_slice(&cz[src..src + c * 4]);
                        }
                    }
                }
            }
        }
        let quads = ((l.columns - 1) as f32, (l.rows - 1) as f32);
        let per = c as f32 / t as f32;
        let w = ((quads.0 * per).round() as usize).max(1);
        let hgt = ((quads.1 * per).round() as usize).max(1);
        let taps = |n: usize, quads: f32, have: usize| -> Vec<(usize, usize, f32)> {
            (0..n)
                .map(|i| {
                    let g = (i as f32 + 0.5) / n as f32 * quads * per - 0.5;
                    let g0 = g.floor();
                    let at = |v: i64| v.clamp(0, have as i64 - 1) as usize;
                    (at(g0 as i64), at(g0 as i64 + 1), g - g0)
                })
                .collect()
        };
        let (xs, ys) = (taps(w, quads.0, cw), taps(hgt, quads.1, ch));
        let same = |taps: &[(usize, usize, f32)], have: usize| {
            taps.len() == have
                && taps
                    .iter()
                    .enumerate()
                    .all(|(i, &(a, _, f))| a == i && f == 0.0)
        };
        if same(&xs, cw) && same(&ys, ch) {
            return Ok(Some(og_render_data::TerrainControl {
                width: w as u32,
                height: hgt as u32,
                rgba: rgba.into(),
            }));
        }
        let mut out = vec![0u8; w * hgt * 4 * pages];
        for p in 0..pages {
            let page = &rgba[p * cw * ch * 4..][..cw * ch * 4];
            let to = &mut out[p * w * hgt * 4..][..w * hgt * 4];
            for (j, &(y0, y1, fy)) in ys.iter().enumerate() {
                let (row0, row1) = (
                    &page[y0 * cw * 4..][..cw * 4],
                    &page[y1 * cw * 4..][..cw * 4],
                );
                for (i, &(x0, x1, fx)) in xs.iter().enumerate() {
                    for k in 0..4 {
                        let t00 = row0[x0 * 4 + k] as f32;
                        let t10 = row0[x1 * 4 + k] as f32;
                        let t01 = row1[x0 * 4 + k] as f32;
                        let t11 = row1[x1 * 4 + k] as f32;
                        let a = t00 + (t10 - t00) * fx;
                        let b = t01 + (t11 - t01) * fx;
                        to[(j * w + i) * 4 + k] =
                            (a + (b - a) * fy).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
        Ok(Some(og_render_data::TerrainControl {
            width: w as u32,
            height: hgt as u32,
            rgba: out.into(),
        }))
    }

    /// The whole field from its level-0 tiles: heights, holes, and control map.
    pub fn field(&self) -> Result<og_render_data::TerrainData, LoadError> {
        let mut data = self.height_field()?;
        data.control = self.splat_control()?;
        data.check().map_err(|e| self.bad(e))?;
        Ok(data)
    }
}

/// Decoded height + hole data from a single cell-native `og.TerrainChunk`
/// (zero control-map decompression).
#[derive(Clone, Debug, PartialEq)]
pub struct HeightChunk {
    pub cx: i32,
    pub cz: i32,
    pub size: [f32; 2],
    pub origin: [f32; 2],
    pub columns: u32,
    pub rows: u32,
    pub heights: Vec<f32>,
    pub holes: Option<Vec<u8>>,
}

/// Decoded splat control data from a single cell-native `og.TerrainChunk`.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlChunk {
    pub cx: i32,
    pub cz: i32,
    pub width: u32,
    pub height: u32,
    pub pages: u32,
    pub rgba: Vec<u8>,
}

/// Zero-copy view over a cell-native `og.TerrainChunk` blob, allowing
/// `decode_height_and_holes` (physics/NavMesh) and `decode_splat_control`
/// (renderer) to decompress independently.
pub struct TerrainView<'a> {
    blob: Blob<'a>,
    meta: format::TerrainChunkMeta,
}

impl<'a> TerrainView<'a> {
    pub fn open(bytes: &'a [u8], path: &str, expected_stamp: u64) -> Result<Self, LoadError> {
        let expect = Expect {
            type_hash: format::TerrainChunk::type_hash(),
            stamp: Some(expected_stamp),
        };
        let blob = Blob::open(bytes, path, &expect)?;
        Self::from_blob(blob)
    }

    pub fn from_blob(blob: Blob<'a>) -> Result<Self, LoadError> {
        let meta = one::<format::TerrainChunkMeta>(&blob)?;
        Ok(Self { blob, meta })
    }

    #[inline]
    pub fn meta(&self) -> &format::TerrainChunkMeta {
        &self.meta
    }

    /// Decodes ONLY the LZ4 height samples and optional hole mask (zero control-map work).
    pub fn decode_height_and_holes(&self) -> Result<HeightChunk, LoadError> {
        let bad = |r: String| invalid(&self.blob, r);
        let count = (self.meta.columns as usize) * (self.meta.rows as usize);
        let h_raw = og_blob::lz4::decompress(self.blob.raw("heights")?, count * 2).map_err(bad)?;
        let span = self.meta.height_max - self.meta.height_min;
        let heights: Vec<f32> = h_raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| self.meta.height_min + u16::from_le_bytes(c) as f32 / 65535.0 * span)
            .collect();
        let holes = if self.meta.has_holes != 0 {
            let cells = (self.meta.columns.saturating_sub(1) as usize)
                * (self.meta.rows.saturating_sub(1) as usize);
            let raw = og_blob::lz4::decompress(self.blob.raw("holes")?, cells).map_err(bad)?;
            Some(raw)
        } else {
            None
        };
        Ok(HeightChunk {
            cx: self.meta.cx,
            cz: self.meta.cz,
            size: [self.meta.size_x, self.meta.size_z],
            origin: [self.meta.origin_x, self.meta.origin_z],
            columns: self.meta.columns,
            rows: self.meta.rows,
            heights,
            holes,
        })
    }

    /// Decodes ONLY the LZ4 splat control pages on demand for visible rendering chunks.
    pub fn decode_splat_control(&self) -> Result<Option<ControlChunk>, LoadError> {
        if self.meta.control_width == 0 || self.meta.control_height == 0 {
            return Ok(None);
        }
        let Some(compressed) = self.blob.raw_opt("control") else {
            return Ok(None);
        };
        let pages = self.meta.control_pages.max(1);
        let expected = self.meta.control_width as usize
            * self.meta.control_height as usize
            * 4
            * pages as usize;
        let rgba =
            og_blob::lz4::decompress(compressed, expected).map_err(|r| invalid(&self.blob, r))?;
        Ok(Some(ControlChunk {
            cx: self.meta.cx,
            cz: self.meta.cz,
            width: self.meta.control_width,
            height: self.meta.control_height,
            pages,
            rgba,
        }))
    }
}

/// Decoded master index of a cell-native tiled terrain (`og.TerrainIndex`).
#[derive(Clone, Debug, PartialEq)]
pub struct CookedTerrainIndex {
    pub id: String,
    pub world_size: [f32; 2],
    pub cell_size: f32,
    pub cells_x: u32,
    pub cells_z: u32,
    pub sea_level: Option<f32>,
    pub semantics_id: Option<String>,
    pub cells: Vec<CookedTerrainCellEntry>,
    pub layers: Vec<CookedTerrainLayer>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CookedTerrainCellEntry {
    pub cx: i32,
    pub cz: i32,
    pub chunk_id: String,
    pub height_min: f32,
    pub height_max: f32,
    pub flags: u32,
}

impl CookedTerrainIndex {
    pub(super) fn decode(id: &str, blob: &Blob<'_>) -> Result<Self, LoadError> {
        let meta = one::<format::TerrainIndexMeta>(blob)?;
        let cell_rows = table::<format::TerrainIndexCellRow>(blob, "cells")?;
        let layer_rows = table::<format::TerrainLayerRow>(blob, "layers")?;
        let strings = blob.raw_opt("strings").unwrap_or(&[]);
        let s = |o: u32, l: u32| -> Result<String, LoadError> {
            pool_str(strings, o, l)
                .map(str::to_string)
                .ok_or_else(|| invalid(blob, "terrain index string out of range"))
        };
        let semantics_id = if meta.has_semantics != 0 {
            Some(s(meta.semantics_id_offset, meta.semantics_id_len)?)
        } else {
            None
        };
        let mut cells = Vec::with_capacity(cell_rows.len());
        for c in &cell_rows {
            cells.push(CookedTerrainCellEntry {
                cx: c.cx,
                cz: c.cz,
                chunk_id: s(c.chunk_id_offset, c.chunk_id_len)?,
                height_min: c.height_min,
                height_max: c.height_max,
                flags: c.flags,
            });
        }
        let mut layers = Vec::with_capacity(layer_rows.len());
        for row in &layer_rows {
            let opt_s = |at: u32, len: u32| -> Result<Option<String>, LoadError> {
                if at == NONE {
                    Ok(None)
                } else {
                    s(at, len).map(Some)
                }
            };
            layers.push(CookedTerrainLayer {
                albedo: opt_s(row.albedo_at, row.albedo_len)?,
                normal: opt_s(row.normal_at, row.normal_len)?,
                layer: og_render_data::TerrainLayer {
                    albedo: None,
                    normal: None,
                    color: glam::Vec3::new(row.r, row.g, row.b),
                    roughness: row.roughness,
                    tile: row.tile,
                    triplanar: row.triplanar != 0,
                    normal_strength: row.normal_strength,
                    slope: [row.slope_min, row.slope_max],
                    slope_fade: row.slope_fade,
                    altitude: [row.altitude_min, row.altitude_max],
                    altitude_fade: row.altitude_fade,
                    anti_tiling: row.anti_tiling,
                    height_contrast: row.height_contrast,
                    cover: row.cover,
                    macro_tint: row.macro_tint,
                    macro_color: glam::Vec3::new(row.macro_r, row.macro_g, row.macro_b),
                    macro_relief: row.macro_relief,
                    displacement: row.displacement,
                    cell_variation: row.cell_variation,
                    surface_only: row.surface_only != 0,
                    detail: row.detail,
                    detail_strength: row.detail_strength,
                },
            });
        }
        Ok(Self {
            id: id.to_string(),
            world_size: [meta.world_size_x, meta.world_size_z],
            cell_size: meta.cell_size,
            cells_x: meta.cells_x,
            cells_z: meta.cells_z,
            sea_level: (meta.sea != 0).then_some(meta.sea_level),
            semantics_id,
            cells,
            layers,
        })
    }
}

/// A terrain blob's cliff faces, each checked to lie inside it.
fn terrain_cliffs(blob: &Blob) -> Result<Vec<TerrainCliff>, LoadError> {
    let cliffs = table::<format::TerrainCliffRow>(blob, "cliffs")?;
    let vertices = table::<format::TerrainCliffVertexRow>(blob, "cliff_vertices")?;
    let indices: Vec<u32> = blob
        .raw("cliff_indices")?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    cliffs
        .iter()
        .map(|c| {
            let v_end = c
                .vertex_start
                .checked_add(c.vertex_count)
                .ok_or_else(|| invalid(blob, "a cliff's vertex range overflows"))?
                as usize;
            let v = vertices
                .get(c.vertex_start as usize..v_end)
                .ok_or_else(|| invalid(blob, "a cliff's vertices are out of range"))?;
            let i_end = c
                .index_start
                .checked_add(c.index_count)
                .ok_or_else(|| invalid(blob, "a cliff's index range overflows"))?
                as usize;
            let i = indices
                .get(c.index_start as usize..i_end)
                .ok_or_else(|| invalid(blob, "a cliff's indices are out of range"))?;
            if i.iter().any(|&k| k >= c.vertex_count) {
                return Err(invalid(blob, "a cliff's index is out of range"));
            }
            Ok(TerrainCliff {
                positions: v.iter().map(|p| [p.x, p.y, p.z]).collect(),
                normals: v.iter().map(|p| [p.nx, p.ny, p.nz]).collect(),
                uvs: v.iter().map(|p| [p.u, p.v]).collect(),
                indices: i.to_vec(),
                layer: (c.layer < 16).then_some(c.layer),
                bed: c.bed,
            })
        })
        .collect()
}

/// A terrain blob's rivers and lakes, each checked to lie inside it.
fn terrain_water(blob: &Blob, m: &format::TerrainMeta) -> Result<TerrainWater, LoadError> {
    let points = table::<format::TerrainRiverRow>(blob, "rivers")?;
    let lakes = table::<format::TerrainLakeRow>(blob, "lakes")?;
    let vertices = table::<format::TerrainLakeVertexRow>(blob, "lake_vertices")?;
    let indices: Vec<u32> = blob
        .raw("lake_indices")?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    let mut rivers: Vec<Vec<format::TerrainRiverRow>> = Vec::new();
    for p in points {
        if p.river as usize > rivers.len() || p.river >= m.rivers {
            return Err(invalid(blob, "a river point is out of order"));
        }
        if p.river as usize == rivers.len() {
            rivers.push(Vec::new());
        }
        rivers[p.river as usize].push(p);
    }
    if rivers.len() != m.rivers as usize || lakes.len() != m.lakes as usize {
        return Err(invalid(blob, "the rivers and lakes are not the meta's"));
    }
    let lakes = lakes
        .iter()
        .map(|l| {
            let v_end = l
                .vertex_start
                .checked_add(l.vertex_count)
                .ok_or_else(|| invalid(blob, "a lake's vertex range overflows"))?
                as usize;
            let v = vertices
                .get(l.vertex_start as usize..v_end)
                .ok_or_else(|| invalid(blob, "a lake's vertices are out of range"))?;
            let i_end = l
                .index_start
                .checked_add(l.index_count)
                .ok_or_else(|| invalid(blob, "a lake's index range overflows"))?
                as usize;
            let i = indices
                .get(l.index_start as usize..i_end)
                .ok_or_else(|| invalid(blob, "a lake's indices are out of range"))?;
            if i.iter().any(|&k| k >= l.vertex_count) {
                return Err(invalid(blob, "a lake's index is out of range"));
            }
            Ok(TerrainLake {
                level: l.level,
                area: l.area,
                depth: l.depth,
                positions: v.iter().map(|p| [p.x, p.y, p.z]).collect(),
                indices: i.to_vec(),
            })
        })
        .collect::<Result<_, LoadError>>()?;
    Ok(TerrainWater { rivers, lakes })
}

impl Bundle {
    /// Reads a terrain blob: its layout, layers and settings, and its tiles
    /// still compressed (each checked to lie inside the blob).
    /// A cooked instance set (`og.InstanceSet`).
    pub fn instance_set(
        &self,
        id: &str,
        bytes: &[u8],
    ) -> Result<og_render_data::instances::InstanceSet, LoadError> {
        let blob = self.blob::<format::InstanceSet>(id, bytes)?;
        let m = one::<format::InstanceSetMeta>(&blob)?;
        let set = og_render_data::instances::InstanceSet::decode(blob.raw("set")?)
            .map_err(|e| invalid(&blob, e))?;
        if set.instances.len() != m.count as usize {
            return Err(invalid(&blob, "the set's count is not its meta's"));
        }
        Ok(set)
    }

    pub fn terrain(&self, id: &str, bytes: &[u8]) -> Result<CookedTerrain, LoadError> {
        let blob = self.blob::<format::Terrain>(id, bytes)?;
        let m = one::<format::TerrainMeta>(&blob)?;
        let tiles = table::<format::TerrainTileRow>(&blob, "tiles")?;
        let layers = table::<format::TerrainLayerRow>(&blob, "layers")?;
        let strings = blob.raw("strings")?;
        let water = terrain_water(&blob, &m)?;
        let cliffs = terrain_cliffs(&blob)?;
        let heights = blob.raw("heights")?.to_vec();
        let control = blob.raw("control")?.to_vec();
        let control_size = (m.control_width > 0).then_some((m.control_width, m.control_height));
        let mut layout = og_render_data::TerrainLayout::new(
            glam::Vec2::new(m.size_x, m.size_z),
            m.columns,
            m.rows,
            m.tile,
            control_size,
        )
        .map_err(|e| invalid(&blob, e))?;
        layout.holes = m.holes > 0;
        if m.control_pages > 16 {
            return Err(invalid(&blob, "control_pages exceeds limit (16)"));
        }
        layout.pages = m.control_pages.max(1);
        if layout.control != m.control || layout.levels != m.levels {
            return Err(invalid(&blob, "the tile layout does not match its cook"));
        }
        if tiles.len() != layout.tile_count() as usize {
            return Err(invalid(&blob, "the tiles do not cover the pyramid"));
        }
        for (i, t) in tiles.iter().enumerate() {
            let inside = (t.offset as usize)
                .checked_add(t.bytes as usize)
                .is_some_and(|e| e <= heights.len())
                && (t.control_offset as usize)
                    .checked_add(t.control_bytes as usize)
                    .is_some_and(|e| e <= control.len());
            if t.index != i as u32 || !inside {
                return Err(invalid(&blob, format!("tile {i} is out of place or range")));
            }
        }
        let text = |at: u32, len: u32| -> Result<Option<String>, LoadError> {
            if at == format::NONE {
                return Ok(None);
            }
            let end = (at as usize)
                .checked_add(len as usize)
                .ok_or_else(|| invalid(&blob, "a layer's texture name range overflows"))?;
            strings
                .get(at as usize..end)
                .and_then(|b| std::str::from_utf8(b).ok())
                .map(|s| Some(s.to_string()))
                .ok_or_else(|| invalid(&blob, "a layer's texture name is out of range"))
        };
        let mut out = Vec::with_capacity(layers.len());
        for l in &layers {
            out.push(CookedTerrainLayer {
                albedo: text(l.albedo_at, l.albedo_len)?,
                normal: text(l.normal_at, l.normal_len)?,
                layer: og_render_data::TerrainLayer {
                    albedo: None,
                    normal: None,
                    color: glam::Vec3::new(l.r, l.g, l.b),
                    roughness: l.roughness,
                    tile: l.tile,
                    triplanar: l.triplanar != 0,
                    normal_strength: l.normal_strength,
                    slope: [l.slope_min, l.slope_max],
                    slope_fade: l.slope_fade,
                    altitude: [l.altitude_min, l.altitude_max],
                    altitude_fade: l.altitude_fade,
                    anti_tiling: l.anti_tiling,
                    height_contrast: l.height_contrast,
                    cover: l.cover,
                    macro_tint: l.macro_tint,
                    macro_color: glam::Vec3::new(l.macro_r, l.macro_g, l.macro_b),
                    macro_relief: l.macro_relief,
                    displacement: l.displacement,
                    cell_variation: l.cell_variation,
                    surface_only: l.surface_only != 0,
                    detail: l.detail,
                    detail_strength: l.detail_strength,
                },
            });
        }
        Ok(CookedTerrain {
            id: id.to_string(),
            layout,
            range: (m.height_min, m.height_max),
            layers: out,
            height_blend: m.height_blend,
            lod: og_render_data::TerrainLod {
                spacing: m.lod_spacing,
                ring: m.lod_ring,
                budget: 0,
                error: 0.0,
            },
            cast_shadows: m.cast_shadows != 0,
            collision: m.collision != 0,
            sea_level: (m.sea != 0).then_some(m.sea_level),
            water: std::sync::Arc::new(water),
            cliffs: std::sync::Arc::new(cliffs),
            steps: (m.steps_min, m.steps_max),
            tiles: std::sync::Arc::new(TerrainTiles {
                rows: tiles,
                heights,
                control,
            }),
        })
    }

    /// Reads and decodes a terrain (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_terrain(&self, id: &str) -> Result<CookedTerrain, LoadError> {
        self.terrain(id, &self.read(id)?)
    }

    /// Decodes an environment map blob: the texels
    /// inflated, the map ready for `RenderScene::add_environment_map`.
    pub fn environment(
        &self,
        id: &str,
        bytes: &[u8],
    ) -> Result<og_render_data::EnvironmentMapData, LoadError> {
        let blob = self.blob::<format::EnvironmentMap>(id, bytes)?;
        let meta = one::<format::EnvironmentMeta>(&blob)?;
        if meta.levels != og_render_data::ENVIRONMENT_MAP_LEVELS {
            return Err(invalid(
                &blob,
                format!(
                    "{} levels; this engine's environment maps have {}",
                    meta.levels,
                    og_render_data::ENVIRONMENT_MAP_LEVELS
                ),
            ));
        }
        if !meta.size.is_power_of_two()
            || meta.size < 16
            || meta.size > og_render_data::ENVIRONMENT_MAP_MAX_SIZE
        {
            return Err(invalid(
                &blob,
                "environment map size must be a power of two between 16 and 2048",
            ));
        }
        let want = og_render_data::EnvironmentMapData::texel_count(meta.size);
        if meta.texel_count as usize != want {
            return Err(invalid(
                &blob,
                format!(
                    "a {}² map holds {want} texels, not {}",
                    meta.size, meta.texel_count
                ),
            ));
        }
        let bytes = og_blob::lz4::decompress(blob.raw("texels")?, want * 4)
            .map_err(|e| invalid(&blob, format!("texels: {e}")))?;
        let texels = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect();
        let sh = table::<format::EnvironmentShRow>(&blob, "irradiance")?;
        if sh.len() != 9 {
            return Err(invalid(
                &blob,
                format!("{} irradiance rows, not 9", sh.len()),
            ));
        }
        if meta.background_size != 0
            && (!meta.background_size.is_power_of_two()
                || meta.background_size > og_render_data::ENVIRONMENT_MAP_MAX_SIZE)
        {
            return Err(invalid(
                &blob,
                "background size must be 0 or a power of two up to 2048",
            ));
        }
        let map = og_render_data::EnvironmentMapData {
            size: meta.size,
            texels,
            irradiance: std::array::from_fn(|k| [sh[k].r, sh[k].g, sh[k].b]),
            sun: og_render_data::EnvironmentSun {
                direction: [meta.sun_x, meta.sun_y, meta.sun_z],
                color: [meta.sun_r, meta.sun_g, meta.sun_b],
                intensity: meta.sun_intensity,
                angular_size: meta.sun_angular_size,
            },
            background_size: meta.background_size,
            background: if meta.background_size != 0 {
                let want = og_render_data::EnvironmentMapData::background_texel_count(
                    meta.background_size,
                );
                let bytes = og_blob::lz4::decompress(blob.raw("background")?, want * 4)
                    .map_err(|e| invalid(&blob, format!("background: {e}")))?;
                bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| u32::from_le_bytes(*b))
                    .collect()
            } else {
                Vec::new()
            },
        };
        map.validate().map_err(|e| invalid(&blob, e))?;
        Ok(map)
    }

    /// Reads and decodes an environment map (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_environment(
        &self,
        id: &str,
    ) -> Result<og_render_data::EnvironmentMapData, LoadError> {
        self.environment(id, &self.read(id)?)
    }
}
