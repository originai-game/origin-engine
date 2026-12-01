use super::*;

mod ldtk;
mod tiled;
pub use ldtk::import_ldtk;
pub use tiled::{import_tiled, tiled_unread};

/// Imports an external map source (`.tmj` or `.ldtk` by `rel`'s extension).
pub fn import(
    rel: &str,
    bytes: &[u8],
    settings: &MapSettings,
    known: &dyn Fn(&str) -> bool,
) -> Result<TilemapAsset, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "a map is text (UTF-8)".to_string())?;
    let ext = rel
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let mut map = match ext.as_str() {
        "tmj" => import_tiled(text, settings, known)?,
        "ldtk" => import_ldtk(text, settings, known)?,
        _ => {
            return Err(
                "an external map is Tiled .tmj or LDtk .ldtk, not an engine author format".into(),
            );
        }
    };
    if let Some(t) = &settings.tileset {
        for r in &mut map.tilesets {
            *r = TilesetRef::Asset(asset_id(t).to_string());
        }
    }
    for r in &map.tilesets {
        match r {
            TilesetRef::Asset(id) => {
                if !known(asset_id(id)) {
                    return Err(format!(
                        "the map's tileset '{id}' is not a known cooked tileset ID"
                    ));
                }
            }
            TilesetRef::Embedded(t) => {
                if !t.texture.is_empty() && !known(&t.texture) {
                    return Err(format!(
                        "the tileset image '{}' is not under assets/",
                        t.texture
                    ));
                }
            }
        }
    }
    map.validate().map_err(|e| e.to_string())?;
    Ok(map)
}

/// The asset ids a map source looks up (with whether each exists), for
/// its cook stamp.
pub fn references(
    rel: &str,
    bytes: &[u8],
    settings: &MapSettings,
    known: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let seen = RefCell::new(Vec::new());
    let probe = |id: &str| {
        let k = known(id);
        seen.borrow_mut().push(format!("{id}={k}"));
        k
    };
    let _ = import(rel, bytes, settings, &probe);
    let mut v = seen.into_inner();
    v.sort();
    v.dedup();
    v
}

fn u(v: &Value, k: &str) -> Option<u64> {
    v.get(k).and_then(Value::as_u64)
}
fn f(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(d)
}
fn st<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
fn need_u(v: &Value, k: &str, what: &str) -> Result<u32, String> {
    u(v, k)
        .and_then(|x| u32::try_from(x).ok())
        .ok_or_else(|| format!("{what} has no whole-number '{k}'"))
}

fn value_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}
