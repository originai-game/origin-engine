//! Binary style pack blob (`OGPK` v5) and compiled theme tables.
//!
//! Replaces runtime JSON deserialization of `default/pack.json` with a compact,
//! deterministic little-endian binary blob (`default/pack.ogp`) plus typed
//! [`CompiledTheme`] tables that can be queried directly without touching
//! `serde_json` or CSS parsers.

use super::{FrameLayer, FrameMode, Haptics, IconSheet, Layer, NineSlice, Sound, Sounds};
use crate::motion::KeyframeStop;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Magic header for binary style pack blobs (`"OGPK"`).
pub const PACK_BLOB_MAGIC: [u8; 4] = *b"OGPK";

/// Binary format version for [`PackBlob`].
pub const PACK_BLOB_VERSION: u32 = 7;

/// Pre-compiled binary default pack, embedded directly in the binary.
pub const DEFAULT_PACK_BLOB: &[u8] = include_bytes!("../../default/pack.ogp");

/// A spacing or size token: either a fixed point value or per-density values
/// `[compact, comfortable, touch, pad]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DensityScale {
    Fixed(f32),
    PerDensity([f32; 4]),
}

impl DensityScale {
    /// Returns the `[compact, comfortable, touch, pad]` tuple for this scale.
    pub fn per_density(self) -> [f32; 4] {
        match self {
            Self::Fixed(v) => [v; 4],
            Self::PerDensity(a) => a,
        }
    }

    /// Returns the comfortable (default) point value.
    pub fn comfortable(self) -> f32 {
        match self {
            Self::Fixed(v) => v,
            Self::PerDensity(a) => a[1],
        }
    }
}

/// Typed, pre-parsed Tailwind theme tokens with zero runtime JSON/CSS parsing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompiledTheme {
    pub rem_px: Option<f32>,
    pub spacing_px: Option<f32>,
    /// Pre-parsed sRGB8 RGBA colors (`[r, g, b, a]`).
    pub colors: BTreeMap<String, [u8; 4]>,
    pub space: BTreeMap<String, DensityScale>,
    pub size: BTreeMap<String, DensityScale>,
    pub radius: BTreeMap<String, f32>,
    /// `[size_px, unitless_line_height]`.
    pub font_size: BTreeMap<String, [f32; 2]>,
    pub font_weight: BTreeMap<String, f32>,
    pub font_family: BTreeMap<String, String>,
    pub tracking: BTreeMap<String, f32>,
    pub leading: BTreeMap<String, f32>,
    pub blur: BTreeMap<String, f32>,
    pub perspective: BTreeMap<String, f32>,
    pub aspect: BTreeMap<String, f32>,
    pub shadow: BTreeMap<String, String>,
    pub inset_shadow: BTreeMap<String, String>,
    pub drop_shadow: BTreeMap<String, String>,
    pub text_shadow: BTreeMap<String, String>,
    pub duration_ms: BTreeMap<String, f32>,
    pub ease: BTreeMap<String, [f32; 4]>,
    pub spring: BTreeMap<String, [f32; 3]>,
    pub breakpoints: BTreeMap<String, f32>,
    pub container: BTreeMap<String, f32>,
    pub opacity: BTreeMap<String, f32>,
    pub scale: BTreeMap<String, f32>,
    pub stroke: BTreeMap<String, f32>,
}

/// Binary-serializable default engine pack payload (`default/pack.ogp`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackBlob {
    pub theme: CompiledTheme,
    pub contrast: CompiledTheme,
    pub fonts: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub icon_set: Option<String>,
    pub icon_sheet: Option<IconSheet>,
    pub images: BTreeMap<String, NineSlice>,
    pub materials: BTreeMap<String, String>,
    pub effects: BTreeMap<String, String>,
    pub sounds: BTreeMap<String, Sounds>,
    pub haptics: BTreeMap<String, Haptics>,
    pub keyframes: BTreeMap<String, Vec<KeyframeStop>>,
}

/// Parses `#rgb`, `#rgba`, `#rrggbb`, or `#rrggbbaa` without invoking `og_css`.
pub fn parse_hex_rgba(text: &str) -> Option<[u8; 4]> {
    let hex = text.trim().strip_prefix('#')?.as_bytes();
    let digit = |b: u8| -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    };
    let pair = |hi: u8, lo: u8| -> Option<u8> { Some((digit(hi)? << 4) | digit(lo)?) };
    match hex.len() {
        3 => {
            let r = digit(hex[0])?;
            let g = digit(hex[1])?;
            let b = digit(hex[2])?;
            Some([(r << 4) | r, (g << 4) | g, (b << 4) | b, 255])
        }
        4 => {
            let r = digit(hex[0])?;
            let g = digit(hex[1])?;
            let b = digit(hex[2])?;
            let a = digit(hex[3])?;
            Some([(r << 4) | r, (g << 4) | g, (b << 4) | b, (a << 4) | a])
        }
        6 => Some([
            pair(hex[0], hex[1])?,
            pair(hex[2], hex[3])?,
            pair(hex[4], hex[5])?,
            255,
        ]),
        8 => Some([
            pair(hex[0], hex[1])?,
            pair(hex[2], hex[3])?,
            pair(hex[4], hex[5])?,
            pair(hex[6], hex[7])?,
        ]),
        _ => None,
    }
}

/// Formats `[r, g, b, a]` as `#rrggbb` (when `a == 255`) or `#rrggbbaa`.
pub fn rgba_to_hex([r, g, b, a]: [u8; 4]) -> String {
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    }
}

/// Parses a color string from a pack theme map (fast hex path, CSS fallback for custom packs).
fn parse_theme_color(text: &str) -> Option<[u8; 4]> {
    if let Some(rgba) = parse_hex_rgba(text) {
        return Some(rgba);
    }
    let lit = og_css::color::parse_str(text).ok()?.literal()?;
    let [r, g, b] = lit.rgb;
    let a = (lit.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some([r, g, b, a])
}

impl CompiledTheme {
    /// Returns true if all sections are empty and scalars are unset.
    pub fn is_empty(&self) -> bool {
        self.rem_px.is_none()
            && self.spacing_px.is_none()
            && self.colors.is_empty()
            && self.space.is_empty()
            && self.size.is_empty()
            && self.radius.is_empty()
            && self.font_size.is_empty()
            && self.font_weight.is_empty()
            && self.font_family.is_empty()
            && self.tracking.is_empty()
            && self.leading.is_empty()
            && self.blur.is_empty()
            && self.perspective.is_empty()
            && self.aspect.is_empty()
            && self.shadow.is_empty()
            && self.inset_shadow.is_empty()
            && self.drop_shadow.is_empty()
            && self.text_shadow.is_empty()
            && self.duration_ms.is_empty()
            && self.ease.is_empty()
            && self.spring.is_empty()
            && self.breakpoints.is_empty()
            && self.container.is_empty()
            && self.opacity.is_empty()
            && self.scale.is_empty()
            && self.stroke.is_empty()
    }

    /// Merges `over` onto `self`, overriding matching keys while preserving others.
    pub fn merge(&mut self, over: &CompiledTheme) {
        if over.rem_px.is_some() {
            self.rem_px = over.rem_px;
        }
        if over.spacing_px.is_some() {
            self.spacing_px = over.spacing_px;
        }
        self.colors
            .extend(over.colors.iter().map(|(k, v)| (k.clone(), *v)));
        self.space
            .extend(over.space.iter().map(|(k, v)| (k.clone(), *v)));
        self.size
            .extend(over.size.iter().map(|(k, v)| (k.clone(), *v)));
        self.radius
            .extend(over.radius.iter().map(|(k, v)| (k.clone(), *v)));
        self.font_size
            .extend(over.font_size.iter().map(|(k, v)| (k.clone(), *v)));
        self.font_weight
            .extend(over.font_weight.iter().map(|(k, v)| (k.clone(), *v)));
        self.font_family
            .extend(over.font_family.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.tracking
            .extend(over.tracking.iter().map(|(k, v)| (k.clone(), *v)));
        self.leading
            .extend(over.leading.iter().map(|(k, v)| (k.clone(), *v)));
        self.blur
            .extend(over.blur.iter().map(|(k, v)| (k.clone(), *v)));
        self.perspective
            .extend(over.perspective.iter().map(|(k, v)| (k.clone(), *v)));
        self.aspect
            .extend(over.aspect.iter().map(|(k, v)| (k.clone(), *v)));
        self.shadow
            .extend(over.shadow.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.inset_shadow.extend(
            over.inset_shadow
                .iter()
                .map(|(k, v)| (k.clone(), v.clone())),
        );
        self.drop_shadow
            .extend(over.drop_shadow.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.text_shadow
            .extend(over.text_shadow.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.duration_ms
            .extend(over.duration_ms.iter().map(|(k, v)| (k.clone(), *v)));
        self.ease
            .extend(over.ease.iter().map(|(k, v)| (k.clone(), *v)));
        self.spring
            .extend(over.spring.iter().map(|(k, v)| (k.clone(), *v)));
        self.breakpoints
            .extend(over.breakpoints.iter().map(|(k, v)| (k.clone(), *v)));
        self.container
            .extend(over.container.iter().map(|(k, v)| (k.clone(), *v)));
        self.opacity
            .extend(over.opacity.iter().map(|(k, v)| (k.clone(), *v)));
        self.scale
            .extend(over.scale.iter().map(|(k, v)| (k.clone(), *v)));
        self.stroke
            .extend(over.stroke.iter().map(|(k, v)| (k.clone(), *v)));
    }

    /// Returns a clone with `fontFamily.{sans,display,mono,rounded}` overridden
    /// by non-empty role names (matching `resolver::with_fonts`).
    pub fn with_font_roles(&self, roles: &[String; 4]) -> CompiledTheme {
        let mut out = self.clone();
        for (key, name) in ["sans", "display", "mono", "rounded"]
            .into_iter()
            .zip(roles)
        {
            if !name.is_empty() {
                out.font_family.insert(key.to_owned(), name.clone());
            }
        }
        out
    }

    /// Looks up a color by role name as normalized linear/sRGB float `[r, g, b, a]` in `0..=1`.
    pub fn color_rgba_f32(&self, name: &str) -> Option<[f32; 4]> {
        let [r, g, b, a] = *self.colors.get(name)?;
        Some([
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ])
    }

    /// Builds a [`CompiledTheme`] from a JSON theme object (`Layer::theme` / `Pack::theme`).
    pub fn from_map(map: &Map<String, Value>) -> CompiledTheme {
        let mut out = CompiledTheme {
            rem_px: map.get("rem").and_then(Value::as_f64).map(|v| v as f32),
            spacing_px: map.get("spacing").and_then(Value::as_f64).map(|v| v as f32),
            ..CompiledTheme::default()
        };
        if let Some(Value::Object(colors)) = map.get("colors") {
            for (k, v) in colors {
                match v {
                    Value::String(s) => {
                        if let Some(rgba) = parse_theme_color(s) {
                            out.colors.insert(k.clone(), rgba);
                        }
                    }
                    Value::Object(shades) => {
                        for (shade, sv) in shades {
                            if let Some(s) = sv.as_str()
                                && let Some(rgba) = parse_theme_color(s)
                            {
                                let key = if shade == "DEFAULT" {
                                    k.clone()
                                } else {
                                    format!("{k}-{shade}")
                                };
                                out.colors.insert(key, rgba);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let read_density = |section: &str, dst: &mut BTreeMap<String, DensityScale>| {
            if let Some(Value::Object(obj)) = map.get(section) {
                for (k, v) in obj {
                    if let Some(n) = v.as_f64() {
                        dst.insert(k.clone(), DensityScale::Fixed(n as f32));
                    } else if let Some(d) = v.as_object() {
                        let c = d.get("compact").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                        let co = d
                            .get("comfortable")
                            .and_then(Value::as_f64)
                            .unwrap_or(c as f64) as f32;
                        let t = d.get("touch").and_then(Value::as_f64).unwrap_or(co as f64) as f32;
                        let p = d.get("pad").and_then(Value::as_f64).unwrap_or(co as f64) as f32;
                        dst.insert(k.clone(), DensityScale::PerDensity([c, co, t, p]));
                    }
                }
            }
        };
        read_density("space", &mut out.space);
        read_density("size", &mut out.size);

        let read_f32 = |section: &str, dst: &mut BTreeMap<String, f32>| {
            if let Some(Value::Object(obj)) = map.get(section) {
                for (k, v) in obj {
                    if let Some(n) = v.as_f64() {
                        dst.insert(k.clone(), n as f32);
                    }
                }
            }
        };
        read_f32("radius", &mut out.radius);
        read_f32("fontWeight", &mut out.font_weight);
        read_f32("tracking", &mut out.tracking);
        read_f32("leading", &mut out.leading);
        read_f32("blur", &mut out.blur);
        read_f32("perspective", &mut out.perspective);
        read_f32("aspect", &mut out.aspect);
        read_f32("duration", &mut out.duration_ms);
        read_f32("breakpoints", &mut out.breakpoints);
        read_f32("container", &mut out.container);
        read_f32("opacity", &mut out.opacity);
        read_f32("scale", &mut out.scale);
        read_f32("stroke", &mut out.stroke);

        let read_str = |section: &str, dst: &mut BTreeMap<String, String>| {
            if let Some(Value::Object(obj)) = map.get(section) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() {
                        dst.insert(k.clone(), s.to_owned());
                    }
                }
            }
        };
        read_str("fontFamily", &mut out.font_family);
        read_str("shadow", &mut out.shadow);
        read_str("insetShadow", &mut out.inset_shadow);
        read_str("dropShadow", &mut out.drop_shadow);
        read_str("textShadow", &mut out.text_shadow);

        if let Some(Value::Object(obj)) = map.get("fontSize") {
            for (k, v) in obj {
                if let Some(n) = v.as_f64() {
                    out.font_size.insert(k.clone(), [n as f32, 1.0]);
                } else if let Some(arr) = v.as_array()
                    && arr.len() >= 2
                    && let (Some(sz), Some(lh)) = (arr[0].as_f64(), arr[1].as_f64())
                {
                    out.font_size.insert(k.clone(), [sz as f32, lh as f32]);
                }
            }
        }
        if let Some(Value::Object(obj)) = map.get("ease") {
            for (k, v) in obj {
                if let Some(arr) = v.as_array()
                    && arr.len() == 4
                    && let (Some(a), Some(b), Some(c), Some(d)) = (
                        arr[0].as_f64(),
                        arr[1].as_f64(),
                        arr[2].as_f64(),
                        arr[3].as_f64(),
                    )
                {
                    out.ease
                        .insert(k.clone(), [a as f32, b as f32, c as f32, d as f32]);
                }
            }
        }
        if let Some(Value::Object(obj)) = map.get("spring") {
            for (k, v) in obj {
                if let Some(arr) = v.as_array()
                    && (arr.len() == 2 || arr.len() == 3)
                    && let (Some(stiffness), Some(damping)) = (arr[0].as_f64(), arr[1].as_f64())
                {
                    let mass = arr.get(2).and_then(Value::as_f64).unwrap_or(1.0);
                    out.spring
                        .insert(k.clone(), [stiffness as f32, damping as f32, mass as f32]);
                }
            }
        }
        out
    }

    /// Converts back to the JSON theme object layout consumed by `Pack::theme_json`
    /// and `nsh_tailwind::tailwind::Theme::from_json_lenient`.
    pub fn to_map(&self) -> Map<String, Value> {
        let fnum = |v: f32| -> Value {
            let rounded = ((v as f64) * 10000.0).round() / 10000.0;
            if rounded.fract() == 0.0 && rounded.abs() < 1e12 {
                Value::Number((rounded as i64).into())
            } else {
                serde_json::Number::from_f64(rounded)
                    .map(Value::Number)
                    .unwrap_or(Value::Null)
            }
        };
        let mut map = Map::new();
        if let Some(rem) = self.rem_px {
            map.insert("rem".into(), fnum(rem));
        }
        if let Some(spacing) = self.spacing_px {
            map.insert("spacing".into(), fnum(spacing));
        }
        if !self.colors.is_empty() {
            let mut obj = Map::new();
            for (k, &rgba) in &self.colors {
                obj.insert(k.clone(), Value::String(rgba_to_hex(rgba)));
            }
            map.insert("colors".into(), Value::Object(obj));
        }
        let write_density =
            |map: &mut Map<String, Value>, key: &str, src: &BTreeMap<String, DensityScale>| {
                if src.is_empty() {
                    return;
                }
                let mut obj = Map::new();
                for (k, &scale) in src {
                    let val = match scale {
                        DensityScale::Fixed(v) => fnum(v),
                        DensityScale::PerDensity([c, co, t, p]) => {
                            let mut d = Map::new();
                            d.insert("compact".into(), fnum(c));
                            d.insert("comfortable".into(), fnum(co));
                            d.insert("touch".into(), fnum(t));
                            d.insert("pad".into(), fnum(p));
                            Value::Object(d)
                        }
                    };
                    obj.insert(k.clone(), val);
                }
                map.insert(key.into(), Value::Object(obj));
            };
        write_density(&mut map, "space", &self.space);
        write_density(&mut map, "size", &self.size);

        let write_f32 = |map: &mut Map<String, Value>, key: &str, src: &BTreeMap<String, f32>| {
            if src.is_empty() {
                return;
            }
            let mut obj = Map::new();
            for (k, &v) in src {
                obj.insert(k.clone(), fnum(v));
            }
            map.insert(key.into(), Value::Object(obj));
        };
        write_f32(&mut map, "radius", &self.radius);
        write_f32(&mut map, "fontWeight", &self.font_weight);
        write_f32(&mut map, "tracking", &self.tracking);
        write_f32(&mut map, "leading", &self.leading);
        write_f32(&mut map, "blur", &self.blur);
        write_f32(&mut map, "perspective", &self.perspective);
        write_f32(&mut map, "aspect", &self.aspect);
        write_f32(&mut map, "duration", &self.duration_ms);
        write_f32(&mut map, "breakpoints", &self.breakpoints);
        write_f32(&mut map, "container", &self.container);
        write_f32(&mut map, "opacity", &self.opacity);
        write_f32(&mut map, "scale", &self.scale);
        write_f32(&mut map, "stroke", &self.stroke);

        let write_str =
            |map: &mut Map<String, Value>, key: &str, src: &BTreeMap<String, String>| {
                if src.is_empty() {
                    return;
                }
                let mut obj = Map::new();
                for (k, v) in src {
                    obj.insert(k.clone(), Value::String(v.clone()));
                }
                map.insert(key.into(), Value::Object(obj));
            };
        write_str(&mut map, "fontFamily", &self.font_family);
        write_str(&mut map, "shadow", &self.shadow);
        write_str(&mut map, "insetShadow", &self.inset_shadow);
        write_str(&mut map, "dropShadow", &self.drop_shadow);
        write_str(&mut map, "textShadow", &self.text_shadow);

        if !self.font_size.is_empty() {
            let mut obj = Map::new();
            for (k, &[sz, lh]) in &self.font_size {
                obj.insert(k.clone(), Value::Array(vec![fnum(sz), fnum(lh)]));
            }
            map.insert("fontSize".into(), Value::Object(obj));
        }
        if !self.ease.is_empty() {
            let mut obj = Map::new();
            for (k, &[a, b, c, d]) in &self.ease {
                obj.insert(
                    k.clone(),
                    Value::Array(vec![fnum(a), fnum(b), fnum(c), fnum(d)]),
                );
            }
            map.insert("ease".into(), Value::Object(obj));
        }
        if !self.spring.is_empty() {
            let mut obj = Map::new();
            for (k, &[stiffness, damping, mass]) in &self.spring {
                obj.insert(
                    k.clone(),
                    Value::Array(vec![fnum(stiffness), fnum(damping), fnum(mass)]),
                );
            }
            map.insert("spring".into(), Value::Object(obj));
        }
        map
    }
}

// ---------------------------------------------------------------------------
// Deterministic little-endian binary codec for PackBlob (`OGPK` v2)
// ---------------------------------------------------------------------------

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn opt_f32(&mut self, v: Option<f32>) {
        match v {
            Some(x) => {
                self.u8(1);
                self.f32(x);
            }
            None => self.u8(0),
        }
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn opt_str(&mut self, s: Option<&str>) {
        match s {
            Some(v) => {
                self.u8(1);
                self.str(v);
            }
            None => self.u8(0),
        }
    }
    fn map_str(&mut self, m: &BTreeMap<String, String>) {
        self.u32(m.len() as u32);
        for (k, v) in m {
            self.str(k);
            self.str(v);
        }
    }
    fn map_f32(&mut self, m: &BTreeMap<String, f32>) {
        self.u32(m.len() as u32);
        for (k, &v) in m {
            self.str(k);
            self.f32(v);
        }
    }
    fn map_density(&mut self, m: &BTreeMap<String, DensityScale>) {
        self.u32(m.len() as u32);
        for (k, &v) in m {
            self.str(k);
            match v {
                DensityScale::Fixed(x) => {
                    self.u8(0);
                    self.f32(x);
                }
                DensityScale::PerDensity(a) => {
                    self.u8(1);
                    for x in a {
                        self.f32(x);
                    }
                }
            }
        }
    }
    fn theme(&mut self, t: &CompiledTheme) {
        self.opt_f32(t.rem_px);
        self.opt_f32(t.spacing_px);
        self.u32(t.colors.len() as u32);
        for (k, &rgba) in &t.colors {
            self.str(k);
            self.0.extend_from_slice(&rgba);
        }
        self.map_density(&t.space);
        self.map_density(&t.size);
        self.map_f32(&t.radius);
        self.u32(t.font_size.len() as u32);
        for (k, &[sz, lh]) in &t.font_size {
            self.str(k);
            self.f32(sz);
            self.f32(lh);
        }
        self.map_f32(&t.font_weight);
        self.map_str(&t.font_family);
        self.map_f32(&t.tracking);
        self.map_f32(&t.leading);
        self.map_f32(&t.blur);
        self.map_f32(&t.perspective);
        self.map_f32(&t.aspect);
        self.map_str(&t.shadow);
        self.map_str(&t.inset_shadow);
        self.map_str(&t.drop_shadow);
        self.map_str(&t.text_shadow);
        self.map_f32(&t.duration_ms);
        self.u32(t.ease.len() as u32);
        for (k, &arr) in &t.ease {
            self.str(k);
            for x in arr {
                self.f32(x);
            }
        }
        self.u32(t.spring.len() as u32);
        for (k, &arr) in &t.spring {
            self.str(k);
            for x in arr {
                self.f32(x);
            }
        }
        self.map_f32(&t.breakpoints);
        self.map_f32(&t.container);
        self.map_f32(&t.opacity);
        self.map_f32(&t.scale);
        self.map_f32(&t.stroke);
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| "pack blob overflow".to_owned())?;
        let slice = self
            .buf
            .get(self.pos..end)
            .ok_or_else(|| "unexpected EOF in pack blob".to_owned())?;
        self.pos = end;
        Ok(slice)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        let b: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(u32::from_le_bytes(b))
    }
    fn f32(&mut self) -> Result<f32, String> {
        let b: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(f32::from_le_bytes(b))
    }
    fn opt_f32(&mut self) -> Result<Option<f32>, String> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.f32()?)),
            t => Err(format!("invalid opt_f32 tag {t}")),
        }
    }
    fn str(&mut self) -> Result<String, String> {
        let len = self.u32()? as usize;
        let bytes = self.take(len)?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|e| format!("invalid UTF-8 in pack blob: {e}"))
    }
    fn opt_str(&mut self) -> Result<Option<String>, String> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.str()?)),
            t => Err(format!("invalid opt_str tag {t}")),
        }
    }
    fn map_str(&mut self) -> Result<BTreeMap<String, String>, String> {
        let n = self.u32()? as usize;
        let mut m = BTreeMap::new();
        for _ in 0..n {
            let k = self.str()?;
            let v = self.str()?;
            m.insert(k, v);
        }
        Ok(m)
    }
    fn map_f32(&mut self) -> Result<BTreeMap<String, f32>, String> {
        let n = self.u32()? as usize;
        let mut m = BTreeMap::new();
        for _ in 0..n {
            let k = self.str()?;
            let v = self.f32()?;
            m.insert(k, v);
        }
        Ok(m)
    }
    fn map_density(&mut self) -> Result<BTreeMap<String, DensityScale>, String> {
        let n = self.u32()? as usize;
        let mut m = BTreeMap::new();
        for _ in 0..n {
            let k = self.str()?;
            let scale = match self.u8()? {
                0 => DensityScale::Fixed(self.f32()?),
                1 => DensityScale::PerDensity([self.f32()?, self.f32()?, self.f32()?, self.f32()?]),
                t => return Err(format!("invalid density tag {t}")),
            };
            m.insert(k, scale);
        }
        Ok(m)
    }
    fn theme(&mut self) -> Result<CompiledTheme, String> {
        let rem_px = self.opt_f32()?;
        let spacing_px = self.opt_f32()?;
        let n_colors = self.u32()? as usize;
        let mut colors = BTreeMap::new();
        for _ in 0..n_colors {
            let k = self.str()?;
            let b: [u8; 4] = self.take(4)?.try_into().unwrap();
            colors.insert(k, b);
        }
        let space = self.map_density()?;
        let size = self.map_density()?;
        let radius = self.map_f32()?;
        let n_fs = self.u32()? as usize;
        let mut font_size = BTreeMap::new();
        for _ in 0..n_fs {
            let k = self.str()?;
            let sz = self.f32()?;
            let lh = self.f32()?;
            font_size.insert(k, [sz, lh]);
        }
        let font_weight = self.map_f32()?;
        let font_family = self.map_str()?;
        let tracking = self.map_f32()?;
        let leading = self.map_f32()?;
        let blur = self.map_f32()?;
        let perspective = self.map_f32()?;
        let aspect = self.map_f32()?;
        let shadow = self.map_str()?;
        let inset_shadow = self.map_str()?;
        let drop_shadow = self.map_str()?;
        let text_shadow = self.map_str()?;
        let duration_ms = self.map_f32()?;
        let n_ease = self.u32()? as usize;
        let mut ease = BTreeMap::new();
        for _ in 0..n_ease {
            let k = self.str()?;
            ease.insert(k, [self.f32()?, self.f32()?, self.f32()?, self.f32()?]);
        }
        let n_spring = self.u32()? as usize;
        let mut spring = BTreeMap::new();
        for _ in 0..n_spring {
            let k = self.str()?;
            spring.insert(k, [self.f32()?, self.f32()?, self.f32()?]);
        }
        let breakpoints = self.map_f32()?;
        let container = self.map_f32()?;
        let opacity = self.map_f32()?;
        let scale = self.map_f32()?;
        let stroke = self.map_f32()?;
        Ok(CompiledTheme {
            rem_px,
            spacing_px,
            colors,
            space,
            size,
            radius,
            font_size,
            font_weight,
            font_family,
            tracking,
            leading,
            blur,
            perspective,
            aspect,
            shadow,
            inset_shadow,
            drop_shadow,
            text_shadow,
            duration_ms,
            ease,
            spring,
            breakpoints,
            container,
            opacity,
            scale,
            stroke,
        })
    }
}

impl PackBlob {
    /// Decodes the embedded binary default pack once per process with zero JSON parsing.
    pub fn default_cached() -> &'static PackBlob {
        static CACHE: OnceLock<PackBlob> = OnceLock::new();
        CACHE.get_or_init(|| {
            PackBlob::from_bytes(DEFAULT_PACK_BLOB).expect("valid embedded default/pack.ogp")
        })
    }

    /// Converts a [`Layer`] into a binary-serializable [`PackBlob`].
    pub fn from_layer(layer: &Layer) -> PackBlob {
        PackBlob {
            theme: CompiledTheme::from_map(&layer.theme),
            contrast: CompiledTheme::from_map(&layer.contrast),
            fonts: layer.fonts.clone(),
            icons: layer.icons.clone(),
            icon_set: layer.icon_set.clone(),
            icon_sheet: layer.icon_sheet.clone(),
            images: layer.images.clone(),
            materials: layer.materials.clone(),
            effects: layer.effects.clone(),
            sounds: layer.sounds.clone(),
            haptics: layer.haptics.clone(),
            keyframes: layer.keyframes.clone(),
        }
    }

    /// Reconstructs a [`Layer`] from this binary [`PackBlob`].
    pub fn to_layer(&self) -> Layer {
        Layer {
            theme: self.theme.to_map(),
            contrast: self.contrast.to_map(),
            fonts: self.fonts.clone(),
            icons: self.icons.clone(),
            icon_set: self.icon_set.clone(),
            icon_sheet: self.icon_sheet.clone(),
            images: self.images.clone(),
            materials: self.materials.clone(),
            effects: self.effects.clone(),
            sounds: self.sounds.clone(),
            haptics: self.haptics.clone(),
            keyframes: self.keyframes.clone(),
        }
    }

    /// Serializes to deterministic little-endian `OGPK` v6 bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer(Vec::with_capacity(64 * 1024));
        w.0.extend_from_slice(&PACK_BLOB_MAGIC);
        w.u32(PACK_BLOB_VERSION);
        w.theme(&self.theme);
        w.theme(&self.contrast);
        w.u32(self.fonts.len() as u32);
        for f in &self.fonts {
            w.str(f);
        }
        w.map_str(&self.icons);
        w.opt_str(self.icon_set.as_deref());
        match &self.icon_sheet {
            Some(sheet) => {
                w.u8(1);
                w.str(&sheet.src);
                w.u32(sheet.columns);
                w.u32(sheet.rows);
                w.u8(sheet.pictures as u8);
                w.u32(sheet.names.len() as u32);
                for n in &sheet.names {
                    w.str(n);
                }
            }
            None => w.u8(0),
        }

        w.u32(self.images.len() as u32);
        for (name, img) in &self.images {
            w.str(name);
            w.str(&img.src);
            for v in img.slice {
                w.f32(v);
            }
            match img.width {
                Some(arr) => {
                    w.u8(1);
                    for v in arr {
                        w.f32(v);
                    }
                }
                None => w.u8(0),
            }
            let flags = (img.fill as u8) | ((img.tile as u8) << 1) | ((img.tint as u8) << 2);
            w.u8(flags);
            match img.size {
                Some([sw, sh]) => {
                    w.u8(1);
                    w.u32(sw);
                    w.u32(sh);
                }
                None => w.u8(0),
            }
            w.u8(match img.mode {
                FrameMode::Nine => 0,
                FrameMode::ThreeCenter => 1,
                FrameMode::Stretch => 2,
            });
            w.u8(match img.layer {
                FrameLayer::Under => 0,
                FrameLayer::Over => 1,
            });
            for v in img.content_inset {
                w.f32(v);
            }
            for v in img.fill_inset {
                w.f32(v);
            }
            w.opt_f32(img.center_width);
        }
        w.map_str(&self.materials);
        w.map_str(&self.effects);

        w.u32(self.sounds.len() as u32);
        for (scope, events) in &self.sounds {
            w.str(scope);
            w.u32(events.len() as u32);
            for (ev, sound) in events {
                w.str(ev);
                w.u32(sound.clips.len() as u32);
                for clip in &sound.clips {
                    w.str(clip);
                }
                w.f32(sound.volume[0]);
                w.f32(sound.volume[1]);
                w.f32(sound.pitch[0]);
                w.f32(sound.pitch[1]);
            }
        }

        w.u32(self.haptics.len() as u32);
        for (scope, events) in &self.haptics {
            w.str(scope);
            w.map_str(events);
        }
        w.u32(self.keyframes.len() as u32);
        for (name, stops) in &self.keyframes {
            w.str(name);
            w.u32(stops.len() as u32);
            for st in stops {
                w.f32(st.at);
                w.f32(st.tx);
                w.f32(st.ty);
                w.f32(st.sx);
                w.f32(st.sy);
                w.f32(st.rot);
                w.f32(st.opacity);
                w.f32(st.glow);
            }
        }
        w.0
    }

    /// Decodes a binary `OGPK` v6 pack blob with zero JSON parsing.
    pub fn from_bytes(bytes: &[u8]) -> Result<PackBlob, String> {
        let mut r = Reader { buf: bytes, pos: 0 };
        let magic = r.take(4)?;
        if magic != PACK_BLOB_MAGIC {
            return Err("pack blob bad magic (expected OGPK)".into());
        }
        let version = r.u32()?;
        if version != PACK_BLOB_VERSION {
            return Err(format!(
                "pack blob version {version} (expected {PACK_BLOB_VERSION})"
            ));
        }
        let theme = r.theme()?;
        let contrast = r.theme()?;
        let n_fonts = r.u32()? as usize;
        let mut fonts = Vec::with_capacity(n_fonts);
        for _ in 0..n_fonts {
            fonts.push(r.str()?);
        }
        let icons = r.map_str()?;
        let icon_set = r.opt_str()?;
        let icon_sheet = match r.u8()? {
            0 => None,
            1 => {
                let src = r.str()?;
                let columns = r.u32()?;
                let rows = r.u32()?;
                let pictures = r.u8()? != 0;
                let n_names = r.u32()? as usize;
                let mut names = Vec::with_capacity(n_names);
                for _ in 0..n_names {
                    names.push(r.str()?);
                }
                Some(IconSheet {
                    src,
                    columns,
                    rows,
                    names,
                    pictures,
                })
            }
            t => return Err(format!("invalid icon_sheet tag {t}")),
        };

        let n_images = r.u32()? as usize;
        let mut images = BTreeMap::new();
        for _ in 0..n_images {
            let name = r.str()?;
            let src = r.str()?;
            let slice = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
            let width = match r.u8()? {
                0 => None,
                1 => Some([r.f32()?, r.f32()?, r.f32()?, r.f32()?]),
                t => return Err(format!("invalid image width tag {t}")),
            };
            let flags = r.u8()?;
            let fill = (flags & 1) != 0;
            let tile = (flags & 2) != 0;
            let tint = (flags & 4) != 0;
            let size = match r.u8()? {
                0 => None,
                1 => Some([r.u32()?, r.u32()?]),
                t => return Err(format!("invalid image size tag {t}")),
            };
            let mode = match r.u8()? {
                0 => FrameMode::Nine,
                1 => FrameMode::ThreeCenter,
                2 => FrameMode::Stretch,
                t => return Err(format!("invalid image frame mode tag {t}")),
            };
            let layer = match r.u8()? {
                0 => FrameLayer::Under,
                1 => FrameLayer::Over,
                t => return Err(format!("invalid image frame layer tag {t}")),
            };
            let content_inset = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
            let fill_inset = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
            let center_width = r.opt_f32()?;
            images.insert(
                name,
                NineSlice {
                    src,
                    slice,
                    width,
                    fill,
                    tile,
                    tint,
                    size,
                    mode,
                    layer,
                    content_inset,
                    fill_inset,
                    center_width,
                },
            );
        }
        let materials = r.map_str()?;
        let effects = r.map_str()?;

        let n_sound_scopes = r.u32()? as usize;
        let mut sounds = BTreeMap::new();
        for _ in 0..n_sound_scopes {
            let scope = r.str()?;
            let n_events = r.u32()? as usize;
            let mut events = Sounds::new();
            for _ in 0..n_events {
                let ev = r.str()?;
                let n_clips = r.u32()? as usize;
                let mut clips = Vec::with_capacity(n_clips);
                for _ in 0..n_clips {
                    clips.push(r.str()?);
                }
                let volume = [r.f32()?, r.f32()?];
                let pitch = [r.f32()?, r.f32()?];
                events.insert(
                    ev,
                    Sound {
                        clips,
                        volume,
                        pitch,
                    },
                );
            }
            sounds.insert(scope, events);
        }

        let n_haptic_scopes = r.u32()? as usize;
        let mut haptics = BTreeMap::new();
        for _ in 0..n_haptic_scopes {
            let scope = r.str()?;
            let events: Haptics = r.map_str()?;
            haptics.insert(scope, events);
        }
        let n_kf = r.u32()? as usize;
        let mut keyframes = BTreeMap::new();
        for _ in 0..n_kf {
            let name = r.str()?;
            let n_stops = r.u32()? as usize;
            let mut stops = Vec::with_capacity(n_stops);
            for _ in 0..n_stops {
                stops.push(KeyframeStop {
                    at: r.f32()?,
                    tx: r.f32()?,
                    ty: r.f32()?,
                    sx: r.f32()?,
                    sy: r.f32()?,
                    rot: r.f32()?,
                    opacity: r.f32()?,
                    glow: r.f32()?,
                });
            }
            keyframes.insert(name, stops);
        }
        if r.pos != bytes.len() {
            return Err(format!(
                "trailing {} bytes in pack blob",
                bytes.len() - r.pos
            ));
        }
        Ok(PackBlob {
            theme,
            contrast,
            fonts,
            icons,
            icon_set,
            icon_sheet,
            images,
            materials,
            effects,
            sounds,
            haptics,
            keyframes,
        })
    }
}
