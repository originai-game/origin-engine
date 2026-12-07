use super::*;

/// A Tiled map's orientation, refused where the engine's layout differs.
fn tiled_orientation(j: &Value) -> Result<Orientation, String> {
    let o = st(j, "orientation");
    match o {
        "orthogonal" => Ok(Orientation::Orthogonal),
        "isometric" => Ok(Orientation::Isometric),
        "staggered" if st(j, "staggeraxis") == "y" && st(j, "staggerindex") == "odd" => {
            Ok(Orientation::Staggered)
        }
        "staggered" => Err(format!(
            "the staggered map staggers the {} {}: the engine's staggered maps stagger the odd rows (stagger axis y, index odd); set them in Map > Map Properties",
            st(j, "staggerindex"),
            if st(j, "staggeraxis") == "x" {
                "columns"
            } else {
                "rows"
            }
        )),
        "hexagonal" => {
            let flat = st(j, "staggeraxis") == "x";
            let side = u(j, "hexsidelength").unwrap_or(0);
            let across = if flat {
                u(j, "tilewidth")
            } else {
                u(j, "tileheight")
            }
            .unwrap_or(0);
            if st(j, "staggerindex") != "odd" || side * 2 != across {
                return Err(format!(
                    "the hexagonal map staggers {} {} with sides of {side} px: the engine's hex maps stagger the odd {} with sides half the tile's {} ({} px); set them in Map > Map Properties",
                    st(j, "staggerindex"),
                    if flat { "columns" } else { "rows" },
                    if flat { "columns" } else { "rows" },
                    if flat { "width" } else { "height" },
                    across / 2
                ));
            }
            Ok(Orientation::Hexagonal { flat })
        }
        _ => Err(format!(
            "the map's orientation is '{o}': orthogonal, isometric, staggered and hexagonal Tiled maps are supported"
        )),
    }
}

/// Tiled's `properties: [{name, type, value}]` by name.
fn tiled_props(v: &Value) -> BTreeMap<String, Value> {
    v.get("properties")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| {
            Some((
                p.get("name")?.as_str()?.to_string(),
                p.get("value")?.clone(),
            ))
        })
        .collect()
}

/// Tiled's `properties: [{name, type, value}]` as written: each custom
/// property's name, its Tiled type and its value.
fn tiled_custom(v: &Value) -> Vec<(&str, &str, &Value)> {
    v.get("properties")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p.get("name")?.as_str()?, st(p, "type"), p.get("value")?)))
        .collect()
}

/// The children of a Tiled layer or tileset under `k`, as a slice.
fn tiled_list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or(&[])
}

fn base64(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0;
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return Err("the layer's base64 data has a character outside base64".into()),
        };
        buf = buf << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Ok(out)
}

// ── Tiled ────────────────────────────────────────────────────────────────

struct TiledTileset {
    firstgid: u32,
    index: u32,
    count: u32,
}

fn tiled_embedded(t: &Value, name: &str, settings: &MapSettings) -> Result<Tileset, String> {
    let what = format!("embedded tileset '{name}'");
    let columns = need_u(t, "columns", &what)?.max(1);
    let count = need_u(t, "tilecount", &what)?;
    let mut ts = Tileset {
        texture: {
            let image = st(t, "image");
            if image.is_empty() {
                return Err(format!(
                    "{what} has no single image (image collections are not supported)"
                ));
            }
            settings.textures.get(image).cloned().ok_or_else(|| {
                format!("{what}: image '{image}' needs an explicit textures binding")
            })?
        },
        tile_width: need_u(t, "tilewidth", &what)?,
        tile_height: need_u(t, "tileheight", &what)?,
        columns,
        rows: count.div_ceil(columns).max(1),
        margin: u(t, "margin").unwrap_or(0) as u32,
        spacing: u(t, "spacing").unwrap_or(0) as u32,
        filter: Filter::Nearest,
        tiles: IdMap::new(),
        terrains: Vec::new(),
    };
    for tile in t
        .get("tiles")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let id = need_u(tile, "id", &what)?;
        let mut def = TileDef::default();
        if tiled_props(tile).get("solid").and_then(Value::as_bool) == Some(true) {
            def.collision = Some(Collision::Full);
        }
        for o in tile
            .get("objectgroup")
            .and_then(|g| g.get("objects"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (x, y, w, h) = (
                f(o, "x", 0.0) as f32,
                f(o, "y", 0.0) as f32,
                f(o, "width", 0.0) as f32,
                f(o, "height", 0.0) as f32,
            );
            let points: Vec<[f32; 2]> = if let Some(polygon) =
                o.get("polygon").and_then(Value::as_array)
            {
                polygon
                    .iter()
                    .map(|p| [f(p, "x", 0.0) as f32, f(p, "y", 0.0) as f32])
                    .collect()
            } else if o.get("ellipse").and_then(Value::as_bool) == Some(true) && w > 0.0 && h > 0.0
            {
                // Cook-only tessellation; the runtime receives just edges.
                (0..64)
                    .map(|i| {
                        let a = i as f32 * std::f32::consts::TAU / 64.0;
                        [(1.0 + a.cos()) * w * 0.5, (1.0 + a.sin()) * h * 0.5]
                    })
                    .collect()
            } else if w > 0.0 && h > 0.0 {
                vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
            } else {
                return Err(format!(
                    "{what}: collision objects must be closed polygons, ellipses or boxes"
                ));
            };
            let angle = (f(o, "rotation", 0.0) as f32).to_radians();
            let (sin, cos) = angle.sin_cos();
            def.polygons.push(
                points
                    .into_iter()
                    .map(|[px, py]| [x + cos * px - sin * py, y + sin * px + cos * py])
                    .collect(),
            );
        }
        if let Some(frames) = tile.get("animation").and_then(Value::as_array) {
            let mut a = TileAnim {
                frames: Vec::new(),
                durations: Vec::new(),
            };
            for fr in frames {
                a.frames.push(need_u(fr, "tileid", &what)?);
                a.durations.push(f(fr, "duration", 100.0) as f32 / 1000.0);
            }
            if !a.frames.is_empty() {
                def.anim = Some(a);
            }
        }
        if def != TileDef::default() {
            ts.tiles.insert(id, def);
        }
    }
    ts.validate().map_err(|e| format!("{what}: {e}"))?;
    Ok(ts)
}

/// A Tiled JSON map (`.tmj`: orthogonal, isometric, staggered with odd
/// rows shifted, or hexagonal with odd rows or columns shifted and sides
/// half a tile; finite, uncompressed layer data).
pub fn import_tiled(
    text: &str,
    settings: &MapSettings,
    known: &dyn Fn(&str) -> bool,
) -> Result<TilemapAsset, String> {
    let j: Value = serde_json::from_str(text).map_err(|e| format!("Tiled JSON: {e}"))?;
    let orientation = tiled_orientation(&j)?;
    if j.get("infinite").and_then(Value::as_bool) == Some(true) {
        return Err(
            "the map is infinite: untick Map > Map Properties > Infinite in Tiled and save again"
                .into(),
        );
    }
    let width = need_u(&j, "width", "the map")?;
    let height = need_u(&j, "height", "the map")?;
    let tw = need_u(&j, "tilewidth", "the map")?;
    let th = need_u(&j, "tileheight", "the map")?;
    let unit = settings.unit.unwrap_or(1.0);
    let px = unit / tw.max(1) as f32; // world units per pixel
    let mut map = TilemapAsset {
        orientation,
        width,
        height,
        tile_width_px: tw,
        tile_height_px: th,
        unit,
        tilesets: Vec::new(),
        layers: Vec::new(),
        objects: Vec::new(),
    };
    let mut sets: Vec<TiledTileset> = Vec::new();
    for t in j
        .get("tilesets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let firstgid = need_u(t, "firstgid", "a tileset")?;
        let source = st(t, "source");
        let (r, count) = if !source.is_empty() {
            let id = settings.tilesets.get(source).or(settings.tileset.as_ref()).ok_or_else(|| format!(
                "the map's tileset '{source}' needs an explicit bindTileset to a checked TS tileset ID"
            ))?;
            if !known(id) {
                return Err(format!(
                    "the map's tileset '{source}' names missing tileset '{id}'"
                ));
            }
            (TilesetRef::Asset(id.clone()), u32::MAX)
        } else {
            let name = st(t, "name").to_string();
            let ts = tiled_embedded(t, &name, settings)?;
            let c = ts.count();
            (TilesetRef::Embedded(ts), c)
        };
        sets.push(TiledTileset {
            firstgid,
            index: map.tilesets.len() as u32,
            count,
        });
        map.tilesets.push(r);
    }
    sets.sort_by_key(|s| s.firstgid);
    let mut tile_layers = 0i32;
    walk_tiled(
        j.get("layers")
            .and_then(Value::as_array)
            .map(|a| a.as_slice())
            .unwrap_or(&[]),
        glam::Vec2::ZERO,
        &mut map,
        &sets,
        px,
        &mut tile_layers,
    )?;
    Ok(map)
}

fn walk_tiled(
    layers: &[Value],
    parent_offset: glam::Vec2,
    map: &mut TilemapAsset,
    sets: &[TiledTileset],
    px: f32,
    tile_layers: &mut i32,
) -> Result<(), String> {
    for l in layers {
        let name = st(l, "name").to_string();
        let offset = parent_offset
            + glam::Vec2::new(
                f(l, "offsetx", 0.0) as f32 * px,
                -(f(l, "offsety", 0.0) as f32) * px,
            );
        match st(l, "type") {
            "group" => walk_tiled(
                l.get("layers")
                    .and_then(Value::as_array)
                    .map(|a| a.as_slice())
                    .unwrap_or(&[]),
                offset,
                map,
                sets,
                px,
                tile_layers,
            )?,
            "tilelayer" => {
                let gids = tiled_data(l, &name)?;
                const MAX_MAP_CELLS: usize = 16_777_216;
                let n = (map.width as usize)
                    .checked_mul(map.height as usize)
                    .filter(|&c| c <= MAX_MAP_CELLS)
                    .ok_or_else(|| {
                        format!(
                            "layer '{name}': map {}x{} exceeds cell limit",
                            map.width, map.height
                        )
                    })?;
                if gids.len() != n {
                    return Err(format!(
                        "layer '{name}' has {} cells, the map {n}",
                        gids.len()
                    ));
                }
                let props = tiled_props(l);
                let terrain = props
                    .get("autotile")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let mut layer = Layer::new(name.clone(), map.width, map.height, *tile_layers);
                *tile_layers += 1;
                let mut tileset: Option<u32> = None;
                for (i, &g) in gids.iter().enumerate() {
                    let id = g & 0x1FFF_FFFF;
                    if id == 0 {
                        continue;
                    }
                    if g & FLIP_DIAGONAL != 0 {
                        return Err(format!(
                            "layer '{name}' has a rotated (diagonally flipped) tile at cell {}; maps support horizontal and vertical flips only",
                            i
                        ));
                    }
                    let set = sets
                        .iter()
                        .rev()
                        .find(|s| s.firstgid <= id)
                        .ok_or_else(|| format!("layer '{name}': gid {id} belongs to no tileset"))?;
                    match tileset {
                        None => tileset = Some(set.index),
                        Some(t) if t != set.index => {
                            return Err(format!(
                                "layer '{name}' mixes tiles of two tilesets; a layer uses one tileset"
                            ));
                        }
                        _ => {}
                    }
                    let local = id - set.firstgid;
                    if local >= set.count {
                        return Err(format!(
                            "layer '{name}': gid {id} is past its tileset's tiles"
                        ));
                    }
                    layer.cells[i] = if terrain.is_some() {
                        1
                    } else {
                        if local + 1 > TILE_MASK {
                            return Err(format!("layer '{name}': tile {local} is too large"));
                        }
                        (local + 1) | (g & (FLIP_X | FLIP_Y))
                    };
                }
                layer.tileset = tileset.unwrap_or(0);
                layer.terrain = terrain;
                layer.offset = offset;
                layer.parallax =
                    glam::Vec2::new(f(l, "parallaxx", 1.0) as f32, f(l, "parallaxy", 1.0) as f32);
                layer.opacity = f(l, "opacity", 1.0) as f32;
                layer.visible = l.get("visible").and_then(Value::as_bool).unwrap_or(true);
                layer.collision = props
                    .get("collision")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                layer.repeat_x = l.get("repeatx").and_then(Value::as_bool).unwrap_or(false)
                    || props
                        .get("repeatx")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                layer.repeat_y = l.get("repeaty").and_then(Value::as_bool).unwrap_or(false)
                    || props
                        .get("repeaty")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                if let Some(z) = props.get("z").and_then(Value::as_i64) {
                    layer.z = z as i32;
                }
                for (key, bits) in [
                    ("colliderLayers", props.get("colliderLayers")),
                    ("colliderMask", props.get("colliderMask")),
                ] {
                    let Some(bits) = bits else { continue };
                    let bits = bits
                        .as_u64()
                        .and_then(|b| u32::try_from(b).ok())
                        .ok_or_else(|| {
                            format!(
                                "layer '{name}': the property {key} is an int of collision layer bits (0 to 4294967295)"
                            )
                        })?;
                    if key == "colliderLayers" {
                        layer.collider_layers = bits;
                    } else {
                        layer.collider_mask = bits;
                    }
                }
                if let Some(c) = props.get("cellColliders") {
                    layer.cell_colliders = c.as_bool().ok_or_else(|| {
                        format!(
                            "layer '{name}': the property cellColliders is a bool (true or false)"
                        )
                    })?;
                }
                if let Some(lit) = props.get("lit") {
                    layer.lit = lit.as_bool().ok_or_else(|| {
                        format!("layer '{name}': the property lit is a bool (true or false)")
                    })?;
                }
                if map.tilesets.is_empty() {
                    return Err(format!(
                        "layer '{name}' has tiles but the map has no tileset"
                    ));
                }
                map.layers.push(layer);
            }
            "objectgroup" => {
                for o in l
                    .get("objects")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let (w, h) = (f(o, "width", 0.0) as f32, f(o, "height", 0.0) as f32);
                    let mut y = f(o, "y", 0.0) as f32;
                    if o.get("gid").is_some() {
                        y -= h; // tile objects are anchored at their bottom-left
                    }
                    let kind = if !st(o, "type").is_empty() {
                        st(o, "type")
                    } else {
                        st(o, "class")
                    };
                    map.objects.push(MapObject {
                        name: st(o, "name").to_string(),
                        kind: kind.to_string(),
                        x: f(o, "x", 0.0) as f32 * px + offset.x,
                        y: -y * px + offset.y,
                        width: w * px,
                        height: h * px,
                        properties: tiled_props(o)
                            .into_iter()
                            .filter_map(|(k, v)| Some((k, value_text(&v)?)))
                            .collect(),
                    });
                }
            }
            _ => {} // image layers draw nothing here
        }
    }
    Ok(())
}

/// The custom properties a Tiled tile layer reads, each with the JSON
/// type its value must have (the Tiled importer below).
const TILED_LAYER_PROPS: &[(&str, &str)] = &[
    ("autotile", "string"),
    ("collision", "bool"),
    ("colliderLayers", "int"),
    ("colliderMask", "int"),
    ("cellColliders", "bool"),
    ("lit", "bool"),
    ("z", "int"),
    ("repeatx", "bool"),
    ("repeaty", "bool"),
];

/// The custom properties an embedded Tiled tileset's tile reads.
const TILED_TILE_PROPS: &[(&str, &str)] = &[("solid", "bool")];

/// Every custom property of a Tiled map that the importer does not read,
/// each a sentence naming the property, where it is and what is read
/// there: a map's, a group, object or image layer's, a tile layer's other
/// than [`TILED_LAYER_PROPS`] (or one of those of the wrong type), an
/// embedded tileset's or its tiles' other than `solid`, and an object's
/// whose value is not text (a class). The cook's warnings, never a refusal.
pub fn tiled_unread(text: &str) -> Vec<String> {
    let Ok(j) = serde_json::from_str::<Value>(text) else {
        return Vec::new(); // the cook refuses it by name
    };
    let mut out = Vec::new();
    unread(
        &mut out,
        &j,
        "the map",
        &[],
        "a map's own custom properties are not imported",
    );
    for t in tiled_list(&j, "tilesets") {
        if !st(t, "source").is_empty() {
            continue; // an external tileset declaration says what it holds
        }
        let what = format!("embedded tileset '{}'", st(t, "name"));
        unread(
            &mut out,
            t,
            &what,
            &[],
            "a tileset's own custom properties are not imported; a tile reads solid",
        );
        for tile in tiled_list(t, "tiles") {
            let what = format!("{what}, tile {}", u(tile, "id").unwrap_or(0));
            unread(&mut out, tile, &what, TILED_TILE_PROPS, "");
        }
    }
    unread_layers(&mut out, tiled_list(&j, "layers"));
    out
}

fn unread_layers(out: &mut Vec<String>, layers: &[Value]) {
    for l in layers {
        let name = st(l, "name");
        match st(l, "type") {
            "tilelayer" => unread(out, l, &format!("layer '{name}'"), TILED_LAYER_PROPS, ""),
            "group" => {
                unread(
                    out,
                    l,
                    &format!("group layer '{name}'"),
                    &[],
                    "a group's own custom properties are not imported; set them on its tile layers",
                );
                unread_layers(out, tiled_list(l, "layers"));
            }
            "objectgroup" => {
                unread(
                    out,
                    l,
                    &format!("object layer '{name}'"),
                    &[],
                    "an object layer's own custom properties are not imported; set them on its objects",
                );
                for o in tiled_list(l, "objects") {
                    for (p, ty, value) in tiled_custom(o) {
                        if value_text(value).is_none() {
                            out.push(format!(
                                "object '{}' in layer '{name}': the custom property '{p}' is a {}, not read (an object's properties are read as text: string, int, float, bool, color, file or object)",
                                st(o, "name"),
                                if ty.is_empty() { "class" } else { ty }
                            ));
                        }
                    }
                }
            }
            "imagelayer" => unread(
                out,
                l,
                &format!("image layer '{name}'"),
                &[],
                "an image layer is not imported",
            ),
            other => unread(
                out,
                l,
                &format!("layer '{name}'"),
                &[],
                &format!("a '{other}' layer is not imported"),
            ),
        }
    }
}

/// The JSON type of a custom property's value, in Tiled's words.
fn json_kind(v: &Value) -> &'static str {
    match v {
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_i64() || n.is_u64() => "int",
        Value::Number(_) => "float",
        Value::String(_) => "string",
        _ => "class",
    }
}

/// `v`'s custom properties that are not in `known` (or of another type),
/// each a warning naming `what`; with no `known`, `reads` says why none is.
fn unread(out: &mut Vec<String>, v: &Value, what: &str, known: &[(&str, &str)], reads: &str) {
    for (name, _, value) in tiled_custom(v) {
        let kind = json_kind(value);
        match known.iter().find(|(n, _)| *n == name) {
            Some((_, want)) if kind != *want => out.push(format!(
                "{what}: the custom property '{name}' is a {kind}, not read (it is a {want})"
            )),
            Some(_) => {}
            None if known.is_empty() => out.push(format!(
                "{what}: the custom property '{name}' is not read ({reads})"
            )),
            None => out.push(format!(
                "{what}: the custom property '{name}' is not read (it reads {})",
                known.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
            )),
        }
    }
}

fn tiled_data(l: &Value, name: &str) -> Result<Vec<u32>, String> {
    let compression = st(l, "compression");
    if !compression.is_empty() {
        return Err(format!(
            "layer '{name}' is {compression}-compressed: set Map > Map Properties > Tile Layer Format to CSV or Base64 (uncompressed) in Tiled and save again"
        ));
    }
    match l.get("data") {
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_u64()
                    .map(|x| x as u32)
                    .ok_or_else(|| format!("layer '{name}': data holds a non-number"))
            })
            .collect(),
        Some(Value::String(s)) if st(l, "encoding") == "base64" => {
            let b = base64(s)?;
            if b.len() % 4 != 0 {
                return Err(format!(
                    "layer '{name}': base64 data is not whole u32 cells"
                ));
            }
            Ok(b.as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect())
        }
        _ => Err(format!(
            "layer '{name}' has no data (chunked layers of infinite maps are not supported)"
        )),
    }
}
