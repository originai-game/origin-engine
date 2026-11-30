//! Ordinary project identity, authored in og-project.json, never generated.
use super::source_schemas::procedural::{LookBase, UiLayout, UiPack};
use serde::Deserialize;
use serde_json::Value;
use std::{fmt, fs, path::Path};

pub const FILE: &str = "og-project.json";

#[derive(Debug)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{FILE}: {}: {}", self.code, self.message)
    }
}
impl std::error::Error for Error {}
fn invalid(message: impl Into<String>) -> Error {
    Error {
        code: "project_metadata_invalid",
        message: message.into(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub engine: String,
    pub name: String,
    /// The scene's look: absent, the engine's realistic rendering.
    pub look: Option<LookBase>,
    /// The UI's pack, layout and seed colours, independent of the look: absent,
    /// the default pack and layout in their own colours.
    pub ui: Option<ProjectUi>,
}

/// og-project.json's `ui`: `{ "pack"?: "@themes/<slug>" | "@styles/<slug>"
/// | { "$ogRef": "<pack>" }, "layout"?: "@layouts/<slug>" | { "$ogRef": "<layout>" },
/// "seeds"?: { "<seed>": "#rrggbb" } }`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectUi {
    /// The pack: absent, the default pack.
    pub pack: Option<UiPack>,
    /// The declarative layout: absent, the pack's layout over the engine default.
    pub layout: Option<UiLayout>,
    /// The UI's seed colours ([`og_bundle::look::UI_SEEDS`] names, sRGB
    /// hex), laid over the pack's own.
    #[serde(default)]
    pub seeds: std::collections::BTreeMap<String, String>,
}

/// `@themes/<slug>` or `@styles/<slug>`, its slug lower-case words joined
/// by single hyphens.
fn builtin_pack(id: &str) -> bool {
    let Some(slug) = id
        .strip_prefix("@themes/")
        .or_else(|| id.strip_prefix("@styles/"))
    else {
        return false;
    };
    is_slug(slug)
}

/// `@layouts/<slug>`, its slug lower-case words joined by single hyphens.
fn builtin_layout(id: &str) -> bool {
    id.strip_prefix("@layouts/").is_some_and(is_slug)
}

fn is_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.split('-').all(|w| {
            !w.is_empty()
                && w.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// Concrete x.y.z project pins only.
pub fn version(value: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let parts: Vec<_> = value.split('.').collect();
    parts.len() == 3 && parts.iter().all(|s| digits(s))
}

impl Metadata {
    /// The content refs og-project.json makes roots of the game: its
    /// look, UI pack and UI layout, by JSON pointer, ID and the kind they must be.
    pub fn refs(&self) -> Vec<(&'static str, &str, &'static str)> {
        let look = match &self.look {
            Some(LookBase::Asset(r)) => Some(("/look", r.id.as_str(), "look")),
            _ => None,
        };
        let pack = match self.ui.as_ref().and_then(|ui| ui.pack.as_ref()) {
            Some(UiPack::Asset(r)) => Some(("/ui/pack", r.id.as_str(), "pack")),
            _ => None,
        };
        let layout = match self.ui.as_ref().and_then(|ui| ui.layout.as_ref()) {
            Some(UiLayout::Asset(r)) => Some(("/ui/layout", r.id.as_str(), "layout")),
            _ => None,
        };
        look.into_iter().chain(pack).chain(layout).collect()
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let value: Value = serde_json::from_slice(bytes).map_err(|e| invalid(e.to_string()))?;
        let object = value
            .as_object()
            .ok_or_else(|| invalid("expected an object"))?;
        if !object
            .get("engine")
            .and_then(Value::as_str)
            .is_some_and(version)
        {
            return Err(Error {
                code: "no_pin",
                message: "engine must name a concrete engine version".into(),
            });
        }
        if object.get("look").is_some_and(Value::is_null) {
            return Err(invalid("look cannot be null"));
        }
        match object.get("ui") {
            Some(Value::Null) => return Err(invalid("ui cannot be null")),
            Some(Value::String(pack)) => {
                return Err(invalid(format!(
                    "ui is an object: write {{\"ui\": {{\"pack\": \"{pack}\"}}}}, or leave ui out for the default pack"
                )));
            }
            _ => {}
        }
        let metadata: Self = serde_json::from_value(value).map_err(|e| invalid(e.to_string()))?;
        if metadata.name.is_empty() {
            return Err(invalid("name must not be empty"));
        }
        if let Some(ui) = &metadata.ui {
            if ui.pack.is_none() && ui.layout.is_none() && ui.seeds.is_empty() {
                return Err(invalid(
                    "ui names neither a pack, layout nor seeds: leave it out for the default pack",
                ));
            }
            match &ui.pack {
                Some(UiPack::Builtin(id)) if !builtin_pack(id) => {
                    return Err(invalid(format!(
                        "ui.pack '{id}': expected @themes/<slug>, @styles/<slug> or a {{\"$ogRef\"}} to a pack"
                    )));
                }
                Some(UiPack::Asset(reference)) if reference.id.is_empty() => {
                    return Err(invalid("ui.pack must not be empty"));
                }
                _ => {}
            }
            match &ui.layout {
                Some(UiLayout::Builtin(id)) if !builtin_layout(id) => {
                    return Err(invalid(format!(
                        "ui.layout '{id}': expected @layouts/<slug> or a {{\"$ogRef\"}} to a layout"
                    )));
                }
                Some(UiLayout::Asset(reference)) if reference.id.is_empty() => {
                    return Err(invalid("ui.layout must not be empty"));
                }
                _ => {}
            }
            for (name, hex) in &ui.seeds {
                if !og_bundle::look::UI_SEEDS.contains(&name.as_str()) {
                    return Err(invalid(format!(
                        "ui.seeds.{name}: not a seed; one of {}",
                        og_bundle::look::UI_SEEDS.join(", ")
                    )));
                }
                let digits = hex.strip_prefix('#').unwrap_or("");
                if digits.len() != 6 || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
                    return Err(invalid(format!(
                        "ui.seeds.{name} '{hex}': expected #rrggbb"
                    )));
                }
            }
        }
        if metadata.look.as_ref().is_some_and(|look| match look {
            LookBase::Preset(s) => s.is_empty(),
            LookBase::Asset(reference) => reference.id.is_empty(),
        }) {
            return Err(invalid("look must not be empty"));
        }
        Ok(metadata)
    }

    pub fn read(root: &Path) -> Result<Self, Error> {
        Self::parse(&fs::read(root.join(FILE)).map_err(|e| invalid(e.to_string()))?)
    }
}
