use super::*;
use serde_json::json;
use std::io::Read;

const MAX_MAP_CELLS: usize = 16_777_216;
const MAX_DATA_BYTES: usize = MAX_MAP_CELLS * 4;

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

// ── Tiled XML (.tmx / .tsx) → canonical Tiled JSON ───────────────────────

fn parse_tiled_doc(text: &str) -> Result<Value, String> {
    let trimmed = text.trim_start();
    if trimmed.starts_with('<') {
        tmx_to_json(trimmed)
    } else {
        serde_json::from_str(text).map_err(|e| format!("Tiled JSON: {e}"))
    }
}

fn xml_attr_u64(n: roxmltree::Node<'_, '_>, k: &str) -> Option<u64> {
    n.attribute(k)?.parse::<u64>().ok()
}
fn xml_attr_i64(n: roxmltree::Node<'_, '_>, k: &str) -> Option<i64> {
    n.attribute(k)?.parse::<i64>().ok()
}
fn xml_attr_f64(n: roxmltree::Node<'_, '_>, k: &str) -> Option<f64> {
    n.attribute(k)?.parse::<f64>().ok()
}
fn xml_attr_bool(n: roxmltree::Node<'_, '_>, k: &str) -> Option<bool> {
    match n.attribute(k)? {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

fn xml_properties(parent: roxmltree::Node<'_, '_>) -> Vec<Value> {
    let mut out = Vec::new();
    for props in parent.children().filter(|c| c.has_tag_name("properties")) {
        for p in props.children().filter(|c| c.has_tag_name("property")) {
            let Some(name) = p.attribute("name") else {
                continue;
            };
            let ty = p.attribute("type").unwrap_or("string");
            let raw = p.attribute("value").or_else(|| p.text()).unwrap_or("");
            let value = match ty {
                "bool" => Value::Bool(raw == "true" || raw == "1"),
                "int" | "object" => raw
                    .parse::<i64>()
                    .map(|n| json!(n))
                    .unwrap_or_else(|_| Value::String(raw.to_string())),
                "float" => raw
                    .parse::<f64>()
                    .map(|n| json!(n))
                    .unwrap_or_else(|_| Value::String(raw.to_string())),
                "class" => Value::Object(serde_json::Map::new()),
                _ => Value::String(raw.to_string()),
            };
            out.push(json!({ "name": name, "type": ty, "value": value }));
        }
    }
    out
}

fn xml_points(attr: &str) -> Vec<Value> {
    attr.split_whitespace()
        .filter_map(|pair| {
            let (xs, ys) = pair.split_once(',')?;
            let x = xs.parse::<f64>().ok()?;
            let y = ys.parse::<f64>().ok()?;
            Some(json!({ "x": x, "y": y }))
        })
        .collect()
}

fn xml_object(o: roxmltree::Node<'_, '_>) -> Value {
    let mut m = serde_json::Map::new();
    if let Some(v) = o.attribute("name") {
        m.insert("name".into(), Value::String(v.into()));
    }
    if let Some(v) = o.attribute("type") {
        m.insert("type".into(), Value::String(v.into()));
    }
    if let Some(v) = o.attribute("class") {
        m.insert("class".into(), Value::String(v.into()));
    }
    for k in ["x", "y", "width", "height", "rotation"] {
        if let Some(v) = xml_attr_f64(o, k) {
            m.insert(k.into(), json!(v));
        }
    }
    if let Some(g) = xml_attr_u64(o, "gid") {
        m.insert("gid".into(), json!(g));
    }
    for ch in o.children().filter(|c| c.is_element()) {
        match ch.tag_name().name() {
            "ellipse" => {
                m.insert("ellipse".into(), Value::Bool(true));
            }
            "polygon" => {
                if let Some(pts) = ch.attribute("points") {
                    m.insert("polygon".into(), Value::Array(xml_points(pts)));
                }
            }
            _ => {}
        }
    }
    let props = xml_properties(o);
    if !props.is_empty() {
        m.insert("properties".into(), Value::Array(props));
    }
    Value::Object(m)
}

fn xml_tileset_node(ts: roxmltree::Node<'_, '_>) -> Value {
    let mut m = serde_json::Map::new();
    if let Some(v) = xml_attr_u64(ts, "firstgid") {
        m.insert("firstgid".into(), json!(v));
    }
    if let Some(v) = ts.attribute("source") {
        m.insert("source".into(), Value::String(v.into()));
        return Value::Object(m);
    }
    if let Some(v) = ts.attribute("name") {
        m.insert("name".into(), Value::String(v.into()));
    }
    for k in [
        "tilewidth",
        "tileheight",
        "spacing",
        "margin",
        "tilecount",
        "columns",
    ] {
        if let Some(v) = xml_attr_u64(ts, k) {
            m.insert(k.into(), json!(v));
        }
    }
    if let Some(img) = ts.children().find(|c| c.has_tag_name("image"))
        && let Some(src) = img.attribute("source")
    {
        m.insert("image".into(), Value::String(src.into()));
    }
    let props = xml_properties(ts);
    if !props.is_empty() {
        m.insert("properties".into(), Value::Array(props));
    }
    let mut tiles = Vec::new();
    for t in ts.children().filter(|c| c.has_tag_name("tile")) {
        let mut tm = serde_json::Map::new();
        if let Some(id) = xml_attr_u64(t, "id") {
            tm.insert("id".into(), json!(id));
        }
        let tprops = xml_properties(t);
        if !tprops.is_empty() {
            tm.insert("properties".into(), Value::Array(tprops));
        }
        if let Some(og) = t.children().find(|c| c.has_tag_name("objectgroup")) {
            let objs: Vec<Value> = og
                .children()
                .filter(|c| c.has_tag_name("object"))
                .map(xml_object)
                .collect();
            tm.insert("objectgroup".into(), json!({ "objects": objs }));
        }
        if let Some(anim) = t.children().find(|c| c.has_tag_name("animation")) {
            let frames: Vec<Value> = anim
                .children()
                .filter(|c| c.has_tag_name("frame"))
                .filter_map(|fr| {
                    Some(json!({
                        "tileid": xml_attr_u64(fr, "tileid")?,
                        "duration": xml_attr_f64(fr, "duration").unwrap_or(100.0),
                    }))
                })
                .collect();
            tm.insert("animation".into(), Value::Array(frames));
        }
        tiles.push(Value::Object(tm));
    }
    if !tiles.is_empty() {
        m.insert("tiles".into(), Value::Array(tiles));
    }
    Value::Object(m)
}

fn xml_layer_data(
    data: roxmltree::Node<'_, '_>,
) -> Result<(Option<Value>, Option<Vec<Value>>), String> {
    let encoding = data.attribute("encoding").unwrap_or("");
    let chunks: Vec<roxmltree::Node<'_, '_>> = data
        .children()
        .filter(|c| c.has_tag_name("chunk"))
        .collect();
    if !chunks.is_empty() {
        let mut out = Vec::with_capacity(chunks.len());
        for ch in chunks {
            let x = xml_attr_i64(ch, "x").ok_or("TMX chunk missing 'x'")?;
            let y = xml_attr_i64(ch, "y").ok_or("TMX chunk missing 'y'")?;
            let width = xml_attr_u64(ch, "width").ok_or("TMX chunk missing 'width'")?;
            let height = xml_attr_u64(ch, "height").ok_or("TMX chunk missing 'height'")?;
            let cdata = xml_raw_tile_payload(ch, encoding)?;
            out.push(json!({
                "x": x,
                "y": y,
                "width": width,
                "height": height,
                "data": cdata,
            }));
        }
        return Ok((None, Some(out)));
    }
    let payload = xml_raw_tile_payload(data, encoding)?;
    Ok((Some(payload), None))
}

fn xml_raw_tile_payload(node: roxmltree::Node<'_, '_>, encoding: &str) -> Result<Value, String> {
    match encoding {
        "base64" => Ok(Value::String(node.text().unwrap_or("").trim().to_string())),
        "csv" => {
            let mut cells = Vec::new();
            for tok in node
                .text()
                .unwrap_or("")
                .split(|c: char| c == ',' || c.is_ascii_whitespace())
            {
                if tok.is_empty() {
                    continue;
                }
                let g = tok
                    .parse::<u64>()
                    .map_err(|_| format!("TMX CSV tile '{tok}' is not a u32"))?;
                cells.push(json!(g));
            }
            Ok(Value::Array(cells))
        }
        "" => {
            let cells: Vec<Value> = node
                .children()
                .filter(|c| c.has_tag_name("tile"))
                .map(|t| json!(xml_attr_u64(t, "gid").unwrap_or(0)))
                .collect();
            Ok(Value::Array(cells))
        }
        other => Err(format!("TMX unsupported data encoding '{other}'")),
    }
}

fn xml_layers(parent: roxmltree::Node<'_, '_>) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for n in parent.children().filter(|c| c.is_element()) {
        let ty = match n.tag_name().name() {
            "layer" => "tilelayer",
            "objectgroup" => "objectgroup",
            "group" => "group",
            "imagelayer" => "imagelayer",
            _ => continue,
        };
        let mut m = serde_json::Map::new();
        m.insert("type".into(), Value::String(ty.into()));
        if let Some(v) = n.attribute("name") {
            m.insert("name".into(), Value::String(v.into()));
        }
        for k in ["offsetx", "offsety", "parallaxx", "parallaxy", "opacity"] {
            if let Some(v) = xml_attr_f64(n, k) {
                m.insert(k.into(), json!(v));
            }
        }
        for k in ["visible", "repeatx", "repeaty"] {
            if let Some(v) = xml_attr_bool(n, k) {
                m.insert(k.into(), Value::Bool(v));
            }
        }
        let props = xml_properties(n);
        if !props.is_empty() {
            m.insert("properties".into(), Value::Array(props));
        }
        match ty {
            "tilelayer" => {
                if let Some(data) = n.children().find(|c| c.has_tag_name("data")) {
                    if let Some(enc) = data.attribute("encoding") {
                        m.insert("encoding".into(), Value::String(enc.into()));
                    }
                    if let Some(comp) = data.attribute("compression") {
                        m.insert("compression".into(), Value::String(comp.into()));
                    }
                    let (d, ch) = xml_layer_data(data)?;
                    if let Some(d) = d {
                        m.insert("data".into(), d);
                    }
                    if let Some(ch) = ch {
                        m.insert("chunks".into(), Value::Array(ch));
                    }
                }
            }
            "objectgroup" => {
                let objs: Vec<Value> = n
                    .children()
                    .filter(|c| c.has_tag_name("object"))
                    .map(xml_object)
                    .collect();
                m.insert("objects".into(), Value::Array(objs));
            }
            "group" => {
                m.insert("layers".into(), Value::Array(xml_layers(n)?));
            }
            _ => {}
        }
        out.push(Value::Object(m));
    }
    Ok(out)
}

fn tmx_to_json(text: &str) -> Result<Value, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| format!("Tiled TMX XML: {e}"))?;
    let map = doc.root_element();
    if !map.has_tag_name("map") {
        return Err("Tiled TMX XML: root element must be <map>".into());
    }
    let mut m = serde_json::Map::new();
    for k in ["orientation", "staggeraxis", "staggerindex"] {
        if let Some(v) = map.attribute(k) {
            m.insert(k.into(), Value::String(v.into()));
        }
    }
    for k in [
        "width",
        "height",
        "tilewidth",
        "tileheight",
        "hexsidelength",
    ] {
        if let Some(v) = xml_attr_u64(map, k) {
            m.insert(k.into(), json!(v));
        }
    }
    if let Some(v) = xml_attr_bool(map, "infinite") {
        m.insert("infinite".into(), Value::Bool(v));
    }
    let props = xml_properties(map);
    if !props.is_empty() {
        m.insert("properties".into(), Value::Array(props));
    }
    let tilesets: Vec<Value> = map
        .children()
        .filter(|c| c.has_tag_name("tileset"))
        .map(xml_tileset_node)
        .collect();
    m.insert("tilesets".into(), Value::Array(tilesets));
    m.insert("layers".into(), Value::Array(xml_layers(map)?));
    Ok(Value::Object(m))
}

fn tsx_to_json(text: &str) -> Result<Value, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| format!("Tiled TSX XML: {e}"))?;
    let ts = doc.root_element();
    if !ts.has_tag_name("tileset") {
        return Err("Tiled TSX XML: root element must be <tileset>".into());
    }
    Ok(xml_tileset_node(ts))
}

// ── Tiled ────────────────────────────────────────────────────────────────

struct TiledTileset {
    firstgid: u32,
    index: u32,
    count: u32,
}

fn join_rel(dir: Option<&str>, rel: &str) -> String {
    match dir {
        Some(d) if !d.is_empty() => format!("{d}/{rel}"),
        _ => rel.to_string(),
    }
}

fn tiled_embedded(
    t: &Value,
    name: &str,
    settings: &MapSettings,
    source_dir: Option<&str>,
) -> Result<Tileset, String> {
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
            let joined = join_rel(source_dir, image);
            settings
                .textures
                .get(image)
                .or_else(|| settings.textures.get(&joined))
                .cloned()
                .ok_or_else(|| {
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

fn collect_chunk_bounds(layers: &[Value], bounds: &mut Option<(i64, i64, i64, i64)>) {
    for l in layers {
        match st(l, "type") {
            "group" => collect_chunk_bounds(tiled_list(l, "layers"), bounds),
            "tilelayer" => {
                for ch in tiled_list(l, "chunks") {
                    let (Some(x), Some(y), Some(w), Some(h)) =
                        (i(ch, "x"), i(ch, "y"), u(ch, "width"), u(ch, "height"))
                    else {
                        continue;
                    };
                    let (x1, y1) = (x.saturating_add(w as i64), y.saturating_add(h as i64));
                    *bounds = Some(match *bounds {
                        None => (x, y, x1, y1),
                        Some((ax0, ay0, ax1, ay1)) => {
                            (ax0.min(x), ay0.min(y), ax1.max(x1), ay1.max(y1))
                        }
                    });
                }
            }
            _ => {}
        }
    }
}

/// A Tiled map (`.tmj` or `.tmx`: orthogonal, isometric, staggered with odd
/// rows shifted, or hexagonal with odd rows or columns shifted and sides
/// half a tile; finite or infinite chunked; CSV, Base64, zlib, gzip, or zstd).
pub fn import_tiled(
    text: &str,
    settings: &MapSettings,
    known: &dyn Fn(&str) -> bool,
) -> Result<TilemapAsset, String> {
    import_tiled_with(text, settings, known, &|_| None)
}

/// A Tiled map (`.tmj` or `.tmx`) with sibling `.tsx`/`.tsj` file resolution.
pub fn import_tiled_with(
    text: &str,
    settings: &MapSettings,
    known: &dyn Fn(&str) -> bool,
    read_file: FileResolver<'_>,
) -> Result<TilemapAsset, String> {
    let j = parse_tiled_doc(text)?;
    let orientation = tiled_orientation(&j)?;
    let infinite = j.get("infinite").and_then(Value::as_bool) == Some(true);
    let tw = need_u(&j, "tilewidth", "the map")?;
    let th = need_u(&j, "tileheight", "the map")?;
    let layers_slice = tiled_list(&j, "layers");
    let (width, height, chunk_origin) = if infinite {
        let mut bounds = None;
        collect_chunk_bounds(layers_slice, &mut bounds);
        let (x0, y0, x1, y1) =
            bounds.ok_or_else(|| "the infinite map has no tile chunks".to_string())?;
        let w = u32::try_from(x1 - x0).map_err(|_| "infinite map width overflow")?;
        let h = u32::try_from(y1 - y0).map_err(|_| "infinite map height overflow")?;
        (w, h, (x0, y0))
    } else {
        (
            need_u(&j, "width", "the map")?,
            need_u(&j, "height", "the map")?,
            (0, 0),
        )
    };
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
            if let Some(id) = settings.tilesets.get(source).or(settings.tileset.as_ref()) {
                if !known(id) {
                    return Err(format!(
                        "the map's tileset '{source}' names missing tileset '{id}'"
                    ));
                }
                (TilesetRef::Asset(id.clone()), u32::MAX)
            } else if let Some(raw) = read_file(source) {
                let text = std::str::from_utf8(&raw)
                    .map_err(|_| format!("external tileset '{source}' is not UTF-8"))?;
                let ext_val = if text.trim_start().starts_with('<') {
                    tsx_to_json(text)?
                } else {
                    serde_json::from_str(text)
                        .map_err(|e| format!("external tileset '{source}' JSON: {e}"))?
                };
                let dir = source.rsplit_once('/').map(|(d, _)| d);
                let name = if !st(&ext_val, "name").is_empty() {
                    st(&ext_val, "name")
                } else {
                    source
                };
                let ts = tiled_embedded(&ext_val, name, settings, dir)?;
                let c = ts.count();
                (TilesetRef::Embedded(ts), c)
            } else {
                return Err(format!(
                    "the map's tileset '{source}' needs an explicit bindTileset to a checked TS tileset ID"
                ));
            }
        } else {
            let name = st(t, "name").to_string();
            let ts = tiled_embedded(t, &name, settings, None)?;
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
        layers_slice,
        glam::Vec2::ZERO,
        &mut map,
        &sets,
        px,
        chunk_origin,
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
    chunk_origin: (i64, i64),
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
                tiled_list(l, "layers"),
                offset,
                map,
                sets,
                px,
                chunk_origin,
                tile_layers,
            )?,
            "tilelayer" => {
                let n = (map.width as usize)
                    .checked_mul(map.height as usize)
                    .filter(|&c| c <= MAX_MAP_CELLS)
                    .ok_or_else(|| {
                        format!(
                            "layer '{name}': map {}x{} exceeds cell limit",
                            map.width, map.height
                        )
                    })?;
                let gids = if let Some(chunks) = l.get("chunks").and_then(Value::as_array) {
                    let mut grid = vec![0u32; n];
                    let enc = st(l, "encoding");
                    let comp = st(l, "compression");
                    for ch in chunks {
                        let cx =
                            i(ch, "x").ok_or_else(|| format!("layer '{name}': chunk missing x"))?;
                        let cy =
                            i(ch, "y").ok_or_else(|| format!("layer '{name}': chunk missing y"))?;
                        let cw = need_u(ch, "width", &format!("layer '{name}' chunk"))? as usize;
                        let ch_h = need_u(ch, "height", &format!("layer '{name}' chunk"))? as usize;
                        let data = ch
                            .get("data")
                            .ok_or_else(|| format!("layer '{name}': chunk missing data"))?;
                        let cgids = decode_tiled_payload(data, enc, comp, &name)?;
                        if cgids.len() != cw.saturating_mul(ch_h) {
                            return Err(format!(
                                "layer '{name}': chunk has {} cells, expected {}",
                                cgids.len(),
                                cw * ch_h
                            ));
                        }
                        for ly in 0..ch_h {
                            let gy = cy - chunk_origin.1 + ly as i64;
                            if gy < 0 || gy >= map.height as i64 {
                                continue;
                            }
                            for lx in 0..cw {
                                let gx = cx - chunk_origin.0 + lx as i64;
                                if gx < 0 || gx >= map.width as i64 {
                                    continue;
                                }
                                grid[gy as usize * map.width as usize + gx as usize] =
                                    cgids[ly * cw + lx];
                            }
                        }
                    }
                    grid
                } else {
                    let gids = tiled_data(l, &name)?;
                    if gids.len() != n {
                        return Err(format!(
                            "layer '{name}' has {} cells, the map {n}",
                            gids.len()
                        ));
                    }
                    gids
                };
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
                        (local + 1) | (g & (FLIP_X | FLIP_Y | FLIP_DIAGONAL))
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
                let shift_x = -(chunk_origin.0 as f32) * map.tile_width_px as f32 * px;
                let shift_y = (chunk_origin.1 as f32) * map.tile_height_px as f32 * px;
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
                        x: f(o, "x", 0.0) as f32 * px + offset.x + shift_x,
                        y: -y * px + offset.y + shift_y,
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
    let Ok(j) = parse_tiled_doc(text) else {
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

/// Decompress a single-member RFC 1952 gzip payload with CRC32 & size checks.
fn gunzip(raw: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    if raw.len() < 18 || raw[0] != 0x1f || raw[1] != 0x8b || raw[2] != 8 {
        return Err("invalid gzip header".into());
    }
    let flg = raw[3];
    let mut pos = 10usize;
    if flg & 0x04 != 0 {
        if pos + 2 > raw.len() {
            return Err("truncated gzip FEXTRA".into());
        }
        let xlen = u16::from_le_bytes([raw[pos], raw[pos + 1]]) as usize;
        pos = pos.saturating_add(2 + xlen);
    }
    if flg & 0x08 != 0 {
        while pos < raw.len() && raw[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if flg & 0x10 != 0 {
        while pos < raw.len() && raw[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if flg & 0x02 != 0 {
        pos += 2;
    }
    if pos + 8 > raw.len() {
        return Err("truncated gzip body".into());
    }
    let body = &raw[pos..raw.len() - 8];
    let trailer = &raw[raw.len() - 8..];
    let want_crc = u32::from_le_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
    let want_len = u32::from_le_bytes([trailer[4], trailer[5], trailer[6], trailer[7]]);
    let out = miniz_oxide::inflate::decompress_to_vec_with_limit(body, limit)
        .map_err(|e| format!("gzip inflate failed: {e:?}"))?;
    if og_core::crc32::crc32(&out) != want_crc {
        return Err("gzip CRC32 mismatch".into());
    }
    if (out.len() as u32) != want_len {
        return Err("gzip ISIZE mismatch".into());
    }
    Ok(out)
}

fn decode_tiled_payload(
    data: &Value,
    encoding: &str,
    compression: &str,
    name: &str,
) -> Result<Vec<u32>, String> {
    match data {
        Value::Array(a) => a
            .iter()
            .map(|v| {
                v.as_u64()
                    .map(|x| x as u32)
                    .ok_or_else(|| format!("layer '{name}': data holds a non-number"))
            })
            .collect(),
        Value::String(s) if encoding == "csv" => {
            let mut out = Vec::new();
            for tok in s.split(|c: char| c == ',' || c.is_ascii_whitespace()) {
                if tok.is_empty() {
                    continue;
                }
                let v = tok
                    .parse::<u32>()
                    .map_err(|_| format!("layer '{name}': CSV entry '{tok}' is not a u32"))?;
                out.push(v);
            }
            Ok(out)
        }
        Value::String(s) if encoding == "base64" => {
            let clean: String = s.chars().filter(|c| !c.is_ascii_whitespace()).collect();
            let raw = og_core::base64::decode(&clean).ok_or_else(|| {
                "the layer's base64 data has a character outside base64".to_string()
            })?;
            let bytes = match compression {
                "" => raw,
                "zlib" => {
                    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&raw, MAX_DATA_BYTES)
                        .map_err(|e| format!("layer '{name}': zlib decompression failed ({e:?})"))?
                }
                "gzip" => {
                    gunzip(&raw, MAX_DATA_BYTES).map_err(|e| format!("layer '{name}': {e}"))?
                }
                "zstd" => {
                    let mut dec = ruzstd::decoding::StreamingDecoder::new(&raw[..])
                        .map_err(|e| format!("layer '{name}': zstd init failed ({e})"))?;
                    let mut out = Vec::new();
                    dec.by_ref()
                        .take((MAX_DATA_BYTES + 1) as u64)
                        .read_to_end(&mut out)
                        .map_err(|e| format!("layer '{name}': zstd decode failed ({e})"))?;
                    if out.len() > MAX_DATA_BYTES {
                        return Err(format!("layer '{name}': zstd data exceeds cell limit"));
                    }
                    out
                }
                other => {
                    return Err(format!(
                        "layer '{name}': unsupported compression '{other}' (expected zlib, gzip, zstd, or none)"
                    ));
                }
            };
            if bytes.len() % 4 != 0 {
                return Err(format!(
                    "layer '{name}': base64 data is not whole u32 cells"
                ));
            }
            Ok(bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect())
        }
        _ => Err(format!("layer '{name}' has no supported tile data")),
    }
}

fn tiled_data(l: &Value, name: &str) -> Result<Vec<u32>, String> {
    let data = l
        .get("data")
        .ok_or_else(|| format!("layer '{name}' has no data"))?;
    decode_tiled_payload(data, st(l, "encoding"), st(l, "compression"), name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_b64(bytes: &[u8]) -> String {
        const LUT: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = *chunk.get(1).unwrap_or(&0) as u32;
            let b2 = *chunk.get(2).unwrap_or(&0) as u32;
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(LUT[((n >> 18) & 63) as usize] as char);
            out.push(LUT[((n >> 12) & 63) as usize] as char);
            out.push(if chunk.len() > 1 {
                LUT[((n >> 6) & 63) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                LUT[(n & 63) as usize] as char
            } else {
                '='
            });
        }
        out
    }

    fn gzip_bytes(raw: &[u8]) -> Vec<u8> {
        let deflate = miniz_oxide::deflate::compress_to_vec(raw, 6);
        let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
        out.extend_from_slice(&deflate);
        out.extend_from_slice(&og_core::crc32::crc32(raw).to_le_bytes());
        out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        out
    }

    fn base_settings() -> MapSettings {
        let mut s = MapSettings::default();
        s.textures.insert("tiles.png".into(), "tiles.png".into());
        s
    }

    #[test]
    fn tiled_imports_zlib_gzip_diagonal_and_infinite_chunks() {
        let cells: [u32; 4] = [1, 2 | FLIP_DIAGONAL | FLIP_X, 0, 3 | FLIP_Y];
        let raw: Vec<u8> = cells.iter().flat_map(|c| c.to_le_bytes()).collect();
        let zlib_b64 = encode_b64(&miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6));
        let gzip_b64 = encode_b64(&gzip_bytes(&raw));

        for (comp, data_b64) in [("zlib", zlib_b64), ("gzip", gzip_b64)] {
            let tmj = json!({
                "orientation": "orthogonal",
                "width": 2,
                "height": 2,
                "tilewidth": 16,
                "tileheight": 16,
                "tilesets": [{
                    "firstgid": 1,
                    "name": "t",
                    "image": "tiles.png",
                    "tilewidth": 16,
                    "tileheight": 16,
                    "columns": 2,
                    "tilecount": 4
                }],
                "layers": [{
                    "type": "tilelayer",
                    "name": "main",
                    "encoding": "base64",
                    "compression": comp,
                    "data": data_b64
                }]
            })
            .to_string();
            let map = import_tiled(&tmj, &base_settings(), &|_| true).unwrap();
            assert_eq!(map.layers[0].cells, cells);
            map.validate().unwrap();
        }

        // Infinite chunked map with negative chunk origin
        let inf = json!({
            "orientation": "orthogonal",
            "infinite": true,
            "width": 0,
            "height": 0,
            "tilewidth": 16,
            "tileheight": 16,
            "tilesets": [{
                "firstgid": 1,
                "name": "t",
                "image": "tiles.png",
                "tilewidth": 16,
                "tileheight": 16,
                "columns": 2,
                "tilecount": 4
            }],
            "layers": [{
                "type": "tilelayer",
                "name": "ground",
                "chunks": [
                    { "x": -2, "y": 0, "width": 2, "height": 2, "data": [1, 0, 0, 2] },
                    { "x": 0, "y": 0, "width": 2, "height": 2, "data": [0, 3, 4, 0] }
                ]
            }]
        })
        .to_string();
        let map = import_tiled(&inf, &base_settings(), &|_| true).unwrap();
        assert_eq!((map.width, map.height), (4, 2));
        assert_eq!(map.layers[0].cells, vec![1, 0, 0, 3, 0, 2, 4, 0]);
    }

    #[test]
    fn tiled_imports_tmx_and_external_tsx() {
        let tmx = r#"<?xml version="1.0" encoding="UTF-8"?>
<map orientation="orthogonal" width="2" height="1" tilewidth="16" tileheight="16">
  <tileset firstgid="1" source="ground.tsx"/>
  <layer name="floor" width="2" height="1">
    <data encoding="csv">1,2</data>
  </layer>
</map>"#;
        let tsx = r#"<?xml version="1.0" encoding="UTF-8"?>
<tileset name="ground" tilewidth="16" tileheight="16" tilecount="4" columns="2">
  <image source="tiles.png" width="32" height="32"/>
</tileset>"#;
        let map = import_tiled_with(tmx, &base_settings(), &|_| true, &|rel| {
            (rel == "ground.tsx").then(|| tsx.as_bytes().to_vec())
        })
        .unwrap();
        assert_eq!((map.width, map.height), (2, 1));
        assert_eq!(map.layers[0].cells, vec![1, 2]);
    }

    #[test]
    fn ldtk_imports_external_level_files() {
        let ldtk = json!({
            "externalLevels": true,
            "defaultGridSize": 16,
            "defs": { "tilesets": [] },
            "levels": [{
                "identifier": "Level_0",
                "externalRelPath": "levels/Level_0.ldtkl",
                "pxWid": 32,
                "pxHei": 16,
                "layerInstances": null
            }]
        })
        .to_string();
        let ldtkl = json!({
            "identifier": "Level_0",
            "pxWid": 32,
            "pxHei": 16,
            "layerInstances": [{
                "__identifier": "Walls",
                "__type": "IntGrid",
                "__gridSize": 16,
                "intGridCsv": [1, 0]
            }]
        })
        .to_string();
        let map = import_ldtk_with(&ldtk, &MapSettings::default(), &|_| true, &|rel| {
            (rel == "levels/Level_0.ldtkl").then(|| ldtkl.as_bytes().to_vec())
        })
        .unwrap();
        assert_eq!((map.width, map.height), (2, 1));
        assert_eq!(map.layers[0].cells, vec![1, 0]);
        assert!(map.layers[0].collision);
    }
}
