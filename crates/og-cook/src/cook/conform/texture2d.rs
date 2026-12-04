//! Conformance of 2D textures (docs/art.md §2.3, stream A2): every texture
//! a sprite, a flipbook, a tile set or a UI image draws is cooked to the
//! project's art contract. The source image is never written; the pass
//! puts the conformed image in the texture's `Source::conformed`, rewrites
//! the in-memory text of the sheets whose cells it re-lays out, and adds
//! the index texture (and the rotations and the asset's own palette) as
//! sources of their own. og-cook's README (§Art conformance) is the
//! contract of what it writes.
//!
//! Which textures: those a flipbook or a tile set names (cells: its frames
//! or tiles), those a 2D rig, a UI style or a map's own tileset names (a
//! layout the cook cannot move: palette and alpha only), and the textures
//! no such asset names that are 2D by themselves: `kind pixel` in their
//! import settings, or any image in a 2D project (`create { form "2d" }`). An image's
//! import settings may say `conform sprite` or `conform ui` for one the
//! cook would not find (a HUD image of a 3D game), `conform off` to keep
//! it as it is, and `conform { size 32 }` for the cell size it takes.
//!
//! What, in order, per cell: the `Stylise` paint fields in texel space
//! (painted styles); the pixel-art downscale to the contract's cell size
//! (`ArtPixels.spriteSizes`; a tile set's tiles to `ArtPixels.unit` per
//! metre of the width its maps draw a tile, their `unit`, the largest when
//! they differ, else to `ArtPixels.unit`) and 1-bit alpha; the palette
//! (`ArtPalette`); the line (`ArtLine`, inside the cell); the rotations
//! (`ArtPixels.rotation prerotated`). A texture a tile set cuts is its
//! tiles when every flip book that names it (a packed #sheet too) cuts it
//! into the same cells or into blocks of whole tiles.

mod art_layout;
mod cleanedge;
pub(in crate::cook) mod colour;
mod outline;
pub(in crate::cook) mod paint;
pub mod palette;
mod resample;

mod process;

pub(in crate::cook) use art_layout::paint_of;
use art_layout::{Art, Grid, Layout, grid_of, relayout, whole_cells};
use process::run;

use super::super::{Kind, Source, flipbook, look, rig2d, tilemap, ui_packs};
use super::{AssetConform, ConformAction, ConformEntry, ProjectConform, TextureRole};
use crate::look::{LookFile, LookValue as Value};
use og_core::hash::StableHasher;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

use outline::Brush;
use paint::{Paint, Wash};
use palette::{Dither, Palette};

/// A cell of a texture: x, y, width, height in texels.
type Rect = [u32; 4];

/// An RGBA8 image.
#[derive(Clone, Debug, PartialEq)]
struct Rgba {
    w: u32,
    h: u32,
    px: Vec<[u8; 4]>,
}

impl Rgba {
    fn new(w: u32, h: u32) -> Rgba {
        Rgba {
            w,
            h,
            px: vec![[0; 4]; (w * h) as usize],
        }
    }

    fn decode(bytes: &[u8]) -> Result<Rgba, String> {
        let img = super::super::texture::decode(bytes)?;
        Ok(Rgba {
            w: img.width,
            h: img.height,
            px: img.rgba.as_chunks::<4>().0.to_vec(),
        })
    }

    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        self.px[(y * self.w + x) as usize]
    }

    fn crop(&self, r: Rect) -> Rgba {
        let mut out = Rgba::new(r[2], r[3]);
        for y in 0..r[3] {
            for x in 0..r[2] {
                out.px[(y * r[2] + x) as usize] = self.at(r[0] + x, r[1] + y);
            }
        }
        out
    }

    fn blit(&mut self, x0: u32, y0: u32, cell: &Rgba) {
        for y in 0..cell.h {
            for x in 0..cell.w {
                self.px[((y0 + y) * self.w + x0 + x) as usize] = cell.at(x, y);
            }
        }
    }

    /// PNG bytes (the cook decodes them as any source image).
    fn png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let flat: Vec<u8> = self.px.iter().flatten().copied().collect();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(&flat, self.w, self.h, image::ExtendedColorType::Rgba8)
            .expect("an in-memory PNG");
        out
    }
}

use image::ImageEncoder;

/// What a texture is to the 2D conformance.
#[derive(Clone, Debug)]
enum Role {
    /// A sprite drawn whole: one cell, the image.
    Sprite,
    /// A sheet's cells (a flipbook's frames, a tile set's tiles).
    Sheet {
        cells: Vec<Rect>,
        grid: Option<Grid>,
        tiles: bool,
    },
    /// A layout the cook does not move (a UI style's atlas, a 2D rig's
    /// parts, a map's own tileset): palette and alpha only.
    Fixed(String),
}

/// One asset that names a texture.
#[derive(Clone, Debug)]
pub(super) struct Use {
    by: usize,
    kind: UseKind,
    off: bool,
    size: Option<u32>,
    /// A tile set's: the widths in metres its maps draw a tile (their
    /// `unit`), ascending; empty when no map names it.
    metres: Vec<f32>,
}

#[derive(Clone, Debug)]
enum UseKind {
    Flipbook(Box<og_anim::FlipbookSheet>),
    Tileset(Box<og_tilemap::Tileset>),
    Fixed(&'static str),
}

/// The result of conforming one texture.
struct Done {
    image: Rgba,
    layout: Layout,
    /// The colours mapped onto (for the index), with their source: the
    /// contract's palette id, or the asset's own.
    palette: Option<(Palette, Option<String>)>,
    index: Option<Rgba>,
    rotations: Option<(Rgba, Option<Rgba>, (u32, u32))>,
    pixel: bool,
    what: Vec<String>,
}

/// Reads each sheet's own `conform` line and takes it out of its text
/// (its importer does not know it), with or without a look.
pub(super) fn strip_sheets(sources: &mut [Source]) -> BTreeMap<usize, AssetConform> {
    let mut sheet_conform = BTreeMap::new();
    for (i, s) in sources.iter_mut().enumerate() {
        if let Some(rig) = &s.rig2d {
            use crate::cook::source_schemas::media::tiles::TilesetConform;
            if let Some(c) = &rig.conform {
                sheet_conform.insert(
                    i,
                    match c {
                        TilesetConform::Off => AssetConform {
                            off: true,
                            ..Default::default()
                        },
                        TilesetConform::Size { size } => AssetConform {
                            size: Some(*size),
                            ..Default::default()
                        },
                    },
                );
            }
            continue;
        }
        if s.kind == &tilemap::TILESET {
            use crate::cook::source_schemas::media::tiles::{Tileset, TilesetConform};
            let input: Tileset = s.input().expect("checked tileset input");
            if let Some(c) = input.conform {
                sheet_conform.insert(
                    i,
                    match c {
                        TilesetConform::Off => AssetConform {
                            off: true,
                            ..Default::default()
                        },
                        TilesetConform::Size { size } => AssetConform {
                            size: Some(size),
                            ..Default::default()
                        },
                    },
                );
            }
            continue;
        }
        if s.kind == &flipbook::FLIPBOOK {
            use crate::cook::source_schemas::media::tiles::TilesetConform;
            let input: serde_json::Value = s.input().expect("checked sheet input");
            // Flipbook and vfx2d share a native output kind, not an author schema.
            if let Some(value) = input.get("conform").filter(|v| !v.is_null()) {
                let c: TilesetConform =
                    serde_json::from_value(value.clone()).expect("checked conform");
                sheet_conform.insert(
                    i,
                    match c {
                        TilesetConform::Off => AssetConform {
                            off: true,
                            ..Default::default()
                        },
                        TilesetConform::Size { size } => AssetConform {
                            size: Some(size),
                            ..Default::default()
                        },
                    },
                );
            }
        }
    }
    sheet_conform
}

/// Who names which texture: flipbooks, tile sets, 2D rigs, UI styles and
/// maps' own tile sets, by texture id.
pub(super) fn uses(
    sources: &[Source],
    known: &BTreeSet<String>,
    sheet_conform: &BTreeMap<usize, AssetConform>,
    project_off: &ProjectConform,
) -> BTreeMap<String, Vec<Use>> {
    let mut uses: BTreeMap<String, Vec<Use>> = BTreeMap::new();
    // An orthogonal tile fills its map's cell, `unit` wide
    // (`TilemapAsset::tile_size`): the widths each tile set is drawn at.
    let mut metres: BTreeMap<String, Vec<f32>> = BTreeMap::new();
    for map in sources
        .iter()
        .filter(|s| s.error.is_none())
        .filter_map(|s| s.tilemap.as_ref())
    {
        for t in &map.tilesets {
            if let og_tilemap::TilesetRef::Asset(id) = t {
                let m = metres
                    .entry(crate::runtime::asset_id(id).to_string())
                    .or_default();
                if !m.contains(&map.unit) {
                    m.push(map.unit);
                    m.sort_by(f32::total_cmp);
                }
            }
        }
    }
    for (i, s) in sources.iter().enumerate() {
        if s.error.is_some() {
            continue;
        }
        let c = sheet_conform.get(&i);
        let drawn = metres.get(&s.rel);
        let mut add = |id: String, kind: UseKind| {
            uses.entry(id).or_default().push(Use {
                by: i,
                metres: match kind {
                    UseKind::Tileset(_) => drawn.cloned().unwrap_or_default(),
                    _ => Vec::new(),
                },
                kind,
                off: c.is_some_and(|c| c.off) || project_off.off_by(&s.rel).is_some(),
                size: c.and_then(|c| c.size),
            });
        };
        match s.kind {
            k if k == &flipbook::FLIPBOOK => {
                if let Ok(sheet) = flipbook::sheet(s) {
                    add(sheet.texture.clone(), UseKind::Flipbook(Box::new(sheet)));
                }
            }
            k if k == &tilemap::TILESET => {
                if let Some(t) = &s.tileset
                    && !t.texture.is_empty()
                {
                    add(
                        crate::runtime::asset_id(&t.texture).to_string(),
                        UseKind::Tileset(Box::new(t.clone())),
                    );
                }
            }
            k if k == &rig2d::RIG2D => {
                if let Some(prepared) = &s.rig2d {
                    add(
                        prepared.rig.texture.clone(),
                        UseKind::Fixed("a 2D rig's parts"),
                    );
                }
            }
            // A UI style's art is laid out by its pack (nine-slice insets, sizes):
            // palette and alpha only, never resampled to a sprite's cells.
            k if k == &ui_packs::PACK => {
                if let Ok(layer) = ui_packs::pack_layer(s) {
                    for a in layer.assets() {
                        add(
                            crate::runtime::asset_id(a).to_string(),
                            UseKind::Fixed("a UI style"),
                        );
                    }
                }
            }
            k if k == &tilemap::TILEMAP => {
                if s.tilemap.is_none()
                    && let Ok(m) = tilemap::MapSettings::from_input(s.settings.tilemap())
                    && let Ok(map) = tilemap::import(&s.rel, &s.bytes, &m, &|id| known.contains(id))
                {
                    for t in &map.tilesets {
                        if let og_tilemap::TilesetRef::Embedded(t) = t
                            && !t.texture.is_empty()
                        {
                            add(t.texture.clone(), UseKind::Fixed("a map's own tileset"));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    uses
}

/// What the texture `s` is to conformance (docs/art.md §2.3), and its own
/// `conform` line: the one decision the cook and `og inspect art` share
/// (`super::texture_roles`). Its own role wins (`conform ui`, `conform
/// sprite`); then who names it (a UI style, a 2D rig or a map's own tile
/// set: a fixed layout; a flipbook or a tile set: its sheet); then a
/// normal or linear map is data; then in a 2D project, or as pixel art, a
/// sprite; else, in a 3D project with nothing claiming it, a mesh's.
pub(super) fn texture_role(
    s: &Source,
    used: &[Use],
    two_d: bool,
) -> Result<(TextureRole, Option<AssetConform>), String> {
    use crate::cook::source_schemas::world::import::TextureConform;
    let own = s
        .settings
        .texture()
        .and_then(|d| d.conform.as_ref())
        .map(|c| {
            let (off, role, size) = match c {
                TextureConform::Off => (true, None, None),
                TextureConform::Sprite { size } => (false, Some("sprite".into()), *size),
                TextureConform::Ui { size } => (false, Some("ui".into()), *size),
                TextureConform::Auto { size } => (false, None, *size),
            };
            AssetConform {
                off,
                role,
                size,
                line: 0,
            }
        })
        .or_else(|| {
            s.settings.conform_off.then_some(AssetConform {
                off: true,
                ..Default::default()
            })
        });
    let kind = super::super::texture_kind(s).unwrap_or(crate::format::kind::COLOR);
    let role = match own.as_ref().and_then(|c| c.role.as_deref()) {
        Some("ui") => TextureRole::Fixed,
        Some(_) => TextureRole::Sprite,
        None if used.iter().any(|u| matches!(u.kind, UseKind::Fixed(_))) => TextureRole::Fixed,
        None if !used.is_empty() => TextureRole::Sheet,
        None if matches!(
            kind,
            crate::format::kind::NORMAL | crate::format::kind::LINEAR | crate::format::kind::SINGLE
        ) =>
        {
            TextureRole::Data
        }
        None if two_d || kind == crate::format::kind::PIXEL => TextureRole::Sprite,
        None => TextureRole::Mesh,
    };
    Ok((role, own))
}

type SheetText = (usize, Vec<u8>, Arc<Vec<u8>>, u64);

/// Conforms the 2D textures of `sources` to the project's look
/// (`contract`: its id and art blocks), in place. Called once by
/// `cook_project` before planning; returns the report's lines and the
/// textures whose role is the mesh pass's ([`TextureRole::Mesh`]).
pub(in crate::cook) fn conform(
    project_off: &ProjectConform,
    profile: crate::look::Profile,
    assets: &Path,
    sources: &mut Vec<Source>,
    known: &BTreeSet<String>,
    contract: Option<&(String, LookFile)>,
) -> Result<(Vec<ConformEntry>, BTreeSet<String>), String> {
    let two_d = profile == crate::look::Profile::TwoD;
    let sheet_conform = strip_sheets(sources);
    let mut entries = Vec::new();

    let Some((look_id, contract)) = contract else {
        return Ok((entries, BTreeSet::new()));
    };
    let uses = uses(sources, known, &sheet_conform, project_off);
    // The mesh pass's textures, whatever the 2D blocks say.
    let mesh: BTreeSet<String> = sources
        .iter()
        .filter(|s| {
            s.kind == &crate::cook::texture::TEXTURE
                && s.error.is_none()
                && !s.rel.to_ascii_lowercase().ends_with(".ktx2")
        })
        .filter(|s| {
            let used = uses.get(&s.rel).map_or(&[][..], Vec::as_slice);
            matches!(texture_role(s, used, two_d), Ok((TextureRole::Mesh, _)))
        })
        .map(|s| s.rel.clone())
        .collect();
    let Some(look_source) = sources.iter().find(|s| &s.rel == look_id) else {
        return Ok((entries, mesh));
    };
    let full = look::flattened(look_source, assets, &|id| known.contains(id))?;
    let Some(art) = Art::of(&full, contract, assets)? else {
        return Ok((entries, mesh));
    };

    // Each texture: its role, conformed, and what it writes.
    let mut extra: Vec<Source> = Vec::new();
    // A sheet's new text, the conformed image it reads, the look's hash.
    let mut sheet_texts: Vec<SheetText> = Vec::new();
    let mut tilesets = Vec::new();
    let mut flipbooks = Vec::new();
    for i in 0..sources.len() {
        let s = &sources[i];
        if s.kind != &crate::cook::texture::TEXTURE
            || s.error.is_some()
            || s.rel.to_ascii_lowercase().ends_with(".ktx2")
        {
            continue;
        }
        let used: Vec<Use> = uses.get(&s.rel).cloned().unwrap_or_default();
        let (role, own) = match texture_role(s, &used, two_d) {
            Ok(r) => r,
            Err(e) => {
                sources[i].error = Some(e);
                continue;
            }
        };
        let kind = super::super::texture_kind(s).unwrap_or(crate::format::kind::COLOR);
        let data = matches!(
            kind,
            crate::format::kind::NORMAL | crate::format::kind::LINEAR | crate::format::kind::SINGLE
        );
        let role = match role {
            TextureRole::Fixed if own.as_ref().is_some_and(|c| c.role.is_some()) => {
                Some(Role::Fixed("its import settings (conform ui)".into()))
            }
            TextureRole::Fixed => used.iter().find_map(|u| match u.kind {
                UseKind::Fixed(what) => {
                    Some(Role::Fixed(format!("{what} ({})", sources[u.by].rel)))
                }
                _ => None,
            }),
            TextureRole::Sheet => sheet_role(s, &used),
            TextureRole::Sprite => Some(Role::Sprite),
            // The mesh pass's (`conform::mesh`), or data.
            TextureRole::Mesh | TextureRole::Data => None,
        };
        let Some(role) = role else { continue };
        let off_why = if own.as_ref().is_some_and(|c| c.off) {
            Some(format!("conform off (assets/{}.ogt)", s.rel))
        } else if let Some(p) = project_off.off_by(&s.rel) {
            Some(format!("project.ts's conform block: off \"{p}\""))
        } else if let Some(u) = used.iter().find(|u| u.off) {
            Some(match project_off.off_by(&sources[u.by].rel) {
                Some(p) => format!(
                    "{} is off in project.ts's conform block (\"{p}\")",
                    sources[u.by].rel
                ),
                None => format!("conform off in {}", sources[u.by].rel),
            })
        } else if data {
            Some("a normal or linear texture is data, not art: not conformed".into())
        } else {
            None
        };
        if let Some(why) = off_why {
            entries.push(ConformEntry {
                source: s.rel.clone(),
                action: ConformAction::Off,
                what: why,
            });
            continue;
        }
        let bytes = s.conformed.as_deref().map_or(&s.bytes[..], |b| &b[..]);
        let img = match Rgba::decode(bytes) {
            Ok(img) => img,
            Err(_) => continue, // its own cook reports the image
        };
        let size = own
            .as_ref()
            .and_then(|c| c.size)
            .or_else(|| used.iter().find_map(|u| u.size));
        let (size, clash) = match size {
            Some(n) => (Some(n), None),
            None => tile_texels(&art, &role, &used, sources),
        };
        let done = run(&art, &img, &role, size);
        let changed = done.image != img || done.index.is_some() || done.rotations.is_some();
        let base = s.rel.clone();
        let mut what = done.what.clone();
        what.extend(clash.clone());
        let png = Arc::new(done.image.png());
        // Sheets whose cells moved get their text again; every sheet of a
        // conformed texture reads the conformed image.
        if changed {
            for u in &used {
                let text = match &u.kind {
                    UseKind::Flipbook(original) => {
                        let mut sheet = (**original).clone();
                        for f in &mut sheet.frames {
                            if let Some(r) = done.layout.moved(f.rect) {
                                f.rect = r;
                            }
                        }
                        sheet.size = [done.layout.size.0, done.layout.size.1];
                        if sheet != **original {
                            entries.push(ConformEntry {
                                source: sources[u.by].rel.clone(),
                                action: ConformAction::Changed,
                                what: format!(
                                    "its cells follow {base}'s conformed layout ({}x{} texels)",
                                    done.layout.size.0, done.layout.size.1
                                ),
                            });
                        }
                        flipbooks.push((u.by, sheet));
                        sources[u.by].bytes.clone()
                    }
                    UseKind::Tileset(t) => match done.layout.grid {
                        Some(g) if done.layout.size != (img.w, img.h) => {
                            let mut t = (**t).clone();
                            let f = |v: f32, old: u32, new: u32| v * new as f32 / old.max(1) as f32;
                            for d in t.tiles.values_mut() {
                                if let Some(og_tilemap::Collision::Rect { x, y, w, h }) =
                                    &mut d.collision
                                {
                                    *x = f(*x, t.tile_width, g.w);
                                    *w = f(*w, t.tile_width, g.w);
                                    *y = f(*y, t.tile_height, g.h);
                                    *h = f(*h, t.tile_height, g.h);
                                }
                                for p in d.polygons.iter_mut().flatten() {
                                    p[0] = f(p[0], t.tile_width, g.w);
                                    p[1] = f(p[1], t.tile_height, g.h);
                                }
                            }
                            t.tile_width = g.w;
                            t.tile_height = g.h;
                            t.margin = g.mx;
                            t.spacing = g.sx;
                            entries.push(ConformEntry {
                                source: sources[u.by].rel.clone(),
                                action: ConformAction::Changed,
                                what: format!(
                                    "its cells follow {base}'s conformed layout ({}x{} texels)",
                                    done.layout.size.0, done.layout.size.1
                                ),
                            });
                            tilesets.push((u.by, t));
                            sources[u.by].bytes.clone()
                        }
                        _ => sources[u.by].bytes.clone(),
                    },
                    UseKind::Fixed(_) => continue,
                };
                if text != sources[u.by].bytes {
                    entries.push(ConformEntry {
                        source: sources[u.by].rel.clone(),
                        action: ConformAction::Changed,
                        what: format!(
                            "its cells follow {base}'s conformed layout ({}x{} texels)",
                            done.layout.size.0, done.layout.size.1
                        ),
                    });
                }
                sheet_texts.push((u.by, text, png.clone(), art.hash));
            }
        }
        // The extra outputs, as sources of their own.
        let path = s.path.clone();
        let mut push = |rel: String, kind: Kind, bytes: Vec<u8>, pixel: bool| {
            let mut src = Source {
                rel,
                path: path.clone(),
                kind,
                bytes,
                settings: crate::cook::imports::Settings {
                    pixel,
                    ..Default::default()
                },
                hash: 0,
                gltf: None,
                error: None,
                encoded: Default::default(),
                whole: Default::default(),
                model: Default::default(),
                video: None,
                timeline: None,
                motion_action: None,
                strings: None,
                table: None,
                story: None,
                font_pack: None,
                fields: Default::default(),
                fx: None,
                terrains: Default::default(),
                navmesh: None,
                lightmap: None,
                tileset: None,
                tilemap: None,
                animgraph: None,
                flipbook: None,
                rig2d: None,
                scene: None,
                authored_model: None,
                conformed: None,
                fracture: None,
            };
            src.hash = rehash(&src, &[]);
            extra.push(src);
        };
        if let Some(index) = &done.index {
            push(
                format!("{base}#index"),
                &crate::cook::texture::TEXTURE,
                index.png(),
                true,
            );
            what.push(format!("index texture {base}#index"));
        }
        if let Some((pal, None)) = &done.palette
            && done.index.is_some()
        {
            let hex: String = pal
                .rgb
                .iter()
                .map(|c| format!("{:02x}{:02x}{:02x}\n", c[0], c[1], c[2]))
                .collect();
            push(
                format!("{base}#palette"),
                &crate::cook::look::PALETTE,
                hex.into_bytes(),
                false,
            );
            what.push(format!("its own palette {base}#palette"));
        }
        if let Some((rot, rot_index, (sx, sy))) = &done.rotations {
            push(
                format!("{base}#rotations"),
                &crate::cook::texture::TEXTURE,
                rot.png(),
                true,
            );
            let mut w = format!(
                "{} rotations by cleanEdge in {sx}x{sy} cells: {base}#rotations",
                art.rotation_steps
            );
            if let Some(ri) = rot_index {
                push(
                    format!("{base}#rotations-index"),
                    &crate::cook::texture::TEXTURE,
                    ri.png(),
                    true,
                );
                w.push_str(&format!(" (index {base}#rotations-index)"));
            }
            what.push(w);
        }
        let s = &mut sources[i];
        if changed {
            if done.pixel && kind != crate::format::kind::PIXEL {
                what.push("cooks as pixel art (lossless RGBA8, no mips)".into());
                set_pixel_kind(s);
            }
            s.conformed = Some(png);
        }
        s.hash = rehash(
            s,
            &[
                &art.hash.to_le_bytes(),
                format!("{role:?} {size:?}").as_bytes(),
            ],
        );
        entries.push(ConformEntry {
            source: s.rel.clone(),
            action: if changed {
                ConformAction::Changed
            } else {
                ConformAction::Unchanged
            },
            what: if changed {
                what.join("; ")
            } else {
                std::iter::once("meets the contract as it is".to_string())
                    .chain(clash)
                    .collect::<Vec<_>>()
                    .join("; ")
            },
        });
    }
    for (i, t) in tilesets {
        sources[i].tileset = Some(t);
    }
    for (i, sheet) in flipbooks {
        sources[i].flipbook = Some(sheet);
    }
    for (i, text, png, look_hash) in sheet_texts {
        let s = &mut sources[i];
        s.bytes = text;
        s.conformed = Some(png);
        s.hash = rehash(s, &[&look_hash.to_le_bytes()]);
    }
    sources.extend(extra);
    entries.sort_by(|a, b| a.source.cmp(&b.source));
    Ok((entries, mesh))
}

/// A tile sheet's cell size at the contract's density, on the tile's long
/// side: `ArtPixels.unit` texels per metre of the width its maps draw a
/// tile (the largest, with a note, when they differ). `None` off a tile
/// sheet, without `ArtPixels.unit`, or when no map draws it.
fn tile_texels(
    art: &Art,
    role: &Role,
    used: &[Use],
    sources: &[Source],
) -> (Option<u32>, Option<String>) {
    if art.unit <= 0.0 || !matches!(role, Role::Sheet { tiles: true, .. }) {
        return (None, None);
    }
    let Some((t, u)) = used.iter().find_map(|u| match &u.kind {
        UseKind::Tileset(t) if t.tile_width > 0 && !u.metres.is_empty() => Some((t, u)),
        _ => None,
    }) else {
        return (None, None);
    };
    let m = *u.metres.last().expect("not empty");
    let long = f64::from(t.tile_width.max(t.tile_height)) / f64::from(t.tile_width);
    let n = (art.unit * f64::from(m) * long).round().max(1.0) as u32;
    let clash = (u.metres.len() > 1).then(|| {
        format!(
            "maps draw {}'s tiles {} m wide: its tiles take the widest, {m} m",
            sources[u.by].rel,
            u.metres
                .iter()
                .map(f32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )
    });
    (Some(n), clash)
}

/// A sheet texture's role: its cells when every sheet that names it agrees
/// on them, tiles when a tile set is among them (a flip book's frames may
/// span whole tiles); else the whole image as one fixed layout.
fn sheet_role(s: &Source, used: &[Use]) -> Option<Role> {
    let size = Rgba::decode(&s.bytes).ok().map(|i| (i.w, i.h))?;
    let mut cells: Option<(Vec<Rect>, Option<Grid>, bool)> = None;
    // Tile sets first: the cells the others are held to.
    let is_tiles = |u: &&Use| matches!(u.kind, UseKind::Tileset(_));
    for u in used
        .iter()
        .filter(is_tiles)
        .chain(used.iter().filter(|u| !is_tiles(u)))
    {
        let these = match &u.kind {
            UseKind::Flipbook(sheet) => {
                let mut v: Vec<Rect> = Vec::new();
                for f in &sheet.frames {
                    if !v.contains(&f.rect) {
                        v.push(f.rect);
                    }
                }
                let g = grid_of(&v, size);
                (v, g, false)
            }
            UseKind::Tileset(t) => {
                let g = Grid {
                    cols: t.columns,
                    rows: t.rows,
                    w: t.tile_width,
                    h: t.tile_height,
                    mx: t.margin,
                    my: t.margin,
                    sx: t.spacing,
                    sy: t.spacing,
                    right: size.0.saturating_sub(
                        t.margin
                            + t.columns * t.tile_width
                            + t.columns.saturating_sub(1) * t.spacing,
                    ),
                    bottom: size.1.saturating_sub(
                        t.margin + t.rows * t.tile_height + t.rows.saturating_sub(1) * t.spacing,
                    ),
                };
                let v = (0..t.rows)
                    .flat_map(|r| {
                        (0..t.columns).map(move |c| {
                            [
                                t.margin + c * (t.tile_width + t.spacing),
                                t.margin + r * (t.tile_height + t.spacing),
                                t.tile_width,
                                t.tile_height,
                            ]
                        })
                    })
                    .collect();
                (v, Some(g), true)
            }
            UseKind::Fixed(_) => continue,
        };
        match &cells {
            None => cells = Some(these),
            Some(c) if c.0 == these.0 => {}
            // A flip book whose frames are blocks of the tile set's whole
            // tiles (a packed #sheet of one frame): the tiles.
            Some(c) if c.2 && these.0.iter().all(|f| whole_cells(*f, &c.0)) => {}
            Some(_) => {
                return Some(Role::Fixed(
                    "sheets that cut it into different cells".into(),
                ));
            }
        }
    }
    let (cells, grid, tiles) = cells?;
    if cells.is_empty()
        || cells
            .iter()
            .any(|c| c[2] == 0 || c[3] == 0 || c[0] + c[2] > size.0 || c[1] + c[3] > size.1)
    {
        return Some(Role::Fixed("a sheet whose cells leave the image".into()));
    }
    Some(Role::Sheet { cells, grid, tiles })
}

/// The import settings of `s` with `texture { kind pixel }`.
fn set_pixel_kind(s: &mut Source) {
    s.settings.pixel = true;
}

/// A source's hash as the cook takes it (its id, bytes, settings), with
/// `more` after it.
fn rehash(s: &Source, more: &[&[u8]]) -> u64 {
    let mut h = StableHasher::new();
    h.write_str(&s.rel);
    h.write(&s.bytes);
    if let Some(t) = &s.tileset {
        let mut data = Vec::new();
        t.encode(&mut data);
        h.write(&data);
    }
    if let Some(sheet) = &s.flipbook {
        let mut data = Vec::new();
        sheet.encode(&mut data);
        h.write(&data);
    }
    h.write_u64(s.settings.hash());
    if let Some(c) = &s.conformed {
        h.write(c);
    }
    for m in more {
        h.write(m);
    }
    h.finish()
}
