use super::*;

/// An LDtk project (`.ldtk`): one level into a map.
pub fn import_ldtk(
    text: &str,
    settings: &MapSettings,
    known: &dyn Fn(&str) -> bool,
) -> Result<TilemapAsset, String> {
    import_ldtk_with(text, settings, known, &|_| None)
}

/// An LDtk project (`.ldtk`): one level into a map, resolving `.ldtkl` files
/// via `read_file` when `externalLevels` is enabled.
pub fn import_ldtk_with(
    text: &str,
    settings: &MapSettings,
    known: &dyn Fn(&str) -> bool,
    read_file: FileResolver<'_>,
) -> Result<TilemapAsset, String> {
    let j: Value = serde_json::from_str(text).map_err(|e| format!("LDtk JSON: {e}"))?;
    let external_levels = j
        .get("externalLevels")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let levels = j
        .get("levels")
        .and_then(Value::as_array)
        .ok_or("the project has no levels")?;
    let level_stub = match &settings.level {
        Some(id) => levels
            .iter()
            .find(|l| st(l, "identifier") == id)
            .ok_or_else(|| format!("the project has no level '{id}'"))?,
        None => levels.first().ok_or("the project has no levels")?,
    };
    let external_level: Option<Value> = if external_levels
        && level_stub
            .get("layerInstances")
            .and_then(Value::as_array)
            .is_none()
    {
        let rel = st(level_stub, "externalRelPath");
        if rel.is_empty() {
            return Err("the external level has no 'externalRelPath'".into());
        }
        let raw = read_file(rel).ok_or_else(|| {
            format!("LDtk external level file '{rel}' could not be read beside the .ldtk project")
        })?;
        let ltext = std::str::from_utf8(&raw)
            .map_err(|_| format!("LDtk external level '{rel}' is not UTF-8"))?;
        Some(
            serde_json::from_str(ltext)
                .map_err(|e| format!("LDtk external level '{rel}' JSON: {e}"))?,
        )
    } else {
        None
    };
    let level = external_level.as_ref().unwrap_or(level_stub);
    let instances = level
        .get("layerInstances")
        .and_then(Value::as_array)
        .ok_or("the level has no layer instances")?;
    let grid = instances
        .iter()
        .find_map(|l| u(l, "__gridSize"))
        .or_else(|| u(&j, "defaultGridSize"))
        .ok_or("the level's layers name no grid size")? as u32;
    if grid == 0 {
        return Err("the level's grid size must be greater than zero".into());
    }
    let width = need_u(level, "pxWid", "the level")?.div_ceil(grid);
    let height = need_u(level, "pxHei", "the level")?.div_ceil(grid);
    const MAX_MAP_CELLS: usize = 16_777_216;
    let n = (width as usize)
        .checked_mul(height as usize)
        .filter(|&c| c <= MAX_MAP_CELLS)
        .ok_or_else(|| format!("the level's {width}x{height} grid exceeds the cell limit"))?;
    let unit = settings.unit.unwrap_or(1.0);
    let px = unit / grid as f32;
    let solid = if settings.solid.is_empty() {
        vec![1]
    } else {
        settings.solid.clone()
    };
    let defs: Vec<&Value> = j
        .get("defs")
        .and_then(|d| d.get("tilesets"))
        .and_then(Value::as_array)
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let mut map = TilemapAsset {
        orientation: Default::default(),
        width,
        height,
        tile_width_px: grid,
        tile_height_px: grid,
        unit,
        tilesets: Vec::new(),
        layers: Vec::new(),
        objects: Vec::new(),
    };
    // Tileset uid → (index in map.tilesets, columns, grid).
    let mut by_uid: BTreeMap<u64, (u32, u32, u32)> = BTreeMap::new();
    let mut collision_set: Option<u32> = None;
    // LDtk lists the top layer first: draw them in reverse.
    for (z, l) in instances.iter().rev().enumerate() {
        let name = st(l, "__identifier").to_string();
        if u(l, "__gridSize").is_some_and(|g| g as u32 != grid) {
            return Err(format!(
                "layer '{name}' has another grid size than the level's ({grid} px)"
            ));
        }
        let offset = glam::Vec2::new(
            f(l, "__pxTotalOffsetX", 0.0) as f32 * px,
            -(f(l, "__pxTotalOffsetY", 0.0) as f32) * px,
        );
        let visible = l.get("visible").and_then(Value::as_bool).unwrap_or(true);
        let opacity = f(l, "__opacity", 1.0) as f32;
        let ty = st(l, "__type");
        if ty == "Entities" {
            for e in l
                .get("entityInstances")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let p = e.get("px").and_then(Value::as_array);
                let (ex, ey) = (
                    p.and_then(|a| a.first())
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0) as f32,
                    p.and_then(|a| a.get(1))
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0) as f32,
                );
                let (w, h) = (f(e, "width", 0.0) as f32, f(e, "height", 0.0) as f32);
                let pivot = e.get("__pivot").and_then(Value::as_array);
                let (pvx, pvy) = (
                    pivot
                        .and_then(|a| a.first())
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0) as f32,
                    pivot
                        .and_then(|a| a.get(1))
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0) as f32,
                );
                let mut properties = Vec::new();
                let mut name = st(e, "iid").to_string();
                for fi in e
                    .get("fieldInstances")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let key = st(fi, "__identifier").to_string();
                    if let Some(v) = fi.get("__value").and_then(value_text) {
                        if key == "name" {
                            name = v.clone();
                        }
                        properties.push((key, v));
                    }
                }
                map.objects.push(MapObject {
                    name,
                    kind: st(e, "__identifier").to_string(),
                    x: (ex - pvx * w) * px + offset.x,
                    y: -(ey - pvy * h) * px + offset.y,
                    width: w * px,
                    height: h * px,
                    properties,
                });
            }
            continue;
        }
        let key = if ty == "Tiles" {
            "gridTiles"
        } else {
            "autoLayerTiles"
        };
        let tiles = l
            .get(key)
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty());
        if let (Some(tiles), Some(uid)) = (tiles, u(l, "__tilesetDefUid")) {
            let (index, columns, tgrid) = match by_uid.get(&uid) {
                Some(v) => *v,
                None => {
                    let d = defs
                        .iter()
                        .find(|d| u(d, "uid") == Some(uid))
                        .ok_or_else(|| format!("layer '{name}' names tileset {uid}, which the project does not define"))?;
                    let tgrid = need_u(d, "tileGridSize", "a tileset")?;
                    let columns;
                    let r = if let Some(id) = settings
                        .tilesets
                        .get(st(d, "relPath"))
                        .or(settings.tileset.as_ref())
                    {
                        if !known(id) {
                            return Err(format!("LDtk tileset names missing tileset '{id}'"));
                        }
                        columns = need_u(d, "__cWid", "a tileset")?;
                        TilesetRef::Asset(id.clone())
                    } else {
                        let path = st(d, "relPath");
                        let image = settings.textures.get(path).cloned().ok_or_else(|| {
                            format!("LDtk image '{path}' needs an explicit textures binding")
                        })?;
                        columns = need_u(d, "__cWid", "a tileset")?.max(1);
                        let ts = Tileset {
                            texture: image,
                            tile_width: tgrid,
                            tile_height: tgrid,
                            columns,
                            rows: need_u(d, "__cHei", "a tileset")?.max(1),
                            margin: u(d, "padding").unwrap_or(0) as u32,
                            spacing: u(d, "spacing").unwrap_or(0) as u32,
                            filter: Filter::Nearest,
                            tiles: IdMap::new(),
                            terrains: Vec::new(),
                        };
                        TilesetRef::Embedded(ts)
                    };
                    let v = (map.tilesets.len() as u32, columns, tgrid);
                    map.tilesets.push(r);
                    by_uid.insert(uid, v);
                    v
                }
            };
            let mut layer = Layer::new(name.clone(), width, height, z as i32);
            let (pad, spc) = defs
                .iter()
                .find(|d| u(d, "uid") == Some(uid))
                .map(|d| {
                    (
                        u(d, "padding").unwrap_or(0) as u32,
                        u(d, "spacing").unwrap_or(0) as u32,
                    )
                })
                .unwrap_or((0, 0));
            for t in tiles {
                let p = t.get("px").and_then(Value::as_array);
                let (x, y) = (
                    p.and_then(|a| a.first())
                        .and_then(Value::as_u64)
                        .unwrap_or(0) as u32
                        / grid,
                    p.and_then(|a| a.get(1))
                        .and_then(Value::as_u64)
                        .unwrap_or(0) as u32
                        / grid,
                );
                if x >= width || y >= height {
                    continue;
                }
                let id = match u(t, "t") {
                    Some(id) => id as u32,
                    None => {
                        let s = t.get("src").and_then(Value::as_array);
                        let sx = s
                            .and_then(|a| a.first())
                            .and_then(Value::as_u64)
                            .unwrap_or(0) as u32;
                        let sy = s
                            .and_then(|a| a.get(1))
                            .and_then(Value::as_u64)
                            .unwrap_or(0) as u32;
                        let step = tgrid + spc;
                        (sy.saturating_sub(pad) / step) * columns + sx.saturating_sub(pad) / step
                    }
                };
                let fl = u(t, "f").unwrap_or(0);
                let mut c = id + 1;
                if fl & 1 != 0 {
                    c |= FLIP_X;
                }
                if fl & 2 != 0 {
                    c |= FLIP_Y;
                }
                layer.cells[(y * width + x) as usize] = c;
            }
            layer.tileset = index;
            layer.offset = offset;
            layer.opacity = opacity;
            layer.visible = visible;
            map.layers.push(layer);
        }
        if ty == "IntGrid" {
            let csv = l.get("intGridCsv").and_then(Value::as_array);
            if let Some(csv) = csv {
                if csv.len() != n {
                    return Err(format!(
                        "IntGrid layer '{name}' has {} cells, the level {n}",
                        csv.len()
                    ));
                }
                let mut layer = Layer::new(format!("{name}.collision"), width, height, z as i32);
                let mut any = false;
                for (i, v) in csv.iter().enumerate() {
                    if v.as_i64().is_some_and(|v| solid.contains(&v)) {
                        layer.cells[i] = 1;
                        any = true;
                    }
                }
                if any {
                    let index = *collision_set.get_or_insert_with(|| {
                        let mut tiles = IdMap::new();
                        tiles.insert(
                            0,
                            TileDef {
                                collision: Some(Collision::Full),
                                polygons: Vec::new(),
                                anim: None,
                            },
                        );
                        map.tilesets.push(TilesetRef::Embedded(Tileset {
                            texture: String::new(),
                            tile_width: grid,
                            tile_height: grid,
                            columns: 1,
                            rows: 1,
                            margin: 0,
                            spacing: 0,
                            filter: Filter::Nearest,
                            tiles,
                            terrains: Vec::new(),
                        }));
                        map.tilesets.len() as u32 - 1
                    });
                    layer.tileset = index;
                    layer.offset = offset;
                    layer.visible = false;
                    layer.collision = true;
                    map.layers.push(layer);
                }
            }
        }
    }
    Ok(map)
}
