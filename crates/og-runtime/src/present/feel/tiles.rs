//! Flipbook and tilemap loading, tilemap calls and collider state.

use super::*;
use crate::host::wire::{
    FillDesc, FlipMode, FlipbookClipInfo, FlipbookInfo, ResizeDesc, SetTileDesc, TileCell,
    TileLayerInfo, TileObject, TileOrientation, TilemapDesc, TilemapInfo,
};
use og_anim::cooked::BundleAnim;

// ── loading ────────────────────────────────────────────────────────────────

/// The sampling a sheet or tileset states for its texture; it wins over the
/// texture's own (`kind pixel` loads nearest, `filter linear` smooths it).
pub(crate) fn set_filter(eng: &Engine, texture: usize, nearest: bool) {
    let mut rs = eng.render.borrow_mut();
    if let Some(&h) = rs.textures.get(texture) {
        let filter = if nearest {
            og_render::TextureFilter::Nearest
        } else {
            og_render::TextureFilter::Linear
        };
        rs.scene.set_texture_filter(h, filter);
    }
}

pub(crate) fn load_flipbook(eng: &Engine, path: &str) -> Result<FlipbookInfo, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let key = format!("flipbook:{id}");
    if let Some(v) = eng.state.borrow().feel_assets.loaded_sheets.get(&key) {
        return Ok(v.clone());
    }
    let (sheet, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id)?;
        let sheet = bundle
            .flipbook(&id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        (sheet, owner)
    };
    // An `array true` sheet draws from the texture array the cook cut its
    // frames into; any other from regions of its texture.
    let image = if sheet.array {
        let array_id = format!("{id}#array");
        let i = super::assets::load_texture_array_index(eng, &array_id)
            .map_err(|e| format!("{id}: texture array {array_id}: {e}"))?;
        SheetImage::Array(i)
    } else {
        let texture = super::assets::load_texture(eng, &sheet.texture)
            .map_err(|e| format!("{id}: texture {}: {e}", sheet.texture))?;
        set_filter(eng, texture, sheet.filter == og_anim::SheetFilter::Nearest);
        SheetImage::Texture(texture)
    };
    let feel = feel_of(eng)?;
    let mut st = eng.state.borrow_mut();
    let handle = st.feel_assets.mint();
    feel.flipbooks
        .add_sheet(handle, sheet.clone())
        .map_err(|e| format!("{id}: {}", e.reason()))?;
    lock(&feel.sheet_textures).insert(handle, image);
    let clips: Vec<FlipbookClipInfo> = sheet
        .clips
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut events: Vec<(u32, String)> = c.events.clone();
            og_core::sort::sort(&mut events);
            FlipbookClipInfo {
                clip: i as u32,
                name: c.name.clone(),
                frames: c.frames.len() as u32,
                duration: c.duration(),
                mode: match c.mode {
                    og_anim::FlipMode::Loop => FlipMode::Loop,
                    og_anim::FlipMode::PingPong => FlipMode::PingPong,
                    og_anim::FlipMode::Once => FlipMode::Once,
                },
                events: events.into_iter().map(|e| e.1).collect(),
            }
        })
        .collect();
    let first = sheet.frames.first().map_or([0; 4], |f| f.rect);
    let answer = FlipbookInfo {
        sheet: handle,
        texture: match image {
            SheetImage::Texture(t) => super::assets::handle(t),
            SheetImage::Array(_) => 0,
        },
        array: match image {
            SheetImage::Texture(_) => 0,
            SheetImage::Array(a) => super::assets::handle(a),
        },
        clips,
        frames: sheet.frames.len() as u32,
        frame_width: first[2],
        frame_height: first[3],
    };
    st.feel_assets.sheets.insert(handle, (sheet, Some(image)));
    st.feel_assets.loaded_sheets.insert(key, answer.clone());
    drop(st);
    if let Some(b) = owner {
        eng.assets.borrow_mut().flipbook_bundles.insert(handle, b);
    }
    Ok(answer)
}

pub fn og_load_flipbook(world: u32, path: String) -> Result<FlipbookInfo, String> {
    engine(world).and_then(|eng| load_flipbook(&eng, &path))
}

/// A map's tilesets and their textures, loaded, and the map checked
/// against them (terrains, every cell): what drawing and colliders read.
fn build_map(eng: &Engine, id: &str, asset: TilemapAsset) -> Result<Arc<MapAsset>, String> {
    let tilesets = {
        let assets = eng.assets.borrow();
        let mut tilesets = Vec::new();
        for t in &asset.tilesets {
            tilesets.push(Arc::new(match t {
                og_tilemap::TilesetRef::Embedded(t) => t.clone(),
                og_tilemap::TilesetRef::Asset(tid) => {
                    let (b, bundle) = assets
                        .blob(tid)
                        .map_err(|e| format!("{id}: tileset {tid}: {e}"))?;
                    bundle
                        .tileset(tid, b.bytes())
                        .map_err(|e| format!("{id}: tileset {tid}: {e}"))?
                }
            }));
        }
        tilesets
    };
    // Check the terrains and every cell against the tilesets now, not at the first tick.
    MapState::new(&asset, &tilesets).map_err(|e| format!("{id}: {}", e.reason()))?;
    let mut textures = Vec::new();
    for t in &tilesets {
        if t.texture.is_empty() {
            textures.push(None);
            continue;
        }
        let i = super::assets::load_texture(eng, &t.texture)
            .map_err(|e| format!("{id}: texture {}: {e}", t.texture))?;
        set_filter(eng, i, t.filter == og_tilemap::Filter::Nearest);
        textures.push(Some(i));
    }
    Ok(Arc::new(MapAsset {
        asset,
        tilesets,
        textures,
    }))
}

/// What og.load.tilemap and og.tilemap.create answer (TilemapInfo).
fn map_info(handle: u64, asset: &TilemapAsset) -> TilemapInfo {
    let tile = asset.tile_size();
    TilemapInfo {
        map: handle,
        width: asset.width,
        height: asset.height,
        tile_width: tile.x,
        tile_height: tile.y,
        layers: asset
            .layers
            .iter()
            .enumerate()
            .map(|(i, l)| TileLayerInfo {
                name: l.name.clone(),
                index: i as u32,
                z: l.z,
                parallax: l.parallax,
                collision: l.collision,
                collider_layers: l.collider_layers,
                collider_mask: l.collider_mask,
                cell_colliders: l.cell_colliders,
                terrain: l.terrain.clone().unwrap_or_default(),
                visible: l.visible,
                lit: l.lit,
            })
            .collect(),
        objects: asset
            .objects
            .iter()
            .map(|o| TileObject {
                name: o.name.clone(),
                kind: o.kind.clone(),
                position: Vec2::new(o.x, o.y),
                size: Vec2::new(o.width, o.height),
                center: Vec2::new(o.x + o.width / 2.0, o.y - o.height / 2.0),
                properties: o.properties.iter().cloned().collect(),
            })
            .collect(),
        orientation: TileOrientation::parse(asset.orientation.name()).unwrap_or_default(),
    }
}

fn load_tilemap(eng: &Engine, path: &str) -> Result<TilemapInfo, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let key = format!("tilemap:{id}");
    if let Some(v) = eng.state.borrow().feel_assets.loaded_maps.get(&key) {
        return Ok(v.clone());
    }
    let (asset, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id)?;
        let asset = bundle
            .tilemap(&id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        (asset, owner)
    };
    let map = build_map(eng, &id, asset)?;
    let feel = feel_of(eng)?;
    let mut st = eng.state.borrow_mut();
    let handle = st.feel_assets.mint();
    let answer = map_info(handle, &map.asset);
    st.feel_assets.maps.insert(handle, map.clone());
    lock(&feel.tiles).maps.insert(handle, map);
    st.feel_assets.loaded_maps.insert(key, answer.clone());
    drop(st);
    if let Some(b) = owner {
        eng.assets.borrow_mut().tilemap_bundles.insert(handle, b);
    }
    Ok(answer)
}

pub fn og_load_tilemap(world: u32, path: String) -> Result<TilemapInfo, String> {
    engine(world).and_then(|eng| load_tilemap(&eng, &path))
}

// ── tilemap calls ──────────────────────────────────────────────────────────

fn with_live<T>(
    world: u32,
    entity: f64,
    f: impl FnOnce(&mut LiveMap) -> Result<T, String>,
) -> Result<T, String> {
    let eng = engine(world)?;
    let feel = feel_of(&eng)?;
    let mut t = lock(&feel.tiles);
    let live = t
        .live
        .get_mut(&(entity as u64))
        .ok_or_else(|| format!("entity {entity} has no adopted og.Tilemap (og.tilemap adopts a map in the first tick it exists)"))?;
    f(live)
}

fn layer_index(live: &LiveMap, name: &str) -> Result<usize, String> {
    live.state.asset().layer(name).ok_or_else(|| {
        let names: Vec<_> = live
            .state
            .asset()
            .layers
            .iter()
            .map(|l| l.name.as_str())
            .collect();
        format!(
            "the map has no layer '{name}' (its layers: {})",
            names.join(", ")
        )
    })
}

pub fn og_tilemap_set_tile(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let d: SetTileDesc = crate::host::wire::decode(desc, "desc")?;
        if d.entity == 0 {
            return Err("desc.entity is the entity with the og.Tilemap".into());
        }
        with_live(world, d.entity as f64, |live| {
            let layer = layer_index(live, &d.layer)?;
            live.state.set(layer, d.x, d.y, d.tile).map_err(err)?;
            if live.state.asset().layers[layer].collision {
                dirty_cells(live, layer, d.x, d.y, 1, 1);
            }
            Ok(())
        })
    })()
}

pub fn og_tilemap_fill(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let d: FillDesc = crate::host::wire::decode(desc, "desc")?;
        if d.entity == 0 {
            return Err("desc.entity is the entity with the og.Tilemap".into());
        }
        let tiles: &[i32] = match &d.tiles {
            None => &[],
            Some(crate::host::wire::OneOf::A(v) | crate::host::wire::OneOf::B(v)) => v.as_slice(),
        };
        with_live(world, d.entity as f64, |live| {
            let layer = layer_index(live, &d.layer)?;
            live.state
                .fill(layer, d.x, d.y, d.width, tiles)
                .map_err(err)?;
            if live.state.asset().layers[layer].collision {
                dirty_cells(
                    live,
                    layer,
                    d.x,
                    d.y,
                    d.width,
                    (tiles.len() as u32).div_ceil(d.width.max(1)),
                );
            }
            Ok(())
        })
    })()
}

/// Terrain auto-tiling reaches one neighbouring cell; polygon unions also
/// depend on the chunk across each border. Other chunks keep their entities.
fn dirty_cells(live: &mut LiveMap, layer: usize, x: u32, y: u32, width: u32, height: u32) {
    let (nx, ny) = live.state.chunks();
    if nx == 0 || ny == 0 || width == 0 || height == 0 {
        return;
    }
    let halo = live.state.tileset(layer).map_or(1, |t| t.collision_halo())
        * if live.state.asset().orientation == og_tilemap::Orientation::Orthogonal {
            1
        } else {
            2
        };
    for cy in y.saturating_sub(halo) / og_tilemap::CHUNK
        ..=(y.saturating_add(height).saturating_add(halo) / og_tilemap::CHUNK).min(ny - 1)
    {
        for cx in x.saturating_sub(halo) / og_tilemap::CHUNK
            ..=(x.saturating_add(width).saturating_add(halo) / og_tilemap::CHUNK).min(nx - 1)
        {
            live.dirty_chunks
                .insert(layer as u32 * nx * ny + cy * nx + cx);
        }
    }
}

/// Run-time map handles: their own range, numbered by the world's counter.
const RUNTIME_MAPS: u64 = 1 << 33;

/// A TilemapDesc on the wire as an empty map.
fn desc_map(d: &TilemapDesc) -> Result<TilemapAsset, String> {
    let (w, h) = (d.width, d.height);
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 1 << 24 {
        return Err(format!(
            "desc.width x desc.height is {w} x {h}: 1 to 16,777,216 cells"
        ));
    }
    let o = d.orientation.as_str();
    let orientation = og_tilemap::Orientation::named(o).ok_or_else(|| {
        format!("desc.orientation '{o}' is not orthogonal, isometric, staggered, hex or hexFlat")
    })?;
    let tilesets: Vec<og_tilemap::TilesetRef> = d
        .tilesets
        .iter()
        .map(|t| og_tilemap::TilesetRef::Asset(og_bundle::runtime::asset_id(t).to_string()))
        .collect();
    let mut layers: Vec<og_tilemap::Layer> = Vec::new();
    for l in &d.layers {
        let name = l.name.as_str();
        if name.is_empty() || layers.iter().any(|o| o.name == name) {
            return Err(format!(
                "every layer needs a name of its own ('{name}' is empty or taken)"
            ));
        }
        let mut layer = og_tilemap::Layer::new(name, w, h, l.z);
        layer.tileset = l.tileset;
        layer.terrain = (!l.terrain.is_empty()).then(|| l.terrain.clone());
        layer.collision = l.collision;
        layer.collider_layers = l.collider_layers;
        layer.collider_mask = l.collider_mask;
        layer.cell_colliders = l.cell_colliders;
        layer.visible = l.visible;
        layers.push(layer);
    }
    let asset = TilemapAsset {
        orientation,
        width: w,
        height: h,
        tile_width_px: d.tile_pixel_width,
        tile_height_px: d.tile_pixel_height,
        unit: d.tile_size,
        tilesets,
        layers,
        objects: Vec::new(),
    };
    asset.validate().map_err(err)?;
    Ok(asset)
}

pub fn og_tilemap_create(world: u32, desc: Option<&[u8]>) -> Result<TilemapInfo, String> {
    (|| {
        let eng = engine(world)?;
        let feel = feel_of(&eng)?;
        let asset = desc_map(&crate::host::wire::decode(desc, "desc")?)?;
        let map = build_map(&eng, "og.tilemap.create", asset)?;
        let mut t = lock(&feel.tiles);
        t.next_runtime += 1;
        let handle = RUNTIME_MAPS | t.next_runtime;
        t.maps.insert(handle, map.clone());
        t.runtime.insert(handle);
        drop(t);
        let answer = map_info(handle, &map.asset);
        eng.state.borrow_mut().feel_assets.maps.insert(handle, map);
        eng.assets.borrow_mut().made(
            "TilemapAsset",
            handle,
            "og.tilemap.create",
            &[desc.unwrap_or_default()],
        );
        Ok(answer)
    })()
}

/// `og.tilemap.destroy`: frees a map og.tilemap.create made. A snapshot
/// that holds it still does: a restore makes it again.
pub fn og_tilemap_destroy(world: u32, map: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let feel = feel_of(&eng)?;
    let h = map as u64;
    if h & RUNTIME_MAPS == 0 || !lock(&feel.tiles).maps.contains_key(&h) {
        return Err(format!(
            "{map} is not a map og.tilemap.create made (or it was destroyed); a loaded map goes with its bundle (og.load.release)"
        ));
    }
    crate::world::assets::refuse_named(&eng, "og.tilemap.destroy", "map", &["TilemapAsset"], &[h])?;
    let mut t = lock(&feel.tiles);
    t.maps.remove(&h);
    t.runtime.remove(&h);
    drop(t);
    eng.state.borrow_mut().feel_assets.maps.remove(&h);
    Ok(())
}

/// How many maps an engine holds.
#[cfg(test)]
pub(crate) fn live_maps(world: u32) -> usize {
    engine(world)
        .and_then(|eng| feel_of(&eng))
        .map_or(0, |feel| lock(&feel.tiles).maps.len())
}

pub fn og_tilemap_resize(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let feel = feel_of(&eng)?;
        let d: ResizeDesc = crate::host::wire::decode(desc, "desc")?;
        let handle = d.map;
        let (w, h) = (d.width, d.height);
        let clamp = |n: i32| n.clamp(-(1 << 24), 1 << 24);
        let (dx, dy) = (clamp(d.x), clamp(d.y));
        let mut t = lock(&feel.tiles);
        let old = t
            .maps
            .get(&handle)
            .cloned()
            .ok_or_else(|| format!("desc.map {handle} is not a loaded or created map"))?;
        let asset = old.asset.resized(w, h, dx, dy).map_err(err)?;
        // Every placed copy first, so a refusal leaves them all as they were.
        let mut states = Vec::new();
        for (&k, live) in t.live.iter().filter(|(_, l)| l.map == handle) {
            states.push((k, live.state.resize(&asset, dx, dy).map_err(err)?));
        }
        for (k, state) in states {
            let live = t.live.get_mut(&k).expect("listed above");
            live.state = state;
            live.dirty = true;
        }
        let map = Arc::new(MapAsset {
            asset,
            tilesets: old.tilesets.clone(),
            textures: old.textures.clone(),
        });
        if !t.runtime.contains(&handle) {
            t.originals.insert(handle, old);
        }
        t.runtime.insert(handle);
        t.maps.insert(handle, map.clone());
        drop(t);
        let mut st = eng.state.borrow_mut();
        let info = map_info(handle, &map.asset);
        for v in st.feel_assets.loaded_maps.values_mut() {
            if v.map == handle {
                *v = info.clone();
            }
        }
        st.feel_assets.maps.insert(handle, map);
        Ok(())
    })()
}

pub fn og_tilemap_neighbours(
    world: u32,
    map: f64,
    x: u32,
    y: u32,
) -> Vec<crate::host::wire::TileCell> {
    let cells = engine(world)
        .and_then(|eng| feel_of(&eng))
        .ok()
        .and_then(|feel| lock(&feel.tiles).maps.get(&(map as u64)).cloned())
        .map(|m| og_tilemap::neighbours(&m.asset, x, y))
        .unwrap_or_default();
    cells
        .iter()
        .map(|&(x, y)| TileCell { x, y, inside: true })
        .collect::<Vec<_>>()
}

pub fn og_tilemap_get_tile(world: u32, entity: f64, layer: String, x: u32, y: u32) -> i32 {
    with_live(world, entity, |live| {
        Ok(live.state.get(layer_index(live, &layer)?, x, y))
    })
    .unwrap_or(-1)
}

fn resolve_map_and_matrix(world: u32, entity: f64) -> Option<(Arc<TilemapAsset>, Mat4, Mat4)> {
    let eng = engine(world).ok()?;
    let feel = feel_of(&eng).ok()?;
    let bits = entity as u64;
    let e = Entity::from_bits(bits);
    let t = lock(&feel.tiles);
    if let Some(live) = t.live.get(&bits) {
        return Some((
            Arc::new(live.state.asset().clone()),
            live.world_from_local,
            live.local_from_world,
        ));
    }
    // Tick-0 fallback before og.tilemap system has adopted the entity.
    let tilemap_layout = eng.state.borrow().layouts.get("og.Tilemap").cloned()?;
    let (map_handle, world_from_local) = with_world(
        &eng,
        |ctx| {
            let tid = ctx.id_by_name("og.Tilemap")?;
            let row: record::Tilemap = tilemap_layout
                .read(&ctx.get_bytes(e, tid)?)
                .map_err(invalid)?;
            let mat = ctx.matrix_world(e)?;
            Ok((row.map, mat))
        },
        |w| {
            let tid = w.id_by_name("og.Tilemap")?;
            let row: record::Tilemap = tilemap_layout
                .read(&w.get_bytes(e, tid)?)
                .map_err(invalid)?;
            let mat = w.matrix_world(e)?;
            Ok((row.map, mat))
        },
    )
    .ok()?;
    let asset = t.maps.get(&map_handle)?;
    Some((
        Arc::new(asset.asset.clone()),
        world_from_local,
        world_from_local.inverse(),
    ))
}

pub fn og_tilemap_cell_at(world: u32, entity: f64, point: &[u8]) -> crate::host::wire::TileCell {
    let p: Vec3 = crate::host::wire::decode(Some(point), "point").unwrap_or_default();
    let cell = resolve_map_and_matrix(world, entity).and_then(|(asset, _, inv)| {
        let local = inv.transform_point3(p);
        og_tilemap::world_to_cell(&asset, local.truncate())
    });
    match cell {
        Some((x, y)) => TileCell { x, y, inside: true },
        None => TileCell {
            x: 0,
            y: 0,
            inside: false,
        },
    }
}

pub fn og_tilemap_cell_center(world: u32, entity: f64, x: u32, y: u32) -> glam::Vec3 {
    resolve_map_and_matrix(world, entity)
        .map(|(asset, wmat, _)| {
            let c = og_tilemap::cell_center(&asset, x, y);
            wmat.transform_point3(c.extend(0.0))
        })
        .unwrap_or(Vec3::ZERO)
}

// ── the og.tilemap system ──────────────────────────────────────────────────

fn encode_value(l: &Layout, v: &Value) -> og_core::Result<Vec<u8>> {
    l.encode(None, Some(v))
        .map_err(|e| Error::new(ErrorKind::Invalid, e))
}

/// A collider entity's packed components.
type Spawn = Vec<(SchemaId, Vec<u8>)>;

/// The 3D host needs closed one-metre-deep prisms, including authored
/// concavities. This triangulation is never used by the 2D host.
fn chunk_prisms(polygons: Vec<(bool, Vec<Vec2>)>) -> og_physics::MeshDesc {
    let mut mesh = og_physics::MeshDesc::default();
    for (_, mut polygon) in polygons.into_iter().filter(|(owned, _)| *owned) {
        let area: f32 = polygon
            .iter()
            .zip(polygon.iter().cycle().skip(1))
            .map(|(a, b)| a.perp_dot(*b))
            .sum();
        if area < 0.0 {
            polygon.reverse();
        }
        let base = mesh.positions.len() as u32;
        for p in &polygon {
            mesh.positions.extend([p.extend(-0.5), p.extend(0.5)]);
        }
        let flat: Vec<_> = polygon
            .iter()
            .flat_map(|p| [f64::from(p.x), f64::from(p.y)])
            .collect();
        for t in og_shape::generators::earcut::earcut(&flat, &[])
            .as_chunks::<3>()
            .0
        {
            let (a, b, c) = (
                base + t[0] as u32 * 2,
                base + t[1] as u32 * 2,
                base + t[2] as u32 * 2,
            );
            mesh.indices.extend([[a + 1, b + 1, c + 1], [a, c, b]]);
        }
        for i in 0..polygon.len() as u32 {
            let a = base + 2 * i;
            let b = base + 2 * ((i + 1) % polygon.len() as u32);
            mesh.indices.extend([[a, b, b + 1], [a, b + 1, a + 1]]);
        }
    }
    mesh
}

pub(super) fn tilemap_system(
    ctx: &mut SystemContext<'_>,
    tiles: &Mutex<TileShared>,
    r: &Records,
    physics: &og_physics::PhysicsSystem,
    profile: u32,
) -> og_core::Result<()> {
    let mut rows = Vec::new();
    for a in ctx.query(0)? {
        rows.extend_from_slice(a.entities());
    }
    let mut t = lock(tiles);
    let mut seen = BTreeSet::new();
    let mut gone: Vec<u64> = Vec::new();
    for e in rows {
        let key = e.to_bits();
        let row: record::Tilemap = r
            .tilemap
            .1
            .read(&ctx.get_bytes(e, r.tilemap.0)?)
            .map_err(invalid)?;
        let tr: record::Transform = r
            .transform
            .1
            .read(&ctx.get_bytes(e, r.transform.0)?)
            .map_err(invalid)?;
        let map = row.map;
        let Some(asset) = t.maps.get(&map).cloned() else {
            continue;
        };
        seen.insert(key);
        let world_from_local = ctx.matrix_world(e).unwrap_or_else(|_| {
            Mat4::from_scale_rotation_translation(tr.scale, tr.quaternion, tr.position)
        });
        let local_from_world = world_from_local.inverse();
        let collision = row.collision;
        let layers = row.collider_layers;
        let friction = row.friction;
        let fresh = t.live.get(&key).is_none_or(|l| l.map != map);
        if fresh {
            let old = t.live.remove(&key).map(|l| l.colliders).unwrap_or_default();
            gone.extend(old.into_iter().map(|c| c.0));
            let state = MapState::new(&asset.asset, &asset.tilesets)?;
            t.live.insert(
                key,
                LiveMap {
                    map,
                    state,
                    colliders: Vec::new(),
                    dirty_chunks: BTreeSet::new(),
                    world_from_local,
                    local_from_world,
                    collision,
                    layers,
                    friction,
                    dirty: true,
                },
            );
        }
        let live = t.live.get_mut(&key).expect("inserted above");
        // Colliders live under the map's Parent link. Translation, rotation,
        // scale and ancestors move them without replacing any entities.
        live.world_from_local = world_from_local;
        live.local_from_world = local_from_world;
        if live.collision != collision || live.layers != layers || live.friction != friction {
            live.collision = collision;
            live.layers = layers;
            live.friction = friction;
            live.dirty = true;
        }
    }
    let dropped: Vec<u64> = t
        .live
        .keys()
        .filter(|k| !seen.contains(k))
        .copied()
        .collect();
    for k in dropped {
        gone.extend(
            t.live
                .remove(&k)
                .map(|l| l.colliders.into_iter().map(|c| c.0).collect::<Vec<_>>())
                .unwrap_or_default(),
        );
    }
    let mut spawns: Vec<(u64, u32, Spawn)> = Vec::new();
    // The generated meshes the colliders built now name.
    let mut meshes: BTreeSet<u64> = BTreeSet::new();
    let rebuilt = t
        .live
        .values()
        .any(|l| l.dirty || !l.dirty_chunks.is_empty())
        || !gone.is_empty();
    for (&key, live) in t
        .live
        .iter_mut()
        .filter(|(_, l)| l.dirty || !l.dirty_chunks.is_empty())
    {
        let mut dirty = std::mem::take(&mut live.dirty_chunks);
        let (nx, ny) = live.state.chunks();
        if live.dirty {
            dirty.extend(0..live.state.asset().layers.len() as u32 * nx * ny);
        }
        live.colliders.retain(|&(e, chunk)| {
            if live.dirty || dirty.contains(&chunk) {
                gone.push(e);
                false
            } else {
                true
            }
        });
        live.dirty = false;
        if !live.collision {
            continue;
        }
        for chunk in dirty {
            let layer = (chunk / (nx * ny)) as usize;
            let cell = chunk % (nx * ny);
            let desc = &live.state.asset().layers[layer];
            let layers = if desc.collider_layers == 0 {
                live.layers
            } else {
                desc.collider_layers
            };
            let mask = if desc.collider_mask == 0 {
                u32::MAX
            } else {
                desc.collider_mask
            };
            if desc.cell_colliders
                && live.state.asset().orientation != og_tilemap::Orientation::Orthogonal
            {
                let asset = live.state.asset();
                let ts = live.state.tileset(layer);
                let base_size = asset.tile_size();
                let eps = base_size.min_element() * 1e-5;
                for (x, y, polygons) in
                    og_tilemap::chunk_cell_polygons(&live.state, layer, cell % nx, cell / nx)
                {
                    let pure_full = live.state.tile(layer, x, y).is_some_and(|(tile, _, _)| {
                        ts.is_some_and(|t| {
                            t.collision(tile) == Some(og_tilemap::Collision::Full)
                                && t.tiles.get(&tile).is_none_or(|d| d.polygons.is_empty())
                        })
                    });
                    if pure_full {
                        let c = og_tilemap::cell_center(asset, x, y) + desc.offset;
                        let mut size = base_size;
                        let (shape, tj) = match asset.orientation {
                            og_tilemap::Orientation::Hexagonal { flat: false } => (
                                og_physics::SHAPE_HEXAGON,
                                json!({ "position": { "x": c.x, "y": c.y, "z": 0.0 } }),
                            ),
                            og_tilemap::Orientation::Hexagonal { flat: true } => {
                                size = Vec2::new(size.y, size.x);
                                let q = std::f32::consts::FRAC_1_SQRT_2;
                                (
                                    og_physics::SHAPE_HEXAGON,
                                    json!({
                                        "position": { "x": c.x, "y": c.y, "z": 0.0 },
                                        "quaternion": { "x": 0.0, "y": 0.0, "z": q, "w": q },
                                    }),
                                )
                            }
                            _ => (
                                og_physics::SHAPE_DIAMOND,
                                json!({ "position": { "x": c.x, "y": c.y, "z": 0.0 } }),
                            ),
                        };
                        let cj = json!({
                            "shape": shape,
                            "size": { "x": size.x, "y": size.y, "z": 1.0 },
                            "friction": live.friction,
                            "layers": layers,
                            "mask": mask,
                        });
                        spawns.push((
                            key,
                            chunk,
                            vec![
                                (r.transform.0, encode_value(&r.transform.1, &tj)?),
                                (r.collider.0, encode_value(&r.collider.1, &cj)?),
                                (
                                    r.parent.0,
                                    encode_value(&r.parent.1, &json!({ "entity": key }))?,
                                ),
                            ],
                        ));
                        continue;
                    }
                    let owned: Vec<(bool, Vec<Vec2>)> =
                        polygons.into_iter().map(|p| (true, p)).collect();
                    let (handle, shape) = if profile == og_physics::PROFILE_2D {
                        let outline = og_tilemap::polygon_outline(&owned, eps, layers, mask);
                        if outline.segments.is_empty() {
                            continue;
                        }
                        let mesh = og_physics::PolylineDesc {
                            positions: outline.positions.iter().map(|p| p.extend(0.0)).collect(),
                            segments: outline.segments,
                        };
                        let handle = og_physics::GENERATED_MESH
                            | (mesh.content_hash() & (og_physics::GENERATED_MESH - 1));
                        physics.set_polyline(handle, mesh)?;
                        (handle, og_physics::SHAPE_POLYLINE)
                    } else {
                        let mesh = chunk_prisms(owned);
                        if mesh.indices.is_empty() {
                            continue;
                        }
                        let handle = og_physics::generated_mesh_handle(&mesh);
                        physics.set_mesh(handle, mesh)?;
                        (handle, og_physics::SHAPE_TRIMESH)
                    };
                    meshes.insert(handle);
                    let cj = json!({
                        "shape": shape,
                        "mesh": handle,
                        "friction": live.friction,
                        "layers": layers,
                        "mask": mask,
                    });
                    spawns.push((
                        key,
                        chunk,
                        vec![
                            (r.transform.0, encode_value(&r.transform.1, &json!({}))?),
                            (r.collider.0, encode_value(&r.collider.1, &cj)?),
                            (
                                r.parent.0,
                                encode_value(&r.parent.1, &json!({ "entity": key }))?,
                            ),
                        ],
                    ));
                }
                continue;
            }
            let (handle, shape) = if profile == og_physics::PROFILE_2D {
                let outline = og_tilemap::chunk_outline(
                    &live.state,
                    layer,
                    cell % nx,
                    cell / nx,
                    live.layers,
                );
                if outline.segments.is_empty() {
                    continue;
                }
                let mesh = og_physics::PolylineDesc {
                    positions: outline.positions.iter().map(|p| p.extend(0.0)).collect(),
                    segments: outline.segments,
                };
                let handle = og_physics::GENERATED_MESH
                    | (mesh.content_hash() & (og_physics::GENERATED_MESH - 1));
                physics.set_polyline(handle, mesh)?;
                (handle, og_physics::SHAPE_POLYLINE)
            } else {
                let mesh = chunk_prisms(og_tilemap::chunk_polygons(
                    &live.state,
                    layer,
                    cell % nx,
                    cell / nx,
                ));
                if mesh.indices.is_empty() {
                    continue;
                }
                let handle = og_physics::generated_mesh_handle(&mesh);
                physics.set_mesh(handle, mesh)?;
                (handle, og_physics::SHAPE_TRIMESH)
            };
            meshes.insert(handle);
            let cj = json!({ "shape": shape, "mesh": handle,
                    "friction": live.friction, "layers": layers, "mask": mask });
            spawns.push((
                key,
                chunk,
                vec![
                    (r.transform.0, encode_value(&r.transform.1, &json!({}))?),
                    (r.collider.0, encode_value(&r.collider.1, &cj)?),
                    (
                        r.parent.0,
                        encode_value(&r.parent.1, &json!({ "entity": key }))?,
                    ),
                ],
            ));
        }
    }
    if rebuilt {
        // Generated meshes no collider names any more leave physics: those
        // of the colliders that stay (a map not rebuilt, or restored) are
        // read from their og.Collider, the rest were just built.
        let gone_set: BTreeSet<u64> = gone.iter().copied().collect();
        for live in t.live.values() {
            for &(c, _) in &live.colliders {
                let e = Entity::from_bits(c);
                if gone_set.contains(&c) || !ctx.is_alive(e) {
                    continue;
                }
                let mesh = r
                    .collider
                    .1
                    .read::<record::Collider>(&ctx.get_bytes(e, r.collider.0)?)
                    .map_err(|e| Error::new(ErrorKind::Invalid, e))?
                    .mesh;
                if mesh & og_physics::GENERATED_MESH != 0 {
                    meshes.insert(mesh);
                }
            }
        }
        for unused in t.generated.difference(&meshes).copied().collect::<Vec<_>>() {
            physics.remove_mesh(unused);
        }
        t.generated = meshes;
    }
    for g in gone {
        let e = Entity::from_bits(g);
        if ctx.is_alive(e) {
            ctx.despawn(e)?;
            queued_structural();
        }
    }
    for (key, chunk, comps) in spawns {
        let e = ctx.spawn_bytes(comps)?;
        queued_structural();
        if let Some(live) = t.live.get_mut(&key) {
            live.colliders.push((e.to_bits(), chunk));
        }
    }
    Ok(())
}

/// og.tilemap's state: every adopted map's placement and edits, then (only
/// while a map made or resized at run time exists) a trailer
/// (og_ecs::trailer): section 1 those maps whole, section 2 the create
/// counter.
pub(super) struct TileBlock(pub(super) Arc<Mutex<TileShared>>, pub(super) u32);

const RUNTIME_SECTION: u16 = 1;
const COUNTER_SECTION: u16 = 2;

impl StateBlock for TileBlock {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |out: &mut Vec<u8>| {
            let t = lock(&self.0);
            out.extend_from_slice(&(t.live.len() as u32).to_le_bytes());
            for (k, l) in &t.live {
                out.extend_from_slice(&k.to_le_bytes());
                out.extend_from_slice(&l.map.to_le_bytes());
                for x in l.world_from_local.to_cols_array() {
                    out.extend_from_slice(&x.to_le_bytes());
                }
                out.extend_from_slice(&(l.collision as u32 | (l.dirty as u32) << 1).to_le_bytes());
                out.extend_from_slice(&l.layers.to_le_bytes());
                out.extend_from_slice(&l.friction.to_le_bytes());
                out.extend_from_slice(&(l.colliders.len() as u32).to_le_bytes());
                for (c, chunk) in &l.colliders {
                    out.extend_from_slice(&c.to_le_bytes());
                    out.extend_from_slice(&chunk.to_le_bytes());
                }
                out.extend_from_slice(&(l.dirty_chunks.len() as u32).to_le_bytes());
                for chunk in &l.dirty_chunks {
                    out.extend_from_slice(&chunk.to_le_bytes());
                }
                let mut s = Vec::new();
                l.state.encode(&mut s);
                put_bytes(out, &s);
            }
            if t.runtime.is_empty() && t.next_runtime == 0 {
                return;
            }
            let mut maps = Vec::new();
            maps.extend_from_slice(&(t.runtime.len() as u32).to_le_bytes());
            for h in &t.runtime {
                maps.extend_from_slice(&h.to_le_bytes());
                let mut a = Vec::new();
                if let Some(m) = t.maps.get(h) {
                    m.asset.encode(&mut a);
                }
                put_bytes(&mut maps, &a);
            }
            og_ecs::trailer::write(
                out,
                &[
                    (RUNTIME_SECTION, maps),
                    (COUNTER_SECTION, t.next_runtime.to_le_bytes().to_vec()),
                ],
            );
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn Any + Send>> {
        let (maps, originals) = {
            let t = lock(&self.0);
            (t.maps.clone(), t.originals.clone())
        };
        let (saved, made, next_runtime) = read_saved(bytes)?;
        let mut runtime: Vec<(u64, Arc<MapAsset>)> = Vec::new();
        for (h, asset) in made {
            // The map this session has, when it is the saved one.
            let have = maps.get(&h).filter(|m| m.asset == asset).cloned();
            let map = match have {
                Some(m) => m,
                None => {
                    let eng = engine(self.1).map_err(|e| Error::new(ErrorKind::NotFound, e))?;
                    build_map(&eng, "og.tilemap state block", asset)
                        .map_err(|e| Error::new(ErrorKind::NotFound, e))?
                }
            };
            runtime.push((h, map));
        }
        let mut live = IdMap::new();
        for (key, map, world_from_local, flags, layers, friction, colliders, dirty_chunks, s) in
            saved
        {
            // The map as the save saw it: its own copy of a run-time map, a
            // resized map as loaded, or this session's.
            let asset = runtime
                .iter()
                .find(|(h, _)| *h == map)
                .map(|(_, m)| m)
                .or_else(|| originals.get(&map))
                .or_else(|| maps.get(&map))
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::NotFound,
                        format!("og.tilemap state block: map {map} is not loaded in this engine"),
                    )
                })?;
            let state = MapState::decode(&asset.asset, &asset.tilesets, s)?;
            live.insert(
                key,
                LiveMap {
                    map,
                    state,
                    colliders,
                    dirty_chunks,
                    world_from_local,
                    local_from_world: world_from_local.inverse(),
                    collision: flags & 1 != 0,
                    layers,
                    friction,
                    dirty: flags & 2 != 0,
                },
            );
        }
        Ok(Box::new(LiveMaps(live, runtime, next_runtime)))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let LiveMaps(live, runtime, next) = decoded
            .map(|d| *d.downcast::<LiveMaps>().expect("decoded by TileBlock"))
            .unwrap_or_else(|| LiveMaps(IdMap::new(), Vec::new(), 0));
        let mut t = lock(&self.0);
        // A resized loaded map the save does not hold goes back to its load.
        let back: Vec<u64> = t
            .originals
            .keys()
            .filter(|h| !runtime.iter().any(|(r, _)| r == *h))
            .copied()
            .collect();
        let mut maps: Vec<(u64, Arc<MapAsset>)> = Vec::new();
        for h in back {
            if let Some(m) = t.originals.remove(&h) {
                maps.push((h, m));
            }
        }
        t.runtime = runtime.iter().map(|(h, _)| *h).collect();
        t.next_runtime = next;
        maps.extend(runtime);
        for (h, m) in &maps {
            t.maps.insert(*h, m.clone());
        }
        t.live = live;
        drop(t);
        if let Ok(eng) = engine(self.1)
            && let Ok(mut st) = eng.state.try_borrow_mut()
        {
            for (h, m) in maps {
                st.feel_assets.maps.insert(h, m);
            }
        }
    }

    /// Per og.Tilemap entity its `map` (placement,
    /// collider entities, its cells' saved bytes). A loaded map's handle
    /// is an asset handle (a value); a map made at run time is named by
    /// its asset's bytes instead, since its handle is og.tilemap.create's
    /// own counter (left out, as is the counter). The run-time maps no
    /// entity uses are global, as their assets' bytes in handle order.
    fn form(&self, bytes: &[u8]) -> og_core::Result<og_core::block_form::BlockForm> {
        use og_core::block_form::{BlockForm, Field, Record, Records};
        let (saved, made, _) = read_saved(bytes)?;
        let asset_bytes = |a: &TilemapAsset| {
            let mut v = Vec::new();
            a.encode(&mut v);
            v
        };
        let mut out = Records::default();
        for (key, map, world_from_local, flags, layers, friction, colliders, dirty_chunks, cells) in
            &saved
        {
            let mut rec = Record::new(*key, "map");
            rec = match made.iter().find(|(h, _)| h == map) {
                Some((_, a)) => rec.field("runtimeMap", Field::of(&asset_bytes(a))),
                None => rec.field("map", Field::of(map)),
            };
            out.entities.push(
                rec.field(
                    "origin",
                    Field::of(&world_from_local.w_axis.truncate().to_array()),
                )
                .field("matrix", Field::of(&world_from_local.to_cols_array()))
                .field("collision", Field::of(&(flags & 1 != 0)))
                .field("dirty", Field::of(&(flags & 2 != 0)))
                .field("layers", Field::of(layers))
                .field("friction", Field::of(friction))
                .field(
                    "colliders",
                    Field::Entities(colliders.iter().map(|c| c.0).collect()),
                )
                .field(
                    "colliderChunks",
                    Field::of(&colliders.iter().map(|c| c.1).collect::<Vec<_>>()),
                )
                .field("dirtyChunks", Field::of(dirty_chunks))
                .field("state", Field::of(cells)),
            );
        }
        let unused: Vec<Vec<u8>> = made
            .iter()
            .filter(|(h, _)| !saved.iter().any(|s| s.1 == *h))
            .map(|(_, a)| asset_bytes(a))
            .collect();
        out.global.push(("runtimeMaps".into(), Field::of(&unused)));
        Ok(BlockForm::Entities(out))
    }

    /// Each live map's origin is its entity's og.Transform.position: it
    /// moves with a root, as the Transform does (so the map does not
    /// rebuild its colliders, which the shift moved too).
    fn shift(&mut self, s: &og_ecs::Shift) {
        let mut t = lock(&self.0);
        for (k, l) in t.live.iter_mut() {
            let pos = s.moved_of(*k, l.world_from_local.w_axis.truncate());
            l.world_from_local.w_axis = pos.extend(1.0);
            l.local_from_world = l.world_from_local.inverse();
        }
    }

    fn extract_entities(&self, entities: &[Entity]) -> og_core::Result<Vec<(Entity, Vec<u8>)>> {
        let t = lock(&self.0);
        let mut out = Vec::new();
        for &e in entities {
            let Some(l) = t.live.get(&e.to_bits()) else {
                continue;
            };
            let mut buf = Vec::new();
            buf.extend_from_slice(&l.map.to_le_bytes());
            for x in l.world_from_local.to_cols_array() {
                buf.extend_from_slice(&x.to_le_bytes());
            }
            buf.extend_from_slice(&(l.collision as u32 | (l.dirty as u32) << 1).to_le_bytes());
            buf.extend_from_slice(&l.layers.to_le_bytes());
            buf.extend_from_slice(&l.friction.to_le_bytes());
            let mut s = Vec::new();
            l.state.encode(&mut s);
            put_bytes(&mut buf, &s);
            out.push((e, buf));
        }
        Ok(out)
    }

    fn restore_entities(&mut self, rows: &[(Entity, Vec<u8>)]) -> og_core::Result<()> {
        let mut t = lock(&self.0);
        for (e, bytes) in rows {
            let mut r = Reader::new(bytes, "og.tilemap entity state");
            let map = r.u64()?;
            let mut cols = [0.0f32; 16];
            for c in &mut cols {
                *c = r.f32()?;
            }
            let world_from_local = Mat4::from_cols_array(&cols);
            let flags = r.u32()?;
            let layers = r.u32()?;
            let friction = r.f32()?;
            let state_bytes = r.sized()?;
            r.finish()?;
            let asset = t
                .originals
                .get(&map)
                .or_else(|| t.maps.get(&map))
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::NotFound,
                        format!("og.tilemap entity state: map {map} is not loaded in this engine"),
                    )
                })?;
            let state = MapState::decode(&asset.asset, &asset.tilesets, state_bytes)?;
            let mut dirty_chunks = BTreeSet::new();
            let cw = asset.asset.width.div_ceil(16);
            let ch = asset.asset.height.div_ceil(16);
            for chunk in 0..cw.saturating_mul(ch) {
                dirty_chunks.insert(chunk);
            }
            t.live.insert(
                e.to_bits(),
                LiveMap {
                    map,
                    state,
                    colliders: Vec::new(),
                    dirty_chunks,
                    world_from_local,
                    local_from_world: world_from_local.inverse(),
                    collision: flags & 1 != 0,
                    layers,
                    friction,
                    dirty: true,
                },
            );
        }
        Ok(())
    }
}

struct LiveMaps(IdMap<u64, LiveMap>, Vec<(u64, Arc<MapAsset>)>, u64);

/// One adopted map as saved: its entity, map handle, world matrix, flags,
/// layers, friction, collider entities and its MapState's bytes.
type Saved<'a> = (
    u64,
    u64,
    Mat4,
    u32,
    u32,
    f32,
    Vec<(u64, u32)>,
    BTreeSet<u32>,
    &'a [u8],
);

/// The adopted maps, the maps made at run time (handle, asset) and the
/// create counter.
type SavedBlock<'a> = (Vec<Saved<'a>>, Vec<(u64, TilemapAsset)>, u64);

/// The block's bytes as saved, nothing built: the adopted maps, the maps
/// made at run time (handle, asset) and the create counter.
fn read_saved(bytes: &[u8]) -> og_core::Result<SavedBlock<'_>> {
    let mut r = Reader::new(bytes, "og.tilemap state block");
    let n = r.u32()?;
    let mut saved: Vec<Saved> = Vec::new();
    for _ in 0..n {
        let key = r.u64()?;
        let map = r.u64()?;
        let mut cols = [0.0f32; 16];
        for c in &mut cols {
            *c = r.f32()?;
        }
        let world_from_local = Mat4::from_cols_array(&cols);
        let flags = r.u32()?;
        let layers = r.u32()?;
        let friction = r.f32()?;
        let colliders = (0..r.u32()?)
            .map(|_| Ok((r.u64()?, r.u32()?)))
            .collect::<og_core::Result<Vec<_>>>()?;
        let dirty_chunks = (0..r.u32()?)
            .map(|_| r.u32())
            .collect::<og_core::Result<BTreeSet<_>>>()?;
        saved.push((
            key,
            map,
            world_from_local,
            flags,
            layers,
            friction,
            colliders,
            dirty_chunks,
            r.sized()?,
        ));
    }
    let mut made = Vec::new();
    let mut next_runtime = 0;
    for (tag, body) in og_ecs::trailer::read(TILEMAP_SYSTEM, r.rest())? {
        let mut b = Reader::new(body, "og.tilemap state block");
        match tag {
            RUNTIME_SECTION => {
                for _ in 0..b.u32()? {
                    let h = b.u64()?;
                    made.push((h, TilemapAsset::decode(b.sized()?)?));
                }
                b.finish()?;
            }
            COUNTER_SECTION => {
                next_runtime = b.u64()?;
                b.finish()?;
            }
            // A later section this engine does not know: skipped.
            _ => {}
        }
    }
    Ok((saved, made, next_runtime))
}
