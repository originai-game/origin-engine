use super::*;
use og_ui::wire::{layout as layout_wire, viewport as viewport_wire};
use std::collections::BTreeMap;

// ── ui: decoding descs ──────────────────────────────────────────────────────

/// A linear component as the 8-bit sRGB channel og-ui draws, clamped to 0
/// to 1: the API's `Color` is linear RGB and
/// og-ui's [`Srgba`] is a colour as a style authors it. `color.fromHex` of
/// an 8-bit channel comes back as that channel.
pub(crate) fn srgb8(linear: f32) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * og_core::math::pow(c, 1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

// ── ui: the calls ───────────────────────────────────────────────────────────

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
    // Unified UiDescCache shared with og_ui_frame_viewport (zero duplicate wire builds).
    let css = viewport_of(world);
    let unit = engine(world).map_or(1.0, |e| unit_of(&e, &css));
    let zoomed = css.zoomed(unit);
    let max_aspect = crate::present::ui::active_layout(world)
        .1
        .hud
        .max_aspect
        .unwrap_or(og_ui_model::HUD_MAX_ASPECT);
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
        Err(_) => super::UiSettings::of(&wire::UiDesc::default(), String::new(), (false, false)),
    };
    theme_wire(world, &settings)
}

pub fn og_ui_layout(world: u32) -> crate::host::wire::UiLayout {
    // Unified UiDescCache shared with og_ui_frame_layout.
    let css = viewport_of(world);
    let unit = engine(world).map_or(1.0, |e| unit_of(&e, &css));
    let v = css.zoomed(unit);
    let bp = v.breakpoint();
    let ultrawide = og_ui::classes::is_ultrawide(v.width, v.height);
    let style_key = crate::present::ui::style_id(world);
    let layout_key = crate::present::ui::layout_id(world);
    if let Some(hit) = answered_for(world, |a| {
        a.and_then(|a| a.layout_hit(&style_key, &layout_key, bp, ultrawide))
            .map(|c| c.typed.clone())
    }) {
        return hit;
    }
    let (active_id, layout) = crate::present::ui::active_layout(world);
    let typed = layout_wire(&layout.resolve(active_id, bp, ultrawide));
    answered_for(world, |a| {
        if let Some(a) = a {
            a.store_layout(style_key, layout_key, bp, ultrawide, typed.clone());
        }
    });
    typed
}

pub fn og_ui_frame_viewport() -> Vec<u8> {
    let id = ui_engine().unwrap_or(u32::MAX);
    let v = with_frame("og.ui.frameViewport", UiFrame::viewport).unwrap_or_default();
    let max_aspect = crate::present::ui::active_layout(id)
        .1
        .hud
        .max_aspect
        .unwrap_or(og_ui_model::HUD_MAX_ASPECT);
    answered(|a| {
        if let Some(a) = a {
            a.viewport_bytes(v, max_aspect)
        } else {
            wire::encode_value(&viewport_wire(&v, max_aspect))
        }
    })
}

pub fn og_ui_frame_layout() -> Vec<u8> {
    let id = ui_engine().unwrap_or(u32::MAX);
    let v = with_frame("og.ui.frameLayout", UiFrame::viewport).unwrap_or_default();
    let bp = v.breakpoint();
    let ultrawide = og_ui::classes::is_ultrawide(v.width, v.height);
    let style_key = crate::present::ui::style_id(id);
    let layout_key = crate::present::ui::layout_id(id);
    if let Some(hit) = answered(|a| {
        a.and_then(|a| a.layout_hit_mut(&style_key, &layout_key, bp, ultrawide))
            .map(|entry| {
                entry
                    .bytes
                    .get_or_insert_with(|| wire::encode_value(&entry.typed))
                    .clone()
            })
    }) {
        return hit;
    }
    let (active_id, layout) = crate::present::ui::active_layout(id);
    let typed = layout_wire(&layout.resolve(active_id, bp, ultrawide));
    let bytes = wire::encode_value(&typed);
    answered(|a| {
        if let Some(a) = a {
            let entry = a.store_layout(style_key, layout_key, bp, ultrawide, typed);
            entry.bytes = Some(bytes.clone());
        }
    });
    bytes
}

struct CachedViewport {
    viewport: Viewport,
    max_aspect: f32,
    typed: wire::Viewport,
    bytes: Option<Vec<u8>>,
}

struct CachedLayout {
    style: Option<String>,
    layout: Option<String>,
    breakpoint: og_ui_model::Breakpoint,
    ultrawide: bool,
    typed: wire::UiLayout,
    bytes: Option<Vec<u8>>,
}

/// Unified per-engine UI descriptor cache (`UiDescCache`) backing both
/// `og_ui_{viewport,layout}` and `og_ui_frame_{viewport,layout}` as well as
/// `FrameHeader` revision counters (`locale_rev`, `viewport_rev`, `layout_rev`).
#[derive(Default)]
pub(crate) struct UiAnswers {
    viewport: Option<CachedViewport>,
    theme: Option<(super::UiSettings, String, Vec<u8>)>,
    layout: Option<CachedLayout>,
    locale_tag: Option<(String, String, u32)>,
    pub(crate) viewport_rev: u32,
    pub(crate) layout_rev: u32,
    pub(crate) locale_rev: u32,
}

impl UiAnswers {
    /// Clears cached wire answers while keeping monotonic `FrameHeader` revision
    /// counters (`viewport_rev`, `layout_rev`, `locale_rev`) strictly increasing.
    pub(crate) fn invalidate_cached(&mut self) {
        self.viewport = None;
        self.theme = None;
        self.layout = None;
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

    fn layout_hit(
        &self,
        style: &Option<String>,
        layout_key: &Option<String>,
        breakpoint: og_ui_model::Breakpoint,
        ultrawide: bool,
    ) -> Option<&CachedLayout> {
        self.layout.as_ref().filter(|c| {
            c.style == *style
                && c.layout == *layout_key
                && c.breakpoint == breakpoint
                && c.ultrawide == ultrawide
        })
    }

    fn layout_hit_mut(
        &mut self,
        style: &Option<String>,
        layout_key: &Option<String>,
        breakpoint: og_ui_model::Breakpoint,
        ultrawide: bool,
    ) -> Option<&mut CachedLayout> {
        self.layout.as_mut().filter(|c| {
            c.style == *style
                && c.layout == *layout_key
                && c.breakpoint == breakpoint
                && c.ultrawide == ultrawide
        })
    }

    fn store_layout(
        &mut self,
        style: Option<String>,
        layout_key: Option<String>,
        breakpoint: og_ui_model::Breakpoint,
        ultrawide: bool,
        typed: wire::UiLayout,
    ) -> &mut CachedLayout {
        self.layout_rev = self.layout_rev.wrapping_add(1).max(1);
        self.layout = Some(CachedLayout {
            style,
            layout: layout_key,
            breakpoint,
            ultrawide,
            typed,
            bytes: None,
        });
        self.layout.as_mut().unwrap()
    }
}

/// Syncs `locale_rev`, `viewport_rev`, and `layout_rev` into the shared
/// 256-byte `FrameHeader` once per tick (zero encoding on steady frames).
pub(crate) fn sync_frame_header_revs(engine_id: u32) {
    let Ok(eng) = engine(engine_id) else {
        return;
    };
    let css = viewport_of(engine_id);
    let unit = unit_of(&eng, &css);
    let v = css.zoomed(unit);
    let (active_id, active_layout) = crate::present::ui::active_layout(engine_id);
    let max_aspect = active_layout
        .hud
        .max_aspect
        .unwrap_or(og_ui_model::HUD_MAX_ASPECT);
    let bp = v.breakpoint();
    let ultrawide = og_ui::classes::is_ultrawide(v.width, v.height);
    let style_key = crate::present::ui::style_id(engine_id);
    let layout_key = crate::present::ui::layout_id(engine_id);
    let locale = crate::bind::i18n::og_i18n_locale(engine_id);

    let (locale_rev, viewport_rev, layout_rev) = match eng.state.try_borrow_mut() {
        Ok(mut st) => {
            let a = &mut st.ui_answers;
            let _ = a.ensure_viewport(v, max_aspect);
            if a.layout_hit(&style_key, &layout_key, bp, ultrawide)
                .is_none()
            {
                let typed = layout_wire(&active_layout.resolve(active_id, bp, ultrawide));
                let _ = a.store_layout(style_key, layout_key, bp, ultrawide, typed);
            }
            let locale_rev = a.sync_locale(locale.active, locale.direction, locale.generation);
            (locale_rev, a.viewport_rev, a.layout_rev)
        }
        Err(_) => return,
    };
    crate::data_plane::frame_header::update(|h| {
        h.locale_rev = locale_rev;
        h.viewport_rev = viewport_rev;
        h.layout_rev = layout_rev;
    });
}

fn answered_for<T>(world: u32, f: impl FnOnce(Option<&mut UiAnswers>) -> T) -> T {
    let eng = engine(world).ok();
    match eng.as_ref().map(|e| e.state.try_borrow_mut()) {
        Some(Ok(mut st)) => f(Some(&mut st.ui_answers)),
        _ => f(None),
    }
}

/// Runs `f` on the kept answers of the engine whose UI frame is open (else
/// the one opened last); `None` when there is no such engine or its state
/// is in use, and the answer is then made without being kept.
fn answered<T>(f: impl FnOnce(Option<&mut UiAnswers>) -> T) -> T {
    let eng = ui_engine().and_then(|id| engine(id).ok());
    match eng.as_ref().map(|e| e.state.try_borrow_mut()) {
        Some(Ok(mut st)) => f(Some(&mut st.ui_answers)),
        _ => f(None),
    }
}

pub fn og_ui_frame_cursor() -> String {
    // The last completed frame's: the one the host shows now.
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
        || super::UiSettings::of(&wire::UiDesc::default(), String::new(), (false, false)),
        |eng| {
            let v = viewport_of(eng.id);
            super::settings(&eng, &v, super::unit_of(&eng, &v))
        },
    );
    // The UI kit asks once a tick and the theme rarely changes: the last
    // answer is kept with the settings (the style among them) and the seeds
    // it was made from.
    let seeds = crate::present::ui::configured_seeds(id.unwrap_or(u32::MAX));
    if let Some(hit) = answered(|a| {
        a.and_then(|a| a.theme.as_ref())
            .filter(|(s, k, _)| *s == settings && *k == seeds)
            .map(|(_, _, bytes)| bytes.clone())
    }) {
        return hit;
    }
    let bytes = wire::encode_value(&theme_wire(id.unwrap_or(u32::MAX), &settings));
    answered(|a| {
        if let Some(a) = a {
            a.theme = Some((settings, seeds, bytes.clone()));
        }
    });
    bytes
}

/// og.ui.theme's answer: reads directly from the compiled theme tables
/// (zero JSON serialization/parsing and zero `og_css::parse_color`).
fn theme_wire(engine: u32, s: &super::UiSettings) -> crate::host::wire::UiTheme {
    let compiled = crate::present::ui::pack_compiled_theme(engine, s.high_contrast);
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
        style: s
            .style
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_string(),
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
        let bp = vp.breakpoint();
        let typed = layout_wire(&og_ui::layout::Layout::builtin_default().resolve(
            String::new(),
            bp,
            false,
        ));
        let _ = answers.store_layout(None, None, bp, false, typed.clone());
        let loc1 = answers.sync_locale("en".into(), "ltr".into(), 0);
        let vp1 = answers.viewport_rev;
        let lay1 = answers.layout_rev;
        assert_eq!((loc1, vp1, lay1), (1, 1, 1));

        // Simulates `og.ui.configure(...)` invalidating cached answers.
        answers.invalidate_cached();
        assert_eq!(answers.locale_rev, 1);
        assert_eq!(answers.viewport_rev, 1);
        assert_eq!(answers.layout_rev, 1);

        // Subsequent updates must strictly advance past (1, 1, 1).
        let _ = answers.ensure_viewport(vp, og_ui_model::HUD_MAX_ASPECT);
        let _ = answers.store_layout(None, None, bp, false, typed);
        let loc2 = answers.sync_locale("ar".into(), "rtl".into(), 0);
        assert!(
            loc2 > loc1,
            "locale_rev must strictly increase after invalidate_cached"
        );
        assert!(
            answers.viewport_rev > vp1,
            "viewport_rev must strictly increase after invalidate_cached"
        );
        assert!(
            answers.layout_rev > lay1,
            "layout_rev must strictly increase after invalidate_cached"
        );
    }
}
