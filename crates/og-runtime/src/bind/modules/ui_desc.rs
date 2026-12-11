use super::*;
use og_ui::wire::viewport as viewport_wire;
use std::collections::BTreeMap;

/// The engine whose UI frame is open; outside a frame, logs a warning that
/// `call` does nothing there on the engine that opened one last.
pub(crate) fn building(call: &str) -> Option<std::rc::Rc<Engine>> {
    let building = BUILDING.with(Cell::get);
    let target = building.or_else(|| LAST.with(Cell::get));
    let eng = target.and_then(|id| engine(id).ok())?;
    if building.is_none() {
        if let Ok(mut st) = eng.state.try_borrow_mut() {
            let text = format!(
                "{call} was called outside a system: og.ui calls build the frame the engine opens before the game's systems and closes after them, so they do nothing anywhere else"
            );
            if st.ui_warned.insert(text.clone()) {
                st.log
                    .push(json!({ "tick": 0, "warning": true, "text": text }));
            }
        }
        return None;
    }
    Some(eng)
}

pub fn og_ui_viewport(world: u32) -> crate::host::wire::Viewport {
    let css = viewport_of(world);
    let unit = engine(world).map_or(1.0, |e| unit_of(&e, &css));
    let zoomed = css.zoomed(unit);
    let max_aspect = og_ui_model::HUD_MAX_ASPECT;
    answered_for(world, |a| {
        if let Some(a) = a {
            a.viewport_typed(zoomed, max_aspect)
        } else {
            viewport_wire(&zoomed, max_aspect)
        }
    })
}

pub fn og_ui_theme(world: u32) -> crate::host::wire::UiTheme {
    let settings = match engine(world) {
        Ok(eng) => {
            let v = viewport_of(world);
            super::settings(&eng, &v, super::unit_of(&eng, &v))
        }
        Err(_) => super::UiSettings::of(&wire::UiDesc::default(), (false, false)),
    };
    let theme = engine(world)
        .ok()
        .and_then(|eng| eng.state.borrow().ui_desc.theme.clone());
    theme_wire(&settings, theme.as_ref())
}

pub fn og_ui_frame_viewport() -> Vec<u8> {
    let v = with_frame("og.ui.frameViewport", UiFrame::viewport).unwrap_or_default();
    let max_aspect = og_ui_model::HUD_MAX_ASPECT;
    answered(|a| {
        if let Some(a) = a {
            a.viewport_bytes(v, max_aspect)
        } else {
            wire::encode_value(&viewport_wire(&v, max_aspect))
        }
    })
}

struct CachedViewport {
    viewport: Viewport,
    max_aspect: f32,
    typed: wire::Viewport,
    bytes: Option<Vec<u8>>,
}

/// Unified per-engine UI descriptor cache (`UiDescCache`) backing both
/// `og_ui_viewport` and `og_ui_frame_viewport` as well as `FrameHeader`
/// revision counters (`locale_rev`, `viewport_rev`).
#[derive(Default)]
pub(crate) struct UiAnswers {
    viewport: Option<CachedViewport>,
    theme: Option<(super::UiSettings, Vec<u8>)>,
    locale_tag: Option<(String, String, u32)>,
    pub(crate) viewport_rev: u32,
    pub(crate) locale_rev: u32,
}

impl UiAnswers {
    /// Clears cached wire answers while keeping monotonic `FrameHeader` revision
    /// counters (`viewport_rev`, `locale_rev`) strictly increasing.
    pub(crate) fn invalidate_cached(&mut self) {
        self.viewport = None;
        self.theme = None;
        self.locale_tag = None;
    }

    fn sync_locale(&mut self, active: String, direction: String, generation: u32) -> u32 {
        let same_locale = self
            .locale_tag
            .as_ref()
            .is_some_and(|(a, d, g)| *a == active && *d == direction && *g == generation);
        if !same_locale {
            self.locale_rev = self.locale_rev.wrapping_add(1).max(1);
            self.locale_tag = Some((active, direction, generation));
        }
        self.locale_rev
    }

    fn ensure_viewport(&mut self, v: Viewport, max_aspect: f32) -> &mut CachedViewport {
        let same = self
            .viewport
            .as_ref()
            .is_some_and(|c| c.viewport == v && c.max_aspect.to_bits() == max_aspect.to_bits());
        if !same {
            self.viewport_rev = self.viewport_rev.wrapping_add(1).max(1);
            self.viewport = Some(CachedViewport {
                viewport: v,
                max_aspect,
                typed: viewport_wire(&v, max_aspect),
                bytes: None,
            });
        }
        self.viewport.as_mut().unwrap()
    }

    fn viewport_typed(&mut self, v: Viewport, max_aspect: f32) -> wire::Viewport {
        self.ensure_viewport(v, max_aspect).typed.clone()
    }

    fn viewport_bytes(&mut self, v: Viewport, max_aspect: f32) -> Vec<u8> {
        let entry = self.ensure_viewport(v, max_aspect);
        entry
            .bytes
            .get_or_insert_with(|| wire::encode_value(&entry.typed))
            .clone()
    }
}

/// Syncs `locale_rev` and `viewport_rev` into the shared 256-byte `FrameHeader`
/// once per tick (zero encoding on steady frames).
pub(crate) fn sync_frame_header_revs(engine_id: u32) {
    let Ok(eng) = engine(engine_id) else {
        return;
    };
    let css = viewport_of(engine_id);
    let unit = unit_of(&eng, &css);
    let v = css.zoomed(unit);
    let max_aspect = og_ui_model::HUD_MAX_ASPECT;
    let locale = crate::bind::i18n::og_i18n_locale(engine_id);

    let (locale_rev, viewport_rev) = match eng.state.try_borrow_mut() {
        Ok(mut st) => {
            let a = &mut st.ui_answers;
            let _ = a.ensure_viewport(v, max_aspect);
            let locale_rev = a.sync_locale(locale.active, locale.direction, locale.generation);
            (locale_rev, a.viewport_rev)
        }
        Err(_) => return,
    };
    crate::data_plane::frame_header::update(|h| {
        h.locale_rev = locale_rev;
        h.viewport_rev = viewport_rev;
    });
}

fn answered_for<T>(world: u32, f: impl FnOnce(Option<&mut UiAnswers>) -> T) -> T {
    let eng = engine(world).ok();
    match eng.as_ref().map(|e| e.state.try_borrow_mut()) {
        Some(Ok(mut st)) => f(Some(&mut st.ui_answers)),
        _ => f(None),
    }
}

fn answered<T>(f: impl FnOnce(Option<&mut UiAnswers>) -> T) -> T {
    let eng = ui_engine().and_then(|id| engine(id).ok());
    match eng.as_ref().map(|e| e.state.try_borrow_mut()) {
        Some(Ok(mut st)) => f(Some(&mut st.ui_answers)),
        _ => f(None),
    }
}

pub fn og_ui_frame_cursor() -> String {
    ui_engine()
        .and_then(|id| engine(id).ok())
        .map_or("default", |eng| crate::host::ui_cursor::shape(&eng).keyword)
        .to_string()
}

pub fn og_ui_node_rect(world: u32, node: u32) -> Option<wire::UiRect> {
    let [x, y, width, height] = crate::present::ui::node_rect(world, node)?;
    Some(wire::UiRect {
        x,
        y,
        width,
        height,
    })
}

pub fn og_ui_frame_pointer() -> crate::host::wire::UiPointer {
    with_frame("og.ui.framePointer", |f| {
        let i = &f.input;
        wire::UiPointer {
            x: i.pointer.x,
            y: i.pointer.y,
            inside: i.pointer_inside,
            down: i.down,
            just_pressed: i.pressed,
            just_released: i.released,
            shift: i.shift,
            ctrl: i.ctrl,
            alt: i.alt,
        }
    })
    .unwrap_or_default()
}

pub fn og_ui_frame_direction() -> String {
    let rtl = with_frame("og.ui.frameDirection", |f| f.rtl).unwrap_or(false);
    if rtl { "rtl" } else { "ltr" }.to_owned()
}

pub fn og_ui_has_icon(name: String) -> bool {
    building("og.ui.hasIcon").is_some_and(|eng| eng.render.borrow().ui_icons.find(&name).is_some())
}

pub fn og_ui_seconds() -> f64 {
    with_frame("og.ui.seconds", UiFrame::seconds).unwrap_or(0.0)
}

pub fn og_ui_frame_theme() -> Vec<u8> {
    let id = ui_engine();
    let settings = id.and_then(|id| engine(id).ok()).map_or_else(
        || super::UiSettings::of(&wire::UiDesc::default(), (false, false)),
        |eng| {
            let v = viewport_of(eng.id);
            super::settings(&eng, &v, super::unit_of(&eng, &v))
        },
    );
    if let Some(hit) = answered(|a| {
        a.and_then(|a| a.theme.as_ref())
            .filter(|(s, _)| *s == settings)
            .map(|(_, bytes)| bytes.clone())
    }) {
        return hit;
    }
    let theme = id
        .and_then(|id| engine(id).ok())
        .and_then(|eng| eng.state.borrow().ui_desc.theme.clone());
    let bytes = wire::encode_value(&theme_wire(&settings, theme.as_ref()));
    answered(|a| {
        if let Some(a) = a {
            a.theme = Some((settings, bytes.clone()));
        }
    });
    bytes
}

/// og.ui.theme's answer: the compiled theme's tables, the game's values
/// (`UiDesc.theme`) over the engine's.
fn theme_wire(
    s: &super::UiSettings,
    theme: Option<&wire::UiThemeDesc>,
) -> crate::host::wire::UiTheme {
    let compiled = crate::present::ui::pack_compiled_theme(theme, s.high_contrast);
    let colors: BTreeMap<String, String> = compiled
        .colors
        .iter()
        .map(|(k, &rgba)| (k.clone(), og_core::color::hex_string(rgba)))
        .collect();
    let font_size: BTreeMap<String, f32> = compiled
        .font_size
        .iter()
        .map(|(k, &[sz, _])| (k.clone(), sz))
        .collect();
    let line_height: BTreeMap<String, f32> = compiled
        .font_size
        .iter()
        .map(|(k, &[_, lh])| (k.clone(), lh))
        .collect();
    let durations = if compiled.duration_ms.is_empty() {
        (*crate::present::ui::durations()).clone()
    } else {
        compiled.duration_ms
    };
    wire::UiTheme {
        colors,
        radius: compiled.radius,
        font_size,
        line_height,
        tracking: compiled.tracking,
        font_weight: compiled.font_weight,
        blur: compiled.blur,
        durations,
        contrast: if s.high_contrast {
            wire::Contrast::High
        } else {
            wire::Contrast::Standard
        },
        reduced_motion: s.reduced_motion,
        text_scale: s.text_scale,
        unit: s.unit,
        color_vision: s.color_vision,
        color_vision_filter: s.color_vision_filter,
        color_vision_strength: s.color_vision_strength,
    }
}

/// The engine whose UI frame is open, else the one opened last.
pub(crate) fn ui_engine() -> Option<u32> {
    BUILDING.with(Cell::get).or_else(|| LAST.with(Cell::get))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalidate_cached_preserves_monotonic_revs() {
        let mut answers = UiAnswers::default();
        let vp = Viewport::default();
        let _ = answers.ensure_viewport(vp, og_ui_model::HUD_MAX_ASPECT);
        let loc1 = answers.sync_locale("en".into(), "ltr".into(), 0);
        let vp1 = answers.viewport_rev;
        assert_eq!((loc1, vp1), (1, 1));

        answers.invalidate_cached();
        assert_eq!(answers.locale_rev, 1);
        assert_eq!(answers.viewport_rev, 1);

        let _ = answers.ensure_viewport(vp, og_ui_model::HUD_MAX_ASPECT);
        let loc2 = answers.sync_locale("ar".into(), "rtl".into(), 0);
        assert!(loc2 > loc1);
        assert!(answers.viewport_rev > vp1);
    }
}
