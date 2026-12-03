//! The theme compiler: compiles a resolved theme recipe's dimensions
//! (`color`, `material`, `shape`, `frame`, `selection`, `heading`, `pattern`,
//! `effects`, `type`, `motion`, `sound`, `icons`, `density`, `layout`) into a
//! native pack layer. The surface dimensions compile to slot classes drawn by
//! GPU SDF corner shapes and surface shaders.

mod buttons;
mod chrome;
mod controls;
mod gameplay;
mod heading;
mod hud;
mod items;
mod look;
mod pattern;
mod recipe;
mod selection;
mod surfaces;

use super::color::*;
use super::*;
use look::Look;
use recipe::*;

/// The dimensions that carry slot classes or inline layout defaults.
pub const SLOT_DIMENSIONS: [&str; 5] = ["frame", "selection", "pattern", "heading", "layout"];

/// Compiles the surface dimensions into the pack's slot classes, each
/// class list with its whitespace collapsed.
fn compile_variants(recipe: SurfaceRecipe, out: &mut Map<String, Value>) {
    let mut set = |slot: &str, classes: String| {
        out.insert(
            slot.to_owned(),
            Value::String(
                classes
                    .split_ascii_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        );
    };
    let look = Look::new(recipe);
    surfaces::surfaces(&look, &mut set);
    buttons::buttons(&look, &mut set);
    controls::controls(&look, &mut set);
    items::items(&look, &mut set);
    chrome::chrome(&look, &mut set);
    selection::selection(&look, &mut set);
    heading::heading(&look, &mut set);
    pattern::pattern(&look, &mut set);
    hud::hud(&look, &mut set);
    gameplay::gameplay(&look, &mut set);

    // Heavy comic/bubble display fonts collapse into unreadable blobs below ~24px
    // and on compact tabular numerals: swap `font-display` -> `font-rounded` on any
    // inherited default-pack slot that is smaller than 24px or carries `tabular-nums`.
    if look.heavy_display
        && let Ok(default_pack) = serde_json::from_str::<Value>(crate::pack::design::DEFAULT_PACK)
        && let Some(defaults) = default_pack.get("variants").and_then(Value::as_object)
    {
        for (slot, val) in defaults {
            if out.contains_key(slot) {
                continue;
            }
            let Some(classes) = val.as_str() else {
                continue;
            };
            let tokens: Vec<&str> = classes.split_ascii_whitespace().collect();
            if !tokens.contains(&"font-display") {
                continue;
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
                let swapped = tokens
                    .into_iter()
                    .map(|t| {
                        if t == "font-display" {
                            "font-rounded"
                        } else {
                            t
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                out.insert(slot.clone(), Value::String(swapped));
            }
        }
    }
}

/// Compiles a resolved theme recipe into a native pack layer with one
/// palette, dark or light by its tone, from the OKLCH palette engine and the
/// slot sections.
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

    let material_name = recipe.get("material").and_then(Value::as_str);
    let shape_name = recipe.get("shape").and_then(Value::as_str);
    let frame_name = recipe.get("frame").and_then(Value::as_str);
    let selection_name = recipe.get("selection").and_then(Value::as_str);
    let heading_name = recipe.get("heading").and_then(Value::as_str);
    let pattern_name = recipe.get("pattern").and_then(Value::as_str);

    // Validate referenced dimension files exist so invalid names remain errors.
    let material_doc = dim("material")?;
    let _shape_doc = dim("shape")?;
    let ty = dim("type")?;
    let motion = dim("motion")?;
    let effects = dim("effects")?;
    let sound = dim("sound")?;
    let icons = dim("icons")?;
    let density = dim("density")?;
    let _frame_doc = dim("frame")?;
    let _selection_doc = dim("selection")?;
    let _pattern_doc = dim("pattern")?;
    let _heading_doc = dim("heading")?;
    let layout_doc = dim("layout")?;

    if let Some(Value::Object(o)) = recipe.get("ornament") {
        for v in o.values() {
            let v = v.as_str().unwrap_or_default();
            let src = Source::Dimension("ornament", v);
            load(read, &src).map_err(|e| format!("ornament \"{v}\": no such value ({e})"))?;
        }
    }

    let empty = Map::new();
    let color = recipe
        .get("color")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let col = |k: &str| color.get(k).and_then(Value::as_str);
    let tone = col("tone")
        .or_else(|| material_doc.as_ref()?.get("tone")?.as_str())
        .map(str::to_owned);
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

    let material_kind = MaterialKind::parse(material_name);
    let shape_kind = ShapeKind::parse(shape_name);
    let frame_kind = FrameKind::parse(frame_name);
    let selection_kind = SelectionKind::parse(selection_name);
    let heading_kind = HeadingKind::parse(heading_name);
    let pattern_kind = PatternKind::parse(pattern_name);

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
    let explicit_nc = color
        .get("neutralChroma")
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    let neutral_chroma = explicit_nc.or_else(|| {
        if material_name.is_some() {
            Some(material_kind.neutral_chroma())
        } else {
            None
        }
    });
    let palette_spec = PaletteSpec {
        primary: col("source").map(str::to_owned),
        accent: col("accent").map(str::to_owned),
        neutral: col("neutral").map(str::to_owned),
        danger: col("danger").map(str::to_owned),
        variant,
        neutral_chroma,
        ..Default::default()
    };

    let palette = generate_palette(&palette_spec, dark);

    let mut theme = Map::new();
    let mut variants = Map::new();
    let mut colors = Map::new();

    // Populate the complete palette whenever color or material is configured.
    if !color.is_empty() || material_name.is_some() {
        colors.extend(palette.clone());
        // High-contrast ink overrides (`prefers-contrast: more`).
        let mut more = Map::new();
        solve_inks(&palette, &[], dark, &mut more, true);
        set_more(&mut pack, more);
    }

    // 2. Shape corner radii
    if shape_name.is_some() {
        theme.insert("radius".into(), shape_kind.radius_table());
    }

    // 3. Typography (`type` dimension)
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

    // 4. The surface dimensions' slot classes
    let is_pixel = material_kind == MaterialKind::Pixel
        || effects
            .as_ref()
            .and_then(|e| e.get("pixel"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let has_glow = effects
        .as_ref()
        .and_then(|e| e.get("shadow"))
        .and_then(Value::as_str)
        == Some("glow");
    let motion_name = recipe.get("motion").and_then(Value::as_str);
    let is_stepped = motion_name == Some("stepped") || is_pixel;
    let type_name = recipe.get("type").and_then(Value::as_str);
    let heavy_display = matches!(
        type_name,
        Some("cartoon" | "bubble" | "comic" | "rounded-display")
    );
    let switch_motion = motion
        .as_ref()
        .and_then(|m| m.get("params"))
        .and_then(|p| p.get("switch-motion"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(if is_stepped {
            "transition-transform duration-0"
        } else {
            "transition-transform ease-spring-[520,32]"
        })
        .to_owned();

    if material_name.is_some()
        || shape_name.is_some()
        || frame_name.is_some()
        || selection_name.is_some()
        || heading_name.is_some()
        || pattern_name.is_some()
    {
        let surfaces = SurfaceRecipe {
            panel_marks: ornament_marks(recipe, "panel"),
            plate_marks: ornament_marks(recipe, "plate"),
            slot_marks: ornament_marks(recipe, "slot"),
            material: material_kind,
            shape: shape_kind,
            frame: frame_kind,
            selection: selection_kind,
            heading: heading_kind,
            pattern: pattern_kind,
            dark,
            has_glow,
            is_pixel,
            is_stepped,
            heavy_display,
            switch_motion,
        };
        compile_variants(surfaces, &mut variants);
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

    // 8. Effects dimension (text glow & elevation shadow personality, by tone)
    if let Some(ef) = &effects {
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
                "soft" if material_kind == MaterialKind::Wood => {
                    sh.insert(
                        "panel".into(),
                        pair(
                            dark,
                            "inset 0 1px 0 0 #fff7e6cc, 0 16px 38px -12px #2b180838",
                            "inset 0 1px 0 0 #f0c46324, 0 20px 46px -12px #0a0502b3",
                        ),
                    );
                    sh.insert(
                        "plate".into(),
                        pair(
                            dark,
                            "inset 0 1px 0 0 #fff7e6b8, 0 6px 18px -4px #2b18082b",
                            "inset 0 1px 0 0 #f0c4631c, 0 8px 22px -4px #0a05028c",
                        ),
                    );
                    sh.insert(
                        "float".into(),
                        pair(
                            dark,
                            "0 8px 24px -6px #2b180830",
                            "0 10px 28px -6px #0a050299",
                        ),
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
                "drop" if material_kind == MaterialKind::Flat => {
                    // Flat: a solid ink drop
                    sh.insert(
                        "panel".into(),
                        pair(
                            dark,
                            "0 5px 0 0 #1e122bcc, 0 14px 28px -10px #1e122b33",
                            "0 5px 0 0 #09040fe0, 0 16px 32px -10px #000000b3",
                        ),
                    );
                    sh.insert(
                        "plate".into(),
                        pair(dark, "0 4px 0 0 #1e122bb3", "0 4px 0 0 #09040fcc"),
                    );
                    sh.insert(
                        "raise".into(),
                        pair(dark, "0 3px 0 0 #1e122bcc", "0 3px 0 0 #09040fe0"),
                    );
                }
                "drop" => {
                    // Otherwise: a berry-violet drop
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
                deep(
                    theme.entry("shadow").or_insert(json!({})),
                    &Value::Object(sh),
                );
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
        // Themes draw on the GPU: no art spec.
        art: Value::Null,
        over,
        effects: effects.map(|mut e| {
            e.remove("about");
            e
        }),
        density: density.and_then(|d| d.get("density")?.as_str().map(str::to_owned)),
    })
}
