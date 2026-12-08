//! Tilesets and tilemaps: checked TS declarations, Tiled `.tmj` maps and
//! LDtk `.ldtk` projects into the `og.Tileset` and `og.Tilemap` blobs.
//!
//! The importers make an [`og_tilemap::TilemapAsset`] (native only: they
//! live behind the `cook` feature and never reach the wasm runtime); the
//! blob is the same whatever the source.

use super::{CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, stamp};
use crate::format::{self, *};
use crate::runtime::asset_id;
use og_blob::BlobWriter;
use og_core::IdMap;
use og_tilemap::{
    Collision, FLIP_DIAGONAL, FLIP_X, FLIP_Y, Filter, Layer, MapObject, Orientation, TILE_MASK,
    TileAnim, TileDef, TilemapAsset, Tileset, TilesetRef,
};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;

mod external;
pub use external::{
    FileResolver, import, import_ldtk, import_ldtk_with, import_tiled, import_tiled_with,
    import_with, references, references_with, tiled_unread,
};

/// The `tilemap { ... }` block of a map's import settings.
#[derive(Clone, Debug, Default)]
pub struct MapSettings {
    /// World units per tile width (default 1).
    pub unit: Option<f32>,
    /// LDtk: the level to import, by identifier (default the first).
    pub level: Option<String>,
    /// LDtk: the IntGrid values that are solid (default 1).
    pub solid: Vec<i64>,
    /// Every tileset of the map replaced by this cooked tileset ID.
    pub tileset: Option<String>,
    /// Source path as written in an external map to a checked TS tileset ID.
    pub tilesets: BTreeMap<String, String>,
    /// Embedded image paths as written in the map to checked texture IDs.
    pub textures: BTreeMap<String, String>,
}

impl MapSettings {
    pub fn from_input(
        input: Option<&crate::cook::source_schemas::world::import::Tilemap>,
    ) -> Result<MapSettings, String> {
        let Some(d) = input else {
            return Ok(Self::default());
        };
        Ok(Self {
            unit: d.unit,
            level: d.level.clone(),
            solid: d.solid.clone(),
            tileset: d.tileset.as_ref().map(|r| r.id.clone()),
            tilesets: d
                .tilesets
                .iter()
                .map(|(k, v)| (k.clone(), v.id.clone()))
                .collect(),
            textures: d
                .textures
                .iter()
                .map(|(k, v)| (k.clone(), v.id.clone()))
                .collect(),
        })
    }

    pub fn describe(&self) -> String {
        format!("{:?}", self)
    }
}

/// `rel` (a path in a file at asset id `base`) as an asset id: relative to
/// `base`'s directory, `.` and `..` resolved.
pub fn resolve(base: &str, rel: &str) -> String {
    let rel = rel.replace('\\', "/");
    let mut parts: Vec<&str> = if rel.starts_with('/') {
        Vec::new()
    } else {
        base.rsplit_once('/')
            .map_or(Vec::new(), |(d, _)| d.split('/').collect())
    };
    for p in rel.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    asset_id(&parts.join("/")).to_string()
}

// ── cooking ──────────────────────────────────────────────────────────────

/// A checked declaration becomes native fields directly.
pub(crate) fn declaration(
    input: super::source_schemas::media::tiles::Tileset,
) -> Result<Tileset, String> {
    use super::source_schemas::media::{clips::Filter as F, tiles as a};
    let mut t = Tileset {
        texture: input.texture.map_or_else(String::new, |r| r.id),
        tile_width: input.tile_width,
        tile_height: input.tile_height,
        columns: input.columns,
        rows: input.rows,
        margin: input.margin,
        spacing: input.spacing,
        filter: match input.filter {
            None | Some(F::Nearest) => Filter::Nearest,
            Some(F::Linear) => Filter::Linear,
        },
        tiles: input
            .tiles
            .into_iter()
            .map(|(id, tile)| {
                (
                    id,
                    TileDef {
                        collision: tile.collision.map(|c| match c {
                            a::Collision::Full => Collision::Full,
                            a::Collision::Rect { x, y, w, h } => Collision::Rect { x, y, w, h },
                        }),
                        polygons: tile.polygons,
                        anim: tile.animation.map(|a| TileAnim {
                            frames: a.frames,
                            durations: a.durations,
                        }),
                    },
                )
            })
            .collect(),
        terrains: input
            .terrains
            .into_iter()
            .map(|tr| og_tilemap::Terrain {
                name: tr.name,
                mode: match tr.mode {
                    a::TerrainMode::Blob47 => og_tilemap::TerrainMode::Blob47,
                    a::TerrainMode::Bitmask16 => og_tilemap::TerrainMode::Bitmask16,
                },
                rules: tr.rules,
                default: tr.default,
                edge_filled: tr.edge_filled.unwrap_or(true),
            })
            .collect(),
    };
    t.validate().map_err(|e| e.to_string())?;
    // Preserve full-tile rectangle normalization used by merged collision runs.
    for d in t.tiles.values_mut() {
        if let Some(Collision::Rect { x, y, w, h }) = d.collision
            && x <= 0.0
            && y <= 0.0
            && x + w >= t.tile_width as f32
            && y + h >= t.tile_height as f32
        {
            d.collision = Some(Collision::Full);
        }
    }
    Ok(t)
}

/// Checked cells already use the runtime's packed cell representation: zero is
/// empty and tile IDs are one-based, with the two supported flip bits retained.
pub(crate) fn map_declaration(
    input: super::source_schemas::media::tiles::Tilemap,
) -> Result<TilemapAsset, String> {
    use super::source_schemas::media::tiles::Orientation as O;
    let map = TilemapAsset {
        orientation: match input.orientation {
            None | Some(O::Orthogonal) => Orientation::Orthogonal,
            Some(O::Isometric) => Orientation::Isometric,
            Some(O::Staggered) => Orientation::Staggered,
            Some(O::Hex) => Orientation::Hexagonal { flat: false },
            Some(O::HexFlat) => Orientation::Hexagonal { flat: true },
        },
        width: input.width,
        height: input.height,
        tile_width_px: input.tile_width,
        tile_height_px: input.tile_height,
        unit: input.unit.unwrap_or(1.0),
        tilesets: input
            .tilesets
            .into_iter()
            .map(|r| TilesetRef::Asset(r.id))
            .collect(),
        layers: input
            .layers
            .into_iter()
            .map(|mut l| {
                if let Some(palette) = l.palette.take() {
                    l.cells = l
                        .cells
                        .iter()
                        .map(|&v| {
                            palette.get(v as usize).copied().ok_or_else(|| {
                                format!(
                                    "layer '{}': cell value {v} is past its palette's {} entries",
                                    l.name,
                                    palette.len()
                                )
                            })
                        })
                        .collect::<Result<_, _>>()?;
                }
                Ok(l)
            })
            .collect::<Result<Vec<_>, String>>()?
            .into_iter()
            .enumerate()
            .map(|(i, l)| Layer {
                name: l.name,
                tileset: l.tileset,
                cells: l.cells,
                terrain: l.terrain,
                parallax: l.parallax.unwrap_or([1.0; 2]).into(),
                offset: l.offset.unwrap_or([0.0; 2]).into(),
                opacity: l.opacity.unwrap_or(1.0),
                visible: l.visible.unwrap_or(true),
                collision: l.collision.unwrap_or(false),
                collider_layers: l.collider_layers.unwrap_or(0),
                collider_mask: l.collider_mask.unwrap_or(0),
                cell_colliders: l.cell_colliders.unwrap_or(false),
                repeat_x: l.repeat_x.unwrap_or(false),
                repeat_y: l.repeat_y.unwrap_or(false),
                z: l.z.unwrap_or(i as i32),
                lit: l.lit.unwrap_or(true),
            })
            .collect(),
        objects: input
            .objects
            .into_iter()
            .map(|o| MapObject {
                name: o.name,
                kind: o.kind,
                x: o.x,
                y: o.y,
                width: o.width.unwrap_or(0.0),
                height: o.height.unwrap_or(0.0),
                properties: o.properties.into_iter().collect(),
            })
            .collect(),
    };
    map.validate().map_err(|e| e.to_string())?;
    Ok(map)
}

/// A tileset into its blob; the texture must be an asset.
pub fn cook_tileset(
    t: &Tileset,
    known: &dyn Fn(&str) -> bool,
    stamp: u64,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    t.validate().map_err(|e| CookError(e.to_string()))?;
    if !t.texture.is_empty() && !known(asset_id(&t.texture)) {
        return Err(CookError(format!(
            "the tileset's texture '{}' is not under assets/",
            t.texture
        )));
    }
    let mut data = Vec::new();
    t.encode(&mut data);
    let mut w = BlobWriter::new(format::Tileset::type_hash(), stamp);
    w.table(
        "meta",
        &[TilesetMeta {
            data_bytes: data.len() as u32,
        }],
        row_hash::<TilesetMeta>(),
    )
    .raw("data", data, 16);
    let note = format!(
        "{}x{} tiles of {}x{} px, {} terrain(s), {} animated",
        t.columns,
        t.rows,
        t.tile_width,
        t.tile_height,
        t.terrains.len(),
        t.tiles.values().filter(|d| d.anim.is_some()).count()
    );
    Ok((w.finish(), vec![note]))
}

/// A map source into its blob.
pub fn cook_tilemap(map: &TilemapAsset, stamp: u64) -> Result<(Vec<u8>, Vec<String>), CookError> {
    map.validate().map_err(|e| CookError(e.to_string()))?;
    let note = format!(
        "{}x{} cells, {} layer(s), {} object(s), {} tileset(s)",
        map.width,
        map.height,
        map.layers.len(),
        map.objects.len(),
        map.tilesets.len()
    );
    Ok((encode(map, stamp), vec![note]))
}

/// The `og.Tilemap` blob of a map.
pub fn encode(map: &TilemapAsset, stamp: u64) -> Vec<u8> {
    let mut strings: Vec<u8> = Vec::new();
    let mut s = |text: &str| -> (u32, u32) {
        let o = strings.len() as u32;
        strings.extend_from_slice(text.as_bytes());
        (o, text.len() as u32)
    };
    let mut layers = Vec::new();
    let mut cells: Vec<u8> = Vec::new();
    let mut offset = 0u32;
    for l in &map.layers {
        let (no, nl) = s(&l.name);
        let (to, tl) = l.terrain.as_deref().map_or((0, 0), &mut s);
        let mut flags = 0;
        for (on, bit) in [
            (l.visible, layer_flag::VISIBLE),
            (l.collision, layer_flag::COLLISION),
            (l.repeat_x, layer_flag::REPEAT_X),
            (l.repeat_y, layer_flag::REPEAT_Y),
            (l.terrain.is_some(), layer_flag::TERRAIN),
            (!l.lit, layer_flag::UNLIT),
            (l.cell_colliders, layer_flag::CELL_COLLIDERS),
        ] {
            if on {
                flags |= bit;
            }
        }
        layers.push(MapLayerRow {
            name_offset: no,
            name_len: nl,
            tileset: l.tileset,
            terrain_offset: to,
            terrain_len: tl,
            parallax_x: l.parallax.x,
            parallax_y: l.parallax.y,
            offset_x: l.offset.x,
            offset_y: l.offset.y,
            opacity: l.opacity,
            flags,
            z: l.z,
            cell_offset: offset,
            collider_layers: l.collider_layers,
            collider_mask: l.collider_mask,
        });
        for c in &l.cells {
            cells.extend_from_slice(&c.to_le_bytes());
        }
        offset += l.cells.len() as u32;
    }
    let mut objects = Vec::new();
    let mut props = Vec::new();
    for o in &map.objects {
        let (no, nl) = s(&o.name);
        let (ko, kl) = s(&o.kind);
        let first = props.len() as u32;
        for (k, v) in &o.properties {
            let (a, b) = s(k);
            let (c, d) = s(v);
            props.push(MapPropRow {
                key_offset: a,
                key_len: b,
                value_offset: c,
                value_len: d,
            });
        }
        objects.push(MapObjectRow {
            name_offset: no,
            name_len: nl,
            kind_offset: ko,
            kind_len: kl,
            x: o.x,
            y: o.y,
            width: o.width,
            height: o.height,
            prop_first: first,
            prop_count: o.properties.len() as u32,
        });
    }
    let mut embedded = Vec::new();
    let tilesets: Vec<MapTilesetRow> = map
        .tilesets
        .iter()
        .map(|t| match t {
            TilesetRef::Asset(id) => {
                let (o, l) = s(id);
                MapTilesetRow {
                    embedded: 0,
                    offset: o,
                    len: l,
                }
            }
            TilesetRef::Embedded(t) => {
                let o = embedded.len() as u32;
                t.encode(&mut embedded);
                let l = embedded.len() as u32 - o;
                MapTilesetRow {
                    embedded: 1,
                    offset: o,
                    len: l,
                }
            }
        })
        .collect();
    let meta = TilemapMeta {
        width: map.width,
        height: map.height,
        tile_width_px: map.tile_width_px,
        tile_height_px: map.tile_height_px,
        unit: map.unit,
        layer_count: layers.len() as u32,
        object_count: objects.len() as u32,
        tileset_count: tilesets.len() as u32,
        prop_count: props.len() as u32,
    };
    let mut w = BlobWriter::new(format::Tilemap::type_hash(), stamp);
    w.table("meta", &[meta], row_hash::<TilemapMeta>())
        .table("layers", &layers, row_hash::<MapLayerRow>())
        .raw("cells", cells, 16)
        .table("objects", &objects, row_hash::<MapObjectRow>())
        .table("props", &props, row_hash::<MapPropRow>())
        .table("tilesets", &tilesets, row_hash::<MapTilesetRow>())
        .raw("embedded", embedded, 4)
        .raw("strings", strings, 4);
    // G2-6: an optional section, so an orthogonal map cooks as before and
    // the type hash is unchanged.
    if map.orientation != Orientation::Orthogonal {
        w.raw(
            "orientation",
            map.orientation.code().to_le_bytes().to_vec(),
            4,
        );
    }
    w.finish()
}

pub(crate) static TILESET: KindDef = KindDef {
    name: "tileset",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_tileset,
};

fn plan_tileset<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let t = s.tileset.as_ref().expect("checked tileset");
    if !t.texture.is_empty() && !cx.known.contains(t.texture.as_str()) {
        state.early_errors.push((
            s.rel.clone(),
            "tileset",
            format!("tileset texture '{}' is missing", t.texture),
        ));
        return;
    }
    let st = stamp(&[Area::Data], &[b"tileset", &hash, t.texture.as_bytes()]);
    outs.push((
        s.rel.clone(),
        format::Tileset::NAME,
        st,
        Box::new(TilesetJob(t)),
    ));
}

/// A tile set's one output.
struct TilesetJob<'a>(&'a Tileset);

impl Job for TilesetJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let Exec { known, .. } = ex;
        cook_tileset(self.0, &|id| known.contains(id), p.stamp)
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(self.0.texture.as_bytes(), false)
    }
}

pub(crate) static TILEMAP: KindDef = KindDef {
    name: "tilemap",
    extensions: &["tmj", "tmx", "ldtk"],
    by_content: false,
    streams: false,
    plan: plan_tilemap,
};

fn read_sibling(source_path: &std::path::Path, assets_dir: &std::path::Path, rel: &str) -> Option<Vec<u8>> {
    let rel_path = std::path::Path::new(rel);
    if rel_path.is_absolute() {
        return None;
    }
    let candidate = source_path.parent()?.join(rel_path);
    let canon_root = std::fs::canonicalize(assets_dir).ok()?;
    let canon = std::fs::canonicalize(&candidate).ok()?;
    if !canon.starts_with(&canon_root) {
        return None;
    }
    std::fs::read(&canon).ok()
}

fn plan_tilemap<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let Cx {
        known, assets_dir, ..
    } = *cx;
    let PlanState { early_errors, .. } = state;
    match MapSettings::from_input(s.settings.tilemap()) {
        Ok(m) => {
            let refs = if let Some(map) = &s.tilemap {
                map.tilesets
                    .iter()
                    .filter_map(|r| match r {
                        TilesetRef::Asset(id) => Some(format!("{id}={}", known.contains(id))),
                        TilesetRef::Embedded(_) => None,
                    })
                    .collect()
            } else {
                references_with(
                    &s.rel,
                    &s.bytes,
                    &m,
                    &|id| known.contains(id),
                    &|rel| read_sibling(&s.path, assets_dir, rel),
                )
            };
            let st = stamp(
                &[Area::Data],
                &[
                    b"tilemap",
                    &hash,
                    m.describe().as_bytes(),
                    refs.join("\n").as_bytes(),
                ],
            );
            outs.push((
                s.rel.clone(),
                format::Tilemap::NAME,
                st,
                Box::new(TilemapJob(s, m, assets_dir.to_path_buf())),
            ));
        }
        Err(e) => early_errors.push((s.rel.clone(), "tilemap", e)),
    }
}

/// A map's one output.
struct TilemapJob<'a>(&'a Source, MapSettings, std::path::PathBuf);

impl Job for TilemapJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let TilemapJob(s, m, assets_dir) = self;
        let Exec { known, .. } = ex;
        let imported;
        let map = if let Some(map) = &s.tilemap {
            map
        } else {
            imported = import_with(
                &s.rel,
                &s.bytes,
                m,
                &|id| known.contains(id),
                &|rel| read_sibling(&s.path, assets_dir, rel),
            )
            .map_err(CookError)?;
            &imported
        };
        cook_tilemap(map, p.stamp)
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&TILESET, &TILEMAP];
