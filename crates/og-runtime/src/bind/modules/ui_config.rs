use super::*;
use crate::host::wire::{self, FromWire};

/// The UiDesc a configure call makes: the last one's fields with the ones
/// this call gives (`null` clears a field; one left out keeps its value).
fn merged_ui_desc(mut last: wire::UiDesc, given: Option<&[u8]>) -> Result<wire::UiDesc, String> {
    let Some(bytes) = given.filter(|b| !b.is_empty()) else {
        return Ok(last);
    };
    let fields = match wire::decode::<wire::WireValue>(Some(bytes), "desc")? {
        wire::WireValue::Null => return Ok(last),
        wire::WireValue::Object(fields) => fields,
        _ => return Err("desc: expected an object".into()),
    };
    let mut nulls = Vec::new();
    for (key, value) in &fields {
        let key = key.as_str();
        // Configure replaces nested descriptions whole, not recursively.
        match key {
            "feedback" => last.feedback.clear(),
            "icons" => last.icons = None,
            "theme" => last.theme = None,
            _ => {}
        }
        if matches!(value, wire::WireValue::Null) {
            nulls.push(key);
        }
    }
    let mut r = wire::WireReader::new(bytes);
    let mut desc = wire::UiDesc::from_wire_over(&mut r, last).map_err(|e| format!("desc: {e}"))?;
    r.finish()?;
    let defaults = wire::UiDesc::default();
    for key in nulls {
        match key {
            "font" => desc.font = defaults.font,
            "displayFont" => desc.display_font = defaults.display_font,
            "monoFont" => desc.mono_font = defaults.mono_font,
            "roundedFont" => desc.rounded_font = defaults.rounded_font,
            "titleFont" => desc.title_font = defaults.title_font,
            "fallbackFonts" => desc.fallback_fonts.clear(),
            "contrast" => desc.contrast = defaults.contrast,
            "reducedMotion" => desc.reduced_motion = defaults.reduced_motion,
            "textScale" => desc.text_scale = defaults.text_scale,
            "unitScale" => desc.unit_scale = defaults.unit_scale,
            "colorVision" => desc.color_vision = defaults.color_vision,
            "colorVisionFilter" => desc.color_vision_filter = defaults.color_vision_filter,
            "colorVisionStrength" => desc.color_vision_strength = defaults.color_vision_strength,
            "icons" => desc.icons = None,
            "images" => desc.images.clear(),
            "feedback" => desc.feedback.clear(),
            "theme" => desc.theme = None,
            _ => {}
        }
    }
    Ok(desc)
}

/// The UI settings in effect, as og.ui.theme answers them: the configured
/// UiDesc's (og.ui.configure), with the page's reduced-motion and contrast
/// preferences (the host's viewport) over them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct UiSettings {
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub text_scale: f32,
    /// The UI unit in CSS px (UiDesc.unitScale, else auto by the surface).
    pub unit: f32,
    pub color_vision: wire::ColorVision,
    pub color_vision_filter: wire::ColorVisionFilter,
    pub color_vision_strength: f32,
}

impl UiSettings {
    pub(crate) fn of(u: &wire::UiDesc, page: (bool, bool)) -> UiSettings {
        UiSettings {
            high_contrast: u.contrast == wire::Contrast::High || page.1,
            reduced_motion: u.reduced_motion || page.0,
            text_scale: u.text_scale.clamp(1.0, 1.5),
            unit: 1.0,
            color_vision: u.color_vision,
            color_vision_filter: u.color_vision_filter,
            color_vision_strength: u.color_vision_strength.clamp(0.0, 1.0),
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
    let st = eng.state.borrow();
    let desc = &st.ui_desc;
    UiSettings {
        unit,
        ..UiSettings::of(desc, (v.reduced_motion, v.high_contrast))
    }
}

pub fn og_ui_configure(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let eng = engine(world)?;
    let u = merged_ui_desc(eng.state.borrow().ui_desc.clone(), desc)?;
    apply_ui_desc(&eng, u)
}

fn apply_ui_desc(eng: &Engine, u: wire::UiDesc) -> Result<(), String> {
    let atlas_of =
        |field: &str, icons: &Option<wire::IconAtlasDesc>| -> Result<Option<IconAtlas>, String> {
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
                            "{field}.font: font {h} is not an icon set (cook SVGs with file.icons)"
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
    if let Some(theme) = &u.theme {
        let refused =
            og_ui::pack::Pack::default_pack().skin_errors(&crate::present::ui::skin(theme));
        if !refused.is_empty() {
            return Err(format!(
                "theme: {} (`og api list --kind class` lists the theme's names)",
                refused.join("; ")
            ));
        }
    }
    for f in &u.feedback {
        if !f.haptic.is_empty() && og_ui::pack::parse_haptic(&f.haptic).is_none() {
            return Err(format!(
                "feedback of `{}`: no haptic is named `{}` ({})",
                f.event,
                f.haptic,
                og_ui::pack::HAPTIC_PRESETS.join(", ")
            ));
        }
    }
    let mut atlas = atlas_of("icons", &u.icons)?.unwrap_or_default();
    let mut rs = eng.render.borrow_mut();
    atlas.under = rs.ui_icons.under.take();
    rs.ui_icons = atlas;
    drop(rs);
    eng.render.borrow_mut().color_filter = UiSettings::of(&u, (false, false)).color_filter();
    let mut st = eng.state.borrow_mut();
    st.ui_desc = u.clone();
    st.ui_answers.invalidate_cached();
    let fontless = u.font.is_none()
        && u.display_font.is_none()
        && u.mono_font.is_none()
        && u.rounded_font.is_none()
        && u.title_font.is_none()
        && u.fallback_fonts.is_empty();
    let default_available = og_ui::pack::DEFAULT_FONT_ASSETS.iter().any(|f| {
        eng.assets
            .borrow()
            .bundle_for(f)
            .is_ok_and(|(bundle, _)| bundle.output(f).is_ok())
    });
    if fontless && !default_available {
        let text = "og.ui.configure: the UI has no font now, so it draws no text (every label, button and field is blank): give `font` (og.load.font) in this call or an earlier one; a field set to null is cleared, a field left out keeps its value".to_string();
        if st.ui_warned.insert(text.clone()) {
            let tick = eng.world_ref().map_or(0, |w| w.time().tick);
            st.log
                .push(json!({ "tick": tick, "warning": true, "text": text }));
        }
    }
    drop(st);
    if let Some(next) = &mut eng.render.borrow_mut().ui {
        next.invalidate_resolver();
    }
    crate::bind::i18n::apply(eng)?;
    crate::bind::modules::sync_frame_header_revs(eng.id);
    Ok(())
}
