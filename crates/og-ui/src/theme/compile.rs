//! The theme compiler: compiles a resolved theme recipe's token dimensions
//! (`color`, `shape`, `surface`, `type`, `motion`, `effects`, `sound`, `icons`,
//! `density`, `layout`) into a native pack layer. `shape` and `surface` dress
//! the default pack's `Surface.*` / `Type.*` grammar; a recipe refines them in
//! its own `pack.variants`.

use super::color::*;
use super::*;
use serde_json::json;

/// Surface grammar slots whose box corners follow the `shape` dimension.
const PANEL_CORNER_SLOTS: [&str; 1] = ["Surface.window"];
const BOX_CORNER_SLOTS: [&str; 7] = [
    "Surface.plate",
    "Surface.well",
    "Surface.slot",
    "Surface.face",
    "Surface.control",
    "Surface.key",
    "Surface.tag",
];
const CAPSULE_TRACK_SLOTS: [&str; 3] = ["Surface.track", "Surface.meter", "Surface.fill"];

fn default_variants() -> Map<String, Value> {
    crate::pack::PackBlob::default_cached()
        .variants
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect()
}

fn has_corner_token(classes: &str) -> bool {
    classes
        .split_ascii_whitespace()
        .any(|t| t.starts_with("corner-"))
}

fn prepend_corner(classes: &str, corner: &str) -> String {
    if corner.is_empty() || corner == "corner-round" || has_corner_token(classes) {
        return classes.to_owned();
    }
    format!("{corner} {classes}")
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn apply_stepped_capsule(classes: &str, corner: &str) -> String {
    let mut replaced = classes
        .split_ascii_whitespace()
        .map(|t| {
            if t == "rounded-capsule" {
                "rounded-control"
            } else {
                t
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    if !corner.is_empty() && !has_corner_token(&replaced) {
        replaced = format!("{corner} {replaced}");
    }
    replaced
}

fn swap_display_classes(classes: &str) -> Option<String> {
    let tokens: Vec<&str> = classes.split_ascii_whitespace().collect();
    if !tokens.contains(&"font-display") {
        return None;
    }
    let is_large_heading = tokens.iter().any(|t| {
        matches!(
            *t,
            "text-title"
                | "text-3xl"
                | "text-4xl"
                | "text-5xl"
                | "text-6xl"
                | "text-7xl"
                | "text-8xl"
        ) || t.starts_with("text-display-")
    });
    let is_numeral = tokens.contains(&"tabular-nums");
    if !is_large_heading || is_numeral {
        Some(
            tokens
                .into_iter()
                .map(|t| {
                    if t == "font-display" {
                        "font-rounded"
                    } else {
                        t
                    }
                })
                .collect::<Vec<_>>()
                .join(" "),
        )
    } else {
        None
    }
}

/// Heavy comic/bubble display fonts collapse into unreadable blobs below ~24px
/// and on compact tabular numerals: every default-pack or surface-compiled slot
/// that sets `font-display` smaller than a display heading, or on
/// `tabular-nums`, is written again with `font-rounded`.
fn swap_heavy_display(out: &mut Map<String, Value>, defaults: &Map<String, Value>) {
    for (slot, val) in defaults {
        if out.contains_key(slot) {
            continue;
        }
        if let Some(classes) = val.as_str()
            && let Some(swapped) = swap_display_classes(classes)
        {
            out.insert(slot.clone(), Value::String(swapped));
        }
    }
    let existing: Vec<(String, String)> = out
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
        .collect();
    for (slot, classes) in existing {
        if let Some(swapped) = swap_display_classes(&classes) {
            out.insert(slot, Value::String(swapped));
        }
    }
}

/// Compiles a resolved theme recipe into a native pack layer with one
/// palette, dark or light by its tone, from the OKLCH palette engine and the
/// token dimensions.
pub fn compile(recipe: &Map<String, Value>, read: &mut Read) -> Result<Theme, String> {
    let mut dim = |name: &str| -> Result<Option<Map<String, Value>>, String> {
        let Some(v) = recipe.get(name).and_then(Value::as_str) else {
            return Ok(None);
        };
        let src = Source::Dimension(name, v);
        load(read, &src)
            .map(Some)
            .map_err(|e| format!("{name} \"{v}\": no such value ({e})"))
    };

    // Every picked value is read, so a name with no file is an error.
    let shape_doc = dim("shape")?;
    let surface_doc = dim("surface")?;
    let ty = dim("type")?;
    let motion = dim("motion")?;
    let effects = dim("effects")?;
    let sound = dim("sound")?;
    let icons = dim("icons")?;
    let density = dim("density")?;
    let layout_doc = dim("layout")?;

    let empty = Map::new();
    let color = recipe
        .get("color")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let col = |k: &str| color.get(k).and_then(Value::as_str);
    let tone = col("tone").map(str::to_owned);
    if let Some(t) = &tone
        && t != "dark"
        && t != "light"
    {
        return Err(format!("color.tone: \"{t}\" is neither dark nor light"));
    }
    let dark = tone.as_deref() != Some("light");
    // A value as the theme's tone draws it: its light or its dark form.
    fn pair(dark: bool, light: impl Into<String>, on_dark: impl Into<String>) -> Value {
        Value::String(if dark { on_dark.into() } else { light.into() })
    }

    let mut pack = Map::new();
    pack.insert(
        "about".into(),
        json!(
            recipe
                .get("about")
                .cloned()
                .unwrap_or(json!("A compiled theme recipe."))
        ),
    );
    if let Some(t) = &tone {
        pack.insert("tone".into(), json!(t));
    }

    // 1. The OKLCH palette (seeds, `color.variant`, `neutralChroma`)
    let mut seeds = Map::new();
    for (key, seed) in [
        ("source", "primary"),
        ("accent", "accent"),
        ("neutral", "neutral"),
        ("danger", "danger"),
        ("warn", "warn"),
        ("success", "success"),
        ("info", "info"),
        ("team", "team"),
        ("hud", "hud"),
    ] {
        if let Some(c) = col(key) {
            lch(c).map_err(|e| format!("color.{key}: {e}"))?;
            seeds.insert(seed.into(), json!(c));
        }
    }
    if !seeds.is_empty() {
        pack.insert("seeds".into(), Value::Object(seeds));
    }

    let variant = col("variant").map(ColorVariant::parse).unwrap_or_default();
    let neutral_chroma = color
        .get("neutralChroma")
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    if col("variant").is_some() {
        pack.insert("colorVariant".into(), json!(variant.as_str()));
    }
    if let Some(nc) = neutral_chroma {
        pack.insert("neutralChroma".into(), json!(nc));
    }
    let palette_spec = PaletteSpec {
        primary: col("source").map(str::to_owned),
        accent: col("accent").map(str::to_owned),
        neutral: col("neutral").map(str::to_owned),
        danger: col("danger").map(str::to_owned),
        warn: col("warn").map(str::to_owned),
        success: col("success").map(str::to_owned),
        info: col("info").map(str::to_owned),
        team: col("team").map(str::to_owned),
        hud: col("hud").map(str::to_owned),
        variant,
        neutral_chroma,
    };

    let palette = generate_palette(&palette_spec, dark);

    let mut theme = Map::new();
    let mut variants = Map::new();
    let mut colors = Map::new();

    // The complete palette, whenever the recipe states its colours.
    if !color.is_empty() {
        colors.extend(palette.clone());
        // High-contrast ink overrides (`prefers-contrast: more`).
        let mut more = Map::new();
        solve_inks(&palette, &[], dark, &mut more, true);
        set_more(&mut pack, more);
    }

    let defaults = default_variants();

    // 2. Shape corner radii and default surface corner SDF propagation
    let shape_corner = shape_doc
        .as_ref()
        .and_then(|s| s.get("corner"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let shape_panel_corner = shape_doc
        .as_ref()
        .and_then(|s| s.get("panelCorner"))
        .and_then(Value::as_str)
        .unwrap_or(shape_corner);
    let stepped_capsule = shape_doc
        .as_ref()
        .and_then(|s| s.get("steppedCapsule"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    if let Some(s) = &shape_doc {
        if let Some(radius) = s.get("radius") {
            theme.insert("radius".into(), radius.clone());
        }
        if !shape_panel_corner.is_empty() && shape_panel_corner != "corner-round" {
            for slot in PANEL_CORNER_SLOTS {
                if let Some(base) = defaults.get(slot).and_then(Value::as_str) {
                    variants.insert(
                        slot.into(),
                        Value::String(prepend_corner(base, shape_panel_corner)),
                    );
                }
            }
        }
        if !shape_corner.is_empty() && shape_corner != "corner-round" {
            for slot in BOX_CORNER_SLOTS {
                if let Some(base) = defaults.get(slot).and_then(Value::as_str) {
                    variants.insert(
                        slot.into(),
                        Value::String(prepend_corner(base, shape_corner)),
                    );
                }
            }
        }
        if stepped_capsule {
            for slot in CAPSULE_TRACK_SLOTS {
                if let Some(base) = defaults.get(slot).and_then(Value::as_str) {
                    variants.insert(
                        slot.into(),
                        Value::String(apply_stepped_capsule(base, shape_corner)),
                    );
                }
            }
        }
    }

    // 3. Surface grammar preset (`surface` dimension), preserving `shape` corners
    // whenever the preset does not declare an explicit `corner-*` of its own.
    if let Some(surf) = &surface_doc {
        if let Some(Value::Object(t)) = surf.get("theme") {
            for (k, v) in t {
                deep(theme.entry(k.clone()).or_insert(json!({})), v);
            }
        }
        if let Some(Value::Object(v)) = surf.get("variants") {
            for (slot, classes) in v {
                let Some(raw) = classes.as_str() else {
                    variants.insert(slot.clone(), classes.clone());
                    continue;
                };
                let dressed = if PANEL_CORNER_SLOTS.contains(&slot.as_str()) {
                    prepend_corner(raw, shape_panel_corner)
                } else if BOX_CORNER_SLOTS.contains(&slot.as_str()) {
                    prepend_corner(raw, shape_corner)
                } else if stepped_capsule && CAPSULE_TRACK_SLOTS.contains(&slot.as_str()) {
                    apply_stepped_capsule(raw, shape_corner)
                } else {
                    raw.to_owned()
                };
                variants.insert(slot.clone(), Value::String(dressed));
            }
        }
    }

    // 4. Typography (`type` dimension)
    if let Some(t) = &ty {
        for k in ["fontFamily", "tracking"] {
            if let Some(Value::Object(m)) = t.get(k)
                && !m.is_empty()
            {
                theme.insert(k.into(), Value::Object(m.clone()));
            }
        }
        if let Some(f) = t.get("fonts") {
            pack.insert("fonts".into(), f.clone());
        }
        if let Some(Value::Object(t_theme)) = t.get("theme") {
            for (k, v) in t_theme {
                deep(theme.entry(k.clone()).or_insert(json!({})), v);
            }
        }
    }

    // An ultra-heavy novelty display face keeps `font-display` to display headings.
    if matches!(
        recipe.get("type").and_then(Value::as_str),
        Some("cartoon" | "bubble" | "comic" | "rounded-display")
    ) {
        swap_heavy_display(&mut variants, &defaults);
    }

    // 5. Layout, Motion & Density dimensions
    for d in [&layout_doc, &motion, &density].into_iter().flatten() {
        if let Some(layout) = d.get("layout") {
            deep(pack.entry("layout").or_insert(json!({})), layout);
        }
        if let Some(Value::Object(v)) = d.get("variants") {
            for (slot, classes) in v {
                variants.insert(slot.clone(), classes.clone());
            }
        }
        if let Some(Value::Object(t)) = d.get("theme") {
            for (k, v) in t {
                deep(theme.entry(k.clone()).or_insert(json!({})), v);
            }
        }
    }

    // 6. Sound dimension
    if let Some(s) = sound.as_ref().and_then(|s| s.get("sounds")) {
        pack.insert("sounds".into(), s.clone());
    }

    // 7. Icons dimension (resolves against the generated palette)
    if let Some(i) = &icons {
        if let Some(set) = i.get("set") {
            pack.insert("iconSet".into(), set.clone());
        }
        if let Some(sheet) = i.get("sheet") {
            pack.insert("iconSheet".into(), sheet.clone());
        }
        if let Some(Value::Object(cs)) = i.get("colors") {
            for (k, v) in cs {
                let v = v.as_str().unwrap_or_default();
                let resolved = if v.starts_with('#') {
                    json!(v)
                } else if v == "outline" {
                    // The icon's outline: the page's ink on a light palette,
                    // its ground on a dark one.
                    let role = if dark { "bg" } else { "fg" };
                    json!(
                        palette
                            .get(role)
                            .and_then(Value::as_str)
                            .unwrap_or(if dark { "#090d16" } else { "#111827" })
                    )
                } else {
                    match palette.get(v) {
                        Some(c) => c.clone(),
                        None => {
                            return Err(format!(
                                "icons.colors.{k}: \"{v}\" is no colour or palette role"
                            ));
                        }
                    }
                };
                colors.insert(k.clone(), resolved);
            }
        }
    }

    // 8. Effects dimension (particle/effect textures, text glow & elevation shadow personality, by tone)
    // Surface presets that declared their own shadow tokens take precedence
    // over the generic effects shadow fallback.
    if let Some(ef) = &effects {
        if let Some(textures) = ef.get("textures").and_then(Value::as_array) {
            let mut fx_images = Map::new();
            for (idx, tex) in textures.iter().enumerate() {
                let Some(src) = tex.as_str() else {
                    continue;
                };
                let entry = json!({ "src": src, "slice": 0, "tint": true });
                fx_images.insert(format!("fx-preset-{idx}"), entry.clone());
                if idx == 0 {
                    fx_images.insert("fx-primary".into(), entry.clone());
                } else if idx == 1 {
                    fx_images.insert("fx-secondary".into(), entry);
                }
            }
            if !fx_images.is_empty() {
                deep(
                    pack.entry("images").or_insert(json!({})),
                    &Value::Object(fx_images),
                );
            }
        }
        let is_pixel = ef.get("pixel").and_then(Value::as_bool).unwrap_or(false);
        let accent = palette
            .get("accent")
            .and_then(Value::as_str)
            .unwrap_or(if dark { "#6ea8ff" } else { "#2563eb" });
        let (light_accent, dark_accent) = (accent, accent);

        let glow = ef.get("textGlow").and_then(Value::as_f64).unwrap_or(0.0);
        if glow > 0.0 {
            let blur = (glow * 22.0).round().clamp(4.0, 16.0) as u32;
            let dark_alpha = (glow.clamp(0.0, 1.0) * 230.0).round() as u8;
            let light_alpha = (glow.clamp(0.0, 1.0) * 90.0).round() as u8;
            let mut ts = Map::new();
            ts.insert(
                "glow".into(),
                pair(
                    dark,
                    format!("0 0 {blur}px {light_accent}{light_alpha:02x}"),
                    format!("0 0 {blur}px {dark_accent}{dark_alpha:02x}"),
                ),
            );
            deep(
                theme.entry("textShadow").or_insert(json!({})),
                &Value::Object(ts),
            );
        }

        if let Some(kind) = ef.get("shadow").and_then(Value::as_str) {
            let mut sh = Map::new();
            match kind {
                "none" if is_pixel => {
                    sh.insert(
                        "panel".into(),
                        pair(dark, "0 4px 0 0 #3a200c4d", "0 4px 0 0 #070510b3"),
                    );
                    sh.insert(
                        "plate".into(),
                        pair(dark, "0 3px 0 0 #3a200c40", "0 3px 0 0 #07051099"),
                    );
                    sh.insert(
                        "float".into(),
                        pair(dark, "0 3px 0 0 #3a200c4d", "0 3px 0 0 #070510a6"),
                    );
                    sh.insert(
                        "overlay".into(),
                        pair(dark, "0 5px 0 0 #3a200c59", "0 5px 0 0 #070510cc"),
                    );
                    sh.insert(
                        "raise".into(),
                        pair(dark, "0 2px 0 0 #3a200c40", "0 2px 0 0 #0705108c"),
                    );
                    sh.insert(
                        "raise-hover".into(),
                        pair(dark, "0 3px 0 0 #3a200c52", "0 3px 0 0 #070510a6"),
                    );
                    for k in ["glow-sm", "glow", "glow-lg"] {
                        sh.insert(k.into(), json!("none"));
                    }
                }
                "none" => {
                    for k in [
                        "panel",
                        "plate",
                        "float",
                        "overlay",
                        "raise",
                        "raise-hover",
                        "glow-sm",
                        "glow",
                        "glow-lg",
                    ] {
                        sh.insert(k.into(), json!("none"));
                    }
                }
                "glow" => {
                    sh.insert(
                        "glow-sm".into(),
                        pair(
                            dark,
                            format!("0 0 8px 0 {light_accent}55"),
                            format!("0 0 10px 0 {dark_accent}bb"),
                        ),
                    );
                    sh.insert(
                        "glow".into(),
                        pair(
                            dark,
                            format!("0 0 14px 0 {light_accent}66"),
                            format!("0 0 16px 0 {dark_accent}cc"),
                        ),
                    );
                    sh.insert(
                        "glow-lg".into(),
                        pair(
                            dark,
                            format!("0 0 22px 0 {light_accent}77"),
                            format!("0 0 26px 0 {dark_accent}e6"),
                        ),
                    );
                    sh.insert(
                        "plate".into(),
                        pair(dark, format!("inset 0 1px 0 0 #ffffffcc, 0 0 12px -2px {light_accent}2b, 0 6px 18px -6px #0f172a24"), format!("inset 0 1px 0 0 #ffffff1f, 0 0 14px -2px {dark_accent}59, 0 6px 18px -6px #00000099")),
                    );
                    sh.insert(
                        "panel".into(),
                        pair(dark, format!("inset 0 1px 0 0 #ffffffdd, 0 0 18px -4px {light_accent}24, 0 18px 40px -14px #0f172a28"), format!("inset 0 1px 0 0 #ffffff24, 0 0 22px -4px {dark_accent}4d, 0 20px 44px -16px #000000cc")),
                    );
                }
                "soft" => {
                    sh.insert(
                        "panel".into(),
                        pair(
                            dark,
                            "inset 0 1px 0 0 #ffffffcc, 0 14px 36px -12px #0f172a28",
                            "inset 0 1px 0 0 #ffffff18, 0 18px 42px -12px #00000099",
                        ),
                    );
                    sh.insert(
                        "plate".into(),
                        pair(
                            dark,
                            "inset 0 1px 0 0 #ffffffb8, 0 6px 18px -4px #0f172a20",
                            "inset 0 1px 0 0 #ffffff14, 0 8px 22px -4px #00000073",
                        ),
                    );
                    sh.insert(
                        "float".into(),
                        pair(
                            dark,
                            "0 8px 24px -6px #0f172a24",
                            "0 10px 28px -6px #00000080",
                        ),
                    );
                }
                "drop" => {
                    sh.insert(
                        "panel".into(),
                        pair(
                            dark,
                            "0 6px 0 0 #2b124c2e, 0 16px 34px -10px #2b124c30",
                            "0 6px 0 0 #0a041899, 0 18px 36px -10px #06020fb3",
                        ),
                    );
                    sh.insert(
                        "plate".into(),
                        pair(
                            dark,
                            "0 4px 0 0 #2b124c24, 0 8px 20px -6px #2b124c24",
                            "0 4px 0 0 #0a041880, 0 10px 22px -6px #06020f99",
                        ),
                    );
                    sh.insert(
                        "raise".into(),
                        pair(dark, "0 3px 0 0 #2b124c2e", "0 3px 0 0 #0a04188c"),
                    );
                }
                _ => {}
            }
            if !sh.is_empty() {
                // Keep any explicit shadow token a `surface` preset already set,
                // filling in glow/unspecified keys from `effects`.
                let existing = theme.entry("shadow").or_insert(json!({}));
                if let Value::Object(map) = existing {
                    for (k, v) in sh {
                        map.entry(k).or_insert(v);
                    }
                }
            }
        }
    }

    if let Some(d) = density
        .as_ref()
        .and_then(|d| d.get("density").and_then(Value::as_str))
    {
        pack.insert("density".into(), json!(d));
    }

    // Every <role>-fg pair holds at least 4.5:1, alpha composited.
    if !colors.is_empty() {
        solve_pairs(&palette, dark, &mut colors);
        theme.insert("colors".into(), Value::Object(colors));
    }
    if !theme.is_empty() {
        pack.insert("theme".into(), Value::Object(theme));
    }
    if !variants.is_empty() {
        pack.insert("variants".into(), Value::Object(variants));
    }

    let over = recipe
        .get("pack")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    Ok(Theme {
        pack,
        over,
        effects: effects.map(|mut e| {
            e.remove("about");
            e
        }),
        density: density.and_then(|d| d.get("density")?.as_str().map(str::to_owned)),
    })
}
