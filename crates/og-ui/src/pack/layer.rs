//! Built-in UI pack layer (design tokens, shared icons, glyphs, shapes, FX, and subtle UI SFX).
use super::*;

#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub theme: Map<String, Value>,
    pub contrast: Map<String, Value>,
    /// Canonical face IDs, in fallback order.
    pub fonts: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub icon_set: Option<String>,
    pub icon_sheet: Option<IconSheet>,
    pub images: BTreeMap<String, NineSlice>,
    pub materials: BTreeMap<String, String>,
    pub effects: BTreeMap<String, String>,
    /// Global UI interaction event sounds under `""`.
    pub sounds: BTreeMap<String, Sounds>,
    pub haptics: BTreeMap<String, Haptics>,
    /// Multi-stop keyframe animations (`animate-<name>`).
    pub keyframes: BTreeMap<String, Vec<crate::motion::KeyframeStop>>,
}

impl Layer {
    /// Default engine pack, decoded directly from the embedded binary
    /// `default/pack.ogp` blob with zero runtime JSON parsing.
    pub fn default_pack() -> Layer {
        super::blob::PackBlob::default_cached().to_layer()
    }

    pub fn role_families(&self) -> [Vec<String>; 4] {
        let list = |key: &str| -> Vec<String> {
            self.theme
                .get("fontFamily")
                .and_then(|f| f.get(key))
                .and_then(Value::as_str)
                .map(|l| {
                    l.split(',')
                        .map(|n| n.trim().trim_matches(['"', '\'']).to_owned())
                        .filter(|n| !n.is_empty())
                        .collect()
                })
                .unwrap_or_default()
        };
        ["sans", "display", "mono", "rounded"].map(list)
    }

    pub fn font_family(&self, key: &str) -> Option<String> {
        let list = self.theme.get("fontFamily")?.get(key)?.as_str()?;
        (!list.trim().is_empty()).then(|| list.trim().to_owned())
    }

    pub fn assets(&self) -> Vec<&str> {
        let mut out = self.unnamed_assets();
        out.extend(self.fonts.iter().map(String::as_str));
        for resources in [&self.materials, &self.effects] {
            out.extend(resources.values().map(String::as_str));
        }
        out.extend(self.images.values().map(|n| n.src.as_str()));
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The assets no class names: the icon sets, the input glyphs (the
    /// player's device picks one) and the interaction sounds. Whether a
    /// game draws or plays one is known only as it runs, so the web reads
    /// them after its boot.
    pub fn unnamed_assets(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.icons.values().map(String::as_str).collect();
        out.extend(self.icon_set.as_deref());
        out.extend(self.icon_sheet.as_ref().map(|s| s.src.as_str()));
        for sounds in self.sounds.values() {
            out.extend(
                sounds
                    .values()
                    .flat_map(|s| s.clips.iter().map(String::as_str)),
            );
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

pub(super) fn merge(have: &mut Map<String, Value>, over: &Map<String, Value>) {
    for (section, v) in over {
        match (have.get_mut(section), v) {
            (Some(Value::Object(h)), Value::Object(o)) => h.extend(o.clone()),
            (_, v) => {
                have.insert(section.clone(), v.clone());
            }
        }
    }
}
