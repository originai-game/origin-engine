//! Native style layers, shared by the cook and both runtime hosts.
use super::*;

/// A style's optional coverage, fetched only when its text needs it.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct FallbackFont {
    pub id: String,
    pub coverage: Vec<std::ops::RangeInclusive<u32>>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Layer {
    /// Whether the layer's one palette is dark or light: how its seeds
    /// derive it. Unset takes the layers under it's.
    pub tone: Option<Tone>,
    /// Seed overrides, by name.
    pub seeds: Vec<(String, String)>,
    /// Palette variant (`tonal`, `vibrant`, `fidelity`, `muted`), kept for runtime seed re-derivation.
    #[serde(default)]
    pub color_variant: Option<String>,
    /// Neutral surface OKLCH chroma cap, kept for runtime seed re-derivation.
    #[serde(default)]
    pub neutral_chroma: Option<f32>,
    #[serde(with = "super::cooked::theme")]
    pub theme: Map<String, Value>,
    #[serde(with = "super::cooked::theme")]
    pub contrast: Map<String, Value>,
    pub variants: BTreeMap<String, String>,
    /// Canonical face IDs, in fallback order. Metadata belongs to each face.
    pub fonts: Vec<String>,
    pub fallback_fonts: Vec<FallbackFont>,
    pub icons: BTreeMap<String, String>,
    pub icon_set: Option<String>,
    #[serde(default)]
    pub icon_sheet: Option<IconSheet>,
    pub images: BTreeMap<String, NineSlice>,
    pub materials: BTreeMap<String, String>,
    pub effects: BTreeMap<String, String>,
    /// Global events under "", slot-local events under Component.slot[.variant].
    pub sounds: BTreeMap<String, Sounds>,
    pub haptics: BTreeMap<String, Haptics>,
    /// Target spacing/control density emitted onto the UI root (`density-<name>`).
    pub density: Option<crate::layout::LayoutDensity>,
    /// Optional spatial layout defaults carried by the pack or theme's `layout` dimension.
    pub layout: Option<crate::layout::Layout>,
    /// Pack-authored multi-stop keyframe animations (`animate-<name>`).
    #[serde(default)]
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
        let mut out: Vec<&str> = self.fonts.iter().map(String::as_str).collect();
        out.extend(self.fallback_fonts.iter().map(|f| f.id.as_str()));
        out.extend(self.icons.values().map(String::as_str));
        out.extend(self.icon_set.as_deref());
        out.extend(self.icon_sheet.as_ref().map(|s| s.src.as_str()));
        for resources in [&self.materials, &self.effects] {
            out.extend(resources.values().map(String::as_str));
        }
        out.extend(self.images.values().map(|n| n.src.as_str()));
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

    /// Bind canonical references to the actual reported producer outputs.
    pub fn bind_assets(&mut self, bind: impl Fn(&str) -> Option<String>) {
        let at = |p: &mut String| {
            if let Some(id) = bind(p) {
                *p = id;
            }
        };
        self.fonts.iter_mut().for_each(at);
        self.fallback_fonts.iter_mut().for_each(|f| at(&mut f.id));
        self.icons.values_mut().for_each(at);
        self.icon_set.iter_mut().for_each(at);
        if let Some(sheet) = &mut self.icon_sheet {
            at(&mut sheet.src);
        }
        for resources in [&mut self.materials, &mut self.effects] {
            resources.values_mut().for_each(at);
        }
        self.images.values_mut().for_each(|n| at(&mut n.src));
        for sounds in self.sounds.values_mut() {
            sounds
                .values_mut()
                .flat_map(|s| s.clips.iter_mut())
                .for_each(at);
        }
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

pub(super) fn variant_key(k: &str) -> bool {
    let parts: Vec<&str> = k.split('.').collect();
    let name = |p: &str| {
        !p.is_empty()
            && p.starts_with(|c: char| c.is_ascii_lowercase())
            && p.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    matches!(parts.len(), 2 | 3)
        && parts[0].starts_with(|c: char| c.is_ascii_uppercase())
        && parts[0].chars().all(|c| c.is_ascii_alphanumeric())
        && parts[1..].iter().all(|p| name(p))
}

pub(super) fn kebab(name: &str) -> bool {
    !name.is_empty()
        && name.split('-').all(|w| {
            !w.is_empty()
                && w.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}
