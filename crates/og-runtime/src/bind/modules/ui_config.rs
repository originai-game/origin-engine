use super::*;
use crate::host::wire::{self, FromWire};

/// The UiDesc a configure call makes: the last one's fields with the ones
/// this call gives (`null` clears a field; one left out keeps its value).
fn merged_ui_desc(
    mut last: wire::UiDesc,
    explicit: bool,
    given: Option<&[u8]>,
) -> Result<(wire::UiDesc, bool), String> {
    let Some(bytes) = given.filter(|b| !b.is_empty()) else {
        return Ok((last, explicit));
    };
    let fields = match wire::decode::<wire::WireValue>(Some(bytes), "desc")? {
        wire::WireValue::Null => return Ok((last, explicit)),
        wire::WireValue::Object(fields) => fields,
        _ => return Err("desc: expected an object".into()),
    };
    // Scheme's presence, unlike its value, decides whether the pack may
    // choose a light palette. A null clears that explicit choice.
    let mut explicit = explicit;
    let mut nulls = Vec::new();
    for (key, value) in &fields {
        let key = key.as_str();
        if key == "scheme" {
            explicit = !matches!(value, wire::WireValue::Null);
        }
        // Configure replaces nested descriptions whole, not recursively.
        match key {
            "seeds" => last.seeds = None,
            "sounds" => last.sounds = None,
            "icons" => last.icons = None,
            _ => {}
        }
        if matches!(value, wire::WireValue::Null) {
            nulls.push(key);
        }
    }
    let mut r = wire::WireReader::new(bytes);
    let mut desc = wire::UiDesc::from_wire_over(&mut r, last).map_err(|e| format!("desc: {e}"))?;
    r.finish()?;
    // Configure's null is a clear, not a partial field's inherited base
    // (nor the numeric wire reader's NaN). Missing fields still keep last.
    let defaults = wire::UiDesc::default();
    for key in nulls {
        match key {
            "scheme" => desc.scheme = defaults.scheme,
            "font" => desc.font = defaults.font,
            "displayFont" => desc.display_font = defaults.display_font,
            "monoFont" => desc.mono_font = defaults.mono_font,
            "roundedFont" => desc.rounded_font = defaults.rounded_font,
            "fallbackFonts" => desc.fallback_fonts.clear(),
            "contrast" => desc.contrast = defaults.contrast,
            "seeds" => desc.seeds = None,
            "reducedMotion" => desc.reduced_motion = defaults.reduced_motion,
            "textScale" => desc.text_scale = defaults.text_scale,
            "unitScale" => desc.unit_scale = defaults.unit_scale,
            "colorVision" => desc.color_vision = defaults.color_vision,
            "colorVisionFilter" => desc.color_vision_filter = defaults.color_vision_filter,
            "colorVisionStrength" => desc.color_vision_strength = defaults.color_vision_strength,
            "icons" => desc.icons = None,
            "images" => desc.images.clear(),
            "style" => desc.style = defaults.style,
            "layout" => desc.layout = defaults.layout,
            "sounds" => desc.sounds = None,
            _ => {}
        }
    }
    Ok((desc, explicit))
}

/// The UI settings in effect, as og.ui.theme answers them: the configured
/// UiDesc's (og.ui.configure), with the page's reduced-motion and contrast
/// preferences (the host's viewport) over them. Made from the desc each
/// time it is asked: nothing but the desc holds them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct UiSettings {
    pub dark: bool,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub text_scale: f32,
    /// The UI unit in CSS px (UiDesc.unitScale, else auto by the surface).
    pub unit: f32,
    pub color_vision: wire::ColorVision,
    pub color_vision_filter: wire::ColorVisionFilter,
    pub color_vision_strength: f32,
    /// The configured style's id; empty for the default style.
    pub style: String,
}

impl UiSettings {
    /// `desc` under a page that prefers reduced
    /// motion or more contrast when `page` says so.
    pub(crate) fn of(u: &wire::UiDesc, style: String, page: (bool, bool)) -> UiSettings {
        UiSettings {
            dark: u.scheme == wire::Scheme::Dark,
            high_contrast: u.contrast == wire::Contrast::High || page.1,
            reduced_motion: u.reduced_motion || page.0,
            text_scale: u.text_scale.clamp(1.0, 1.5),
            unit: 1.0,
            color_vision: u.color_vision,
            color_vision_filter: u.color_vision_filter,
            color_vision_strength: u.color_vision_strength.clamp(0.0, 1.0),
            style,
        }
    }

    /// The colour vision filter over the frame; none for typical vision.
    pub(crate) fn color_filter(&self) -> Option<og_render::ColorFilter> {
        og_render::ColorFilter::new(
            og_render::ColorVision::from_name(self.color_vision.as_str()).unwrap_or_default(),
            match self.color_vision_filter {
                wire::ColorVisionFilter::Simulate => og_render::ColorVisionFilter::Simulate,
                wire::ColorVisionFilter::Correct => og_render::ColorVisionFilter::Correct,
            },
            self.color_vision_strength,
        )
    }
}

/// Engine `eng`'s UI settings in effect, under the page preferences of
/// viewport `v`, with the UI unit `unit` laid out in.
pub(crate) fn settings(eng: &Engine, v: &Viewport, unit: f32) -> UiSettings {
    let style = crate::present::ui_next::style_id(eng.id).unwrap_or_default();
    let st = eng.state.borrow();
    let desc = &st.ui_desc;
    // A game that names no scheme takes its style pack's: a pack drawn for
    // a light page keeps its art's inks on the ground it was solved for.
    let light = !st.ui_scheme_explicit
        && eng
            .assets
            .borrow()
            .styles
            .iter()
            .any(|s| s.id == style && s.light);
    let of = UiSettings::of(desc, style, (v.reduced_motion, v.high_contrast));
    UiSettings {
        unit,
        dark: of.dark && !light,
        ..of
    }
}

pub fn og_ui_configure(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let eng = engine(world)?;
    let (u, explicit) = merged_ui_desc(
        eng.state.borrow().ui_desc.clone(),
        eng.state.borrow().ui_scheme_explicit,
        desc,
    )?;
    apply_ui_desc(&eng, u, explicit)
}

fn apply_ui_desc(eng: &Engine, u: wire::UiDesc, explicit: bool) -> Result<(), String> {
    // A game's atlas (`icons`), else the style's; under either, the
    // set that draws the names it lacks (`fallbackIcons`).
    let atlas_of = |field: &str,
                    icons: &Option<wire::IconAtlasDesc>|
     -> Result<Option<IconAtlas>, String> {
        let Some(icons) = icons else {
            return Ok(None);
        };
        let texture = match icons.texture.map(|t| t as f64) {
            Some(t) => {
                let rs = eng.render.borrow();
                let i = super::assets::index_of(t)
                    .ok_or_else(|| format!("{field}.texture: {t} is not a texture"))?;
                Some(
                    *rs.textures
                        .get(i)
                        .ok_or_else(|| format!("{field}.texture: texture {t} is not alive"))?,
                )
            }
            None => None,
        };
        // An icon set (`file.icons`, loaded as a font):
        // distance-field glyphs, named by the set.
        let set = match icons.font.map(|h| h as f64) {
            Some(h) => {
                let i = super::assets::index_of(h)
                    .ok_or_else(|| format!("{field}.font: {h} is not a font"))?;
                let names = eng
                    .assets
                    .borrow()
                    .fonts
                    .get(i)
                    .map(|f| f.icons.clone())
                    .ok_or_else(|| format!("{field}.font: font {h} is not alive"))?;
                if names.is_empty() {
                    return Err(format!(
                        "{field}.font: font {h} is not an icon set (cook SVGs with an .ogt of `type icons`)"
                    ));
                }
                Some((
                    eng.assets
                        .borrow()
                        .fonts
                        .get(i)
                        .and_then(|f| f.face.clone()),
                    names,
                ))
            }
            None => None,
        };
        Ok(Some(match set {
            Some((face, names)) => IconAtlas {
                face,
                names,
                ..IconAtlas::default()
            },
            None => IconAtlas {
                texture,
                columns: icons.columns.max(1),
                rows: icons.rows.max(1),
                names: icons.names.clone(),
                pictures: icons.pictures,
                ..IconAtlas::default()
            },
        }))
    };
    let mut atlas = atlas_of("icons", &u.icons)?.unwrap_or_default();
    let mut rs = eng.render.borrow_mut();
    // The pack's icon sets stay under the game's (`pack_images`).
    atlas.under = rs.ui_icons.under.take();
    rs.ui_icons = atlas;
    drop(rs);
    eng.render.borrow_mut().color_filter =
        UiSettings::of(&u, String::new(), (false, false)).color_filter();
    let mut st = eng.state.borrow_mut();
    st.ui_desc = u.clone();
    st.ui_scheme_explicit = explicit;
    st.ui_answers = UiAnswers::default();
    // i18n::apply draws a role nothing backs in the default face.
    let fontless = u.font.is_none()
        && u.display_font.is_none()
        && u.mono_font.is_none()
        && u.rounded_font.is_none()
        && u.fallback_fonts.is_empty()
        && u.style.is_none();
    let default_available = eng
        .assets
        .borrow()
        .bundle_for(og_ui_next::pack::DEFAULT_FONT_ASSET)
        .is_ok_and(|(bundle, _)| bundle.output(og_ui_next::pack::DEFAULT_FONT_ASSET).is_ok());
    if fontless && !default_available {
        let text = "og.ui.configure: the UI has no font now, so it draws no text (every label, button and field is blank): give `font` (og.load.font) or a `style` (og.load.style, whose fonts it brings), in this call or an earlier one; a field set to null is cleared, a field left out keeps its value".to_string();
        if st.ui_warned.insert(text.clone()) {
            let tick = eng.world().map_or(0, |w| w.time().tick);
            st.log
                .push(json!({ "tick": tick, "warning": true, "text": text }));
        }
    }
    drop(st);
    if let Some(next) = &mut eng.render.borrow_mut().ui_next {
        next.invalidate_resolver();
    }
    crate::bind::i18n::apply(eng)?;
    Ok(())
}

/// A loaded style directory and the font files it ships.
pub(crate) struct LoadedStyle {
    pub id: String,
    /// Its `fonts`: the font files it ships, first first. Each is loaded
    /// once it is fetched (the web reads them after the boot,
    /// `bind::i18n::apply`).
    pub files: Vec<String>,
    pub fallback_fonts: Vec<og_ui_next::pack::FallbackFont>,
    /// Its pack's `scheme` is light: its art was drawn for a light page,
    /// which the UI takes while the game names no scheme of its own.
    pub light: bool,
    /// Its pack's `density` dimension, if set.
    pub density: Option<og_ui_next::layout::LayoutDensity>,
    /// Its pack's `layout` patch, if set.
    pub layout: Option<og_ui_next::layout::Layout>,
}

/// A loaded declarative UI layout (`og.load.layout`).
pub(crate) struct LoadedLayout {
    pub id: String,
    pub layout: og_ui_next::layout::Layout,
}

/// `og.load.style`: a cooked UI style, its atlas, fonts, icons and sounds loaded with it.
pub fn og_load_style(world: u32, path: String) -> Result<u64, String> {
    match engine(world).and_then(|eng| {
        let i = load_style(&eng, &path)?;
        docs::note_styles(&eng);
        Ok(i)
    }) {
        Ok(i) => Ok(super::assets::handle(i)),
        Err(e) => Err(e),
    }
}

/// `og.load.layout`: a cooked UI layout (`file.layout` or `@layouts/*`).
pub fn og_load_layout(world: u32, path: String) -> Result<u64, String> {
    match engine(world).and_then(|eng| {
        let i = load_layout(&eng, &path)?;
        docs::note_layouts(&eng);
        Ok(i)
    }) {
        Ok(i) => Ok(super::assets::handle(i)),
        Err(e) => Err(e),
    }
}

/// og-project.json's `ui` (ProjectStartup.ui), before GameDesc.start: its
/// pack, layout and seeds loaded and given to og.ui.configure, so the game's
/// own configure calls merge over them. None set, nothing.
pub(crate) fn configure_project(
    eng: &Engine,
    ui: &og_api::wire::ProjectStartupUi,
) -> Result<(), String> {
    let mut desc = eng.state.borrow().ui_desc.clone();
    let mut changed = false;
    if let Some(pack) = &ui.pack {
        let i = load_style(eng, pack)?;
        docs::note_styles(eng);
        desc.style = Some(super::assets::handle(i));
        changed = true;
    }
    if let Some(layout) = &ui.layout {
        let i = load_layout(eng, layout)?;
        docs::note_layouts(eng);
        desc.layout = Some(super::assets::handle(i));
        changed = true;
    }
    let mut seeds = wire::UiSeeds::default();
    let mut has_seeds = false;
    for (name, hex) in ui.seeds.iter().flatten() {
        let [r, g, b] = og_bundle::look::hex_to_linear(hex)
            .ok_or_else(|| format!("seeds.{name} '{hex}' is not #rrggbb"))?;
        let slot = match name.as_str() {
            "primary" => &mut seeds.primary,
            "accent" => &mut seeds.accent,
            "neutral" => &mut seeds.neutral,
            "danger" => &mut seeds.danger,
            "warn" => &mut seeds.warn,
            "success" => &mut seeds.success,
            "info" => &mut seeds.info,
            "team" => &mut seeds.team,
            _ => continue,
        };
        *slot = Some(wire::Color {
            r: r as f32,
            g: g as f32,
            b: b as f32,
        });
        has_seeds = true;
    }
    if has_seeds {
        desc.seeds = Some(seeds);
        changed = true;
    }
    if !changed {
        return Ok(());
    }
    let explicit = eng.state.borrow().ui_scheme_explicit;
    apply_ui_desc(eng, desc, explicit)
}

/// `og.load.style`: the style's load index, its atlas, fonts, icons and
/// sounds loaded with it (once per path).
pub(crate) fn load_style(eng: &Engine, path: &str) -> Result<usize, String> {
    let id = path.to_string();
    if let Some(i) = eng.assets.borrow().styles.iter().position(|s| s.id == id) {
        return Ok(i);
    }
    let style = read_style(eng, &id)?;
    let mut a = eng.assets.borrow_mut();
    a.styles.push(style);
    Ok(a.styles.len() - 1)
}

pub(super) fn read_style(eng: &Engine, id: &str) -> Result<LoadedStyle, String> {
    let data = {
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(id)?;
        bundle
            .pack_data(id, bytes.bytes())
            .map_err(|e| e.to_string())?
    };
    let layer = og_ui_next::pack::Layer::from_bytes(&data).map_err(|e| format!("{id}: {e}"))?;
    Ok(LoadedStyle {
        id: id.to_owned(),
        files: layer.fonts,
        fallback_fonts: layer.fallback_fonts,
        light: layer.scheme == Some(og_ui_next::pack::Scheme::Light),
        density: layer.density,
        layout: layer.layout,
    })
}

/// `og.load.layout`: the layout's load index, loaded once per path.
pub(crate) fn load_layout(eng: &Engine, path: &str) -> Result<usize, String> {
    let id = path.to_string();
    if let Some(i) = eng.assets.borrow().layouts.iter().position(|l| l.id == id) {
        return Ok(i);
    }
    let layout = read_layout(eng, &id)?;
    let mut a = eng.assets.borrow_mut();
    a.layouts.push(layout);
    Ok(a.layouts.len() - 1)
}

pub(super) fn read_layout(eng: &Engine, id: &str) -> Result<LoadedLayout, String> {
    let data = {
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(id)?;
        bundle
            .layout_data(id, bytes.bytes())
            .map_err(|e| e.to_string())?
    };
    let layout = og_ui_next::layout::Layout::from_bytes(&data).map_err(|e| format!("{id}: {e}"))?;
    Ok(LoadedLayout {
        id: id.to_owned(),
        layout,
    })
}
