//! Checked theme declarations compiled to native layers.
use og_ui_next::theme::{self, Source};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub const RECIPE: &str = "theme.ts";

pub fn themes_dir() -> Option<&'static Path> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        if let Some(d) = std::env::var_os("OG_THEMES_DIR") {
            let d = PathBuf::from(d);
            return d.is_dir().then_some(d);
        }
        super::systems::look::styles_dir()
            .and_then(Path::parent)
            .map(|p| p.join("themes"))
            .into_iter()
            .chain([Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/themes")])
            .find(|d| d.join("dimensions").is_dir())
    })
    .as_deref()
}

fn slug(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The dimensions a recipe picks one value of, and what each decides. A
/// value is one file, `dimensions/<dimension>/<value>.json`.
pub const DIMENSIONS: [(&str, &str); 14] = [
    (
        "material",
        "What the surfaces are made of: the tone they are drawn for, each face's lightness and chroma, their grain and rim, and a panel's header band.",
    ),
    (
        "shape",
        "The corners: round, cut, stepped or brushed, and the radius of every size.",
    ),
    (
        "type",
        "The typefaces: the font files, the family of each role, the CJK fallback, tracking and the display sizes.",
    ),
    (
        "motion",
        "How things move: the animation of every motion slot and the HUD's duration, scale and opacity steps.",
    ),
    (
        "frame",
        "How controls stand on their drawn parts: panels, buttons, tabs, ranges, checks, bars, tooltips, toasts, rows and the prompt.",
    ),
    (
        "selection",
        "How the current choice is shown: the menu's current entry and a selected row.",
    ),
    (
        "pattern",
        "The stage's ground behind the screens: its backdrop, glow and texture.",
    ),
    (
        "heading",
        "The display lettering: the screen heading, the title wordmark and the note.",
    ),
    (
        "layout",
        "The spatial defaults: the HUD band, how screens are arranged and what changes at each breakpoint. (project.ts `ui.layout` names a `file.layout` instead and wins over it.)",
    ),
    (
        "ornament",
        "The marks on surfaces: one name for all, or one each for `button`, `panel`, `plate`, `slot` and `chip`.",
    ),
    (
        "effects",
        "The effect presets: the particle textures, text glow and shadows.",
    ),
    ("icons", "The icon set and the icons' colours."),
    (
        "sound",
        "The UI's sounds: the clips, volume and pitch of each event.",
    ),
    (
        "density",
        "The size controls and spacing aim for: `compact`, `comfortable` or `touch`.",
    ),
];

/// A dimension's values with the `about` line of each, by name.
pub fn dimension_values(dimension: &str) -> Result<Vec<(String, String)>, String> {
    let dir = themes_dir()
        .ok_or("the engine's theme dimensions were not found")?
        .join("dimensions")
        .join(dimension);
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("a dimension value has no name")?
            .to_string();
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let value: Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let about = value["about"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(format!("{}: no `about` line", path.display()))?;
        out.push((name, about.to_string()));
    }
    out.sort();
    Ok(out)
}

/// Dimension tables are engine-owned compilation data. A recipe is a
/// project's: the engine ships none.
pub(crate) fn read_engine(
    src: &Source,
    inputs: &mut Vec<PathBuf>,
) -> Result<Map<String, Value>, String> {
    let dir = themes_dir().ok_or("the engine's theme dimensions were not found")?;
    match src {
        Source::Dimension(d, v) if slug(d) && slug(v) => {
            let path = dir.join("dimensions").join(d).join(format!("{v}.json"));
            inputs.push(path.clone());
            serde_json::from_slice(
                &std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
            )
            .map_err(|e| format!("{}: {e}", path.display()))
        }
        Source::Dimension(..) => Err(format!("{}: invalid engine dimension name", src.path())),
        Source::Theme(id) => Err(format!("{id}: no checked file.theme declaration")),
    }
}

/// Fields have already passed the author schema. Only canonical reference
/// tokens in the pack are lowered to IDs for the native theme compiler.
pub(crate) fn compile(
    value: Map<String, Value>,
    at: &str,
    read: &mut theme::Read,
) -> Result<theme::Theme, String> {
    let mut recipe = theme::resolve(value, at, read)?;
    fn ids(value: &mut Value) {
        match value {
            Value::Object(m) if m.len() == 1 && m.get("$ogRef").is_some_and(Value::is_string) => {
                *value = m.remove("$ogRef").expect("canonical reference");
            }
            Value::Object(m) => m.values_mut().for_each(ids),
            Value::Array(a) => a.iter_mut().for_each(ids),
            _ => {}
        }
    }
    if let Some(pack) = recipe.get_mut("pack") {
        ids(pack);
    }
    theme::compile(&recipe, read).map_err(|e| format!("{at}: {e}"))
}

/// One style's native fields and, for a recipe, what it compiled from.
pub struct Style {
    pub layer: og_ui_next::pack::Layer,
    pub theme: Option<theme::Theme>,
    pub(crate) inputs: Vec<PathBuf>,
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use std::path::{Path, PathBuf};

    /// Every value of the theme dimension data (`templates/themes/dimensions/`)
    /// names files that exist and are pinned, fonts by the family names the
    /// files themselves give, and only keys the default pack declares.
    ///
    /// Ways this could fail: a family typed as it is spelt on a website
    /// rather than in the file (a stencil display face never applied), a
    /// clip or texture renamed or never pinned, a token or slot name the
    /// pack does not have.
    #[test]
    fn the_theme_dimensions_name_real_things() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let templates = root.join("templates");
        let read = |p: &Path| -> Value {
            serde_json::from_str(&std::fs::read_to_string(p).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        };
        let pack = read(&root.join("crates/og-ui-next/default/pack.json"));
        let pinned: Vec<String> = read(&templates.join("og-assets.json"))["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap().to_owned())
            .collect();
        let mut bad = Vec::new();
        let file = |bad: &mut Vec<String>, at: &str, name: &str| -> Option<PathBuf> {
            let rel = name.strip_prefix('@').unwrap_or(name);
            let p = templates.join(rel);
            if !pinned.iter().any(|f| f == rel) {
                bad.push(format!("{at}: {name} is not pinned"));
            }
            if p.exists() {
                Some(p)
            } else {
                bad.push(format!(
                    "{at}: {name} is missing (bun scripts/assets.ts ensure templates)"
                ));
                None
            }
        };
        let keys = |v: &Value| -> Vec<String> {
            v.as_object()
                .map(|o| o.keys().cloned().collect())
                .unwrap_or_default()
        };
        let dims = templates.join("themes/dimensions");
        let values = |dim: &str| -> Vec<(String, Value)> {
            let mut out: Vec<_> = std::fs::read_dir(dims.join(dim))
                .unwrap()
                .map(|e| e.unwrap().path())
                .map(|p| {
                    (
                        p.file_stem().unwrap().to_string_lossy().into_owned(),
                        read(&p),
                    )
                })
                .collect();
            out.sort_by(|a, b| a.0.cmp(&b.0));
            out
        };
        let unknown = |bad: &mut Vec<String>, at: &str, got: &Value, of: &Value| {
            for k in keys(got) {
                if of.get(&k).is_none() {
                    bad.push(format!("{at}: the default pack has no `{k}`"));
                }
            }
        };

        // type: fonts exist, and the families named are the files' own
        for (name, v) in values("type") {
            let at = format!("type/{name}");
            let mut fonts = og_text::fonts::Collection::new();
            let mut have = Vec::new();
            for f in v["fonts"].as_array().unwrap() {
                let Some(p) = file(&mut bad, &at, f.as_str().unwrap()) else {
                    continue;
                };
                let id = fonts
                    .add(std::sync::Arc::new(std::fs::read(&p).unwrap()))
                    .unwrap();
                have.push(fonts.family_name(id).unwrap().to_owned());
            }
            let named = v["families"]
                .as_object()
                .unwrap()
                .values()
                .chain(v.get("cjk"));
            for family in named.filter_map(Value::as_str) {
                if !have.iter().any(|h| h == family) {
                    bad.push(format!(
                        "{at}: no font is family \"{family}\" (the files: {have:?})"
                    ));
                }
            }
            unknown(
                &mut bad,
                &at,
                &v["fontFamily"],
                &pack["theme"]["fontFamily"],
            );
            unknown(&mut bad, &at, &v["tracking"], &pack["theme"]["tracking"]);
        }
        for (name, v) in values("sound") {
            let at = format!("sound/{name}");
            unknown(&mut bad, &at, &v["sounds"], &pack["sounds"]);
            for cue in v["sounds"].as_object().unwrap().values() {
                for c in cue["clips"].as_array().into_iter().flatten() {
                    file(&mut bad, &at, c.as_str().unwrap());
                }
            }
        }
        for (name, v) in values("effects") {
            for t in v["textures"].as_array().unwrap() {
                file(&mut bad, &format!("effects/{name}"), t.as_str().unwrap());
            }
        }
        for (name, v) in values("icons") {
            let at = format!("icons/{name}");
            let set = v["set"].as_str().unwrap();
            if !templates.join(set.trim_start_matches('@')).exists() {
                bad.push(format!("{at}: no icon set {set}"));
            }
            unknown(&mut bad, &at, &v["colors"], &pack["theme"]["colors"]);
        }
        let slots: Vec<String> = keys(&values("motion")[0].1["variants"]);
        for (name, v) in values("motion") {
            let at = format!("motion/{name}");
            unknown(&mut bad, &at, &v["variants"], &pack["variants"]);
            if keys(&v["variants"]) != slots {
                bad.push(format!("{at}: sets other motion slots than {slots:?}"));
            }
        }
        // the slot dimensions: any declared variants must exist in the default pack
        for dim in og_ui_next::theme::SLOT_DIMENSIONS {
            for (name, v) in values(dim) {
                let at = format!("{dim}/{name}");
                if let Some(vars) = v.get("variants") {
                    unknown(&mut bad, &at, vars, &pack["variants"]);
                }
            }
        }
        for (name, v) in values("shape") {
            if keys(&v["radius"]) != keys(&pack["theme"]["radius"]) {
                bad.push(format!(
                    "shape/{name}: radius keys differ from the default pack's"
                ));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
