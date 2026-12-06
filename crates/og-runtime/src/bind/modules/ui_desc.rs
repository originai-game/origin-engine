use super::*;
use og_ui_next::wire::{layout as layout_wire, viewport as viewport_wire};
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
    let max_aspect = crate::present::ui_next::active_layout(world)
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
    let ultrawide = og_ui_next::classes::is_ultrawide(v.width, v.height);
    let style_key = crate::present::ui_next::style_id(world);
    let layout_key = crate::present::ui_next::layout_id(world);
    answered_for(world, |a| {
        if let Some(a) = a {
            a.layout_typed(world, style_key, layout_key, bp, ultrawide)
        } else {
            let (id, layout) = crate::present::ui_next::active_layout(world);
            layout_wire(&layout.resolve(id, bp, ultrawide))
        }
    })
}

pub fn og_ui_frame_viewport() -> Vec<u8> {
    let id = ui_engine().unwrap_or(u32::MAX);
    let v = with_frame("og.ui.frameViewport", UiFrame::viewport).unwrap_or_default();
    let max_aspect = crate::present::ui_next::active_layout(id)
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
    let ultrawide = og_ui_next::classes::is_ultrawide(v.width, v.height);
    let style_key = crate::present::ui_next::style_id(id);
    let layout_key = crate::present::ui_next::layout_id(id);
    answered(|a| {
        if let Some(a) = a {
            a.layout_bytes(id, style_key, layout_key, bp, ultrawide)
        } else {
            let (active_id, layout) = crate::present::ui_next::active_layout(id);
            wire::encode_value(&layout_wire(&layout.resolve(active_id, bp, ultrawide)))
        }
    })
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

    fn ensure_layout(
        &mut self,
        engine_id: u32,
        style: Option<String>,
        layout_key: Option<String>,
        breakpoint: og_ui_model::Breakpoint,
        ultrawide: bool,
    ) -> &mut CachedLayout {
        let same = self.layout.as_ref().is_some_and(|c| {
            c.style == style
                && c.layout == layout_key
                && c.breakpoint == breakpoint
                && c.ultrawide == ultrawide
        });
        if !same {
            self.layout_rev = self.layout_rev.wrapping_add(1).max(1);
            let (active_id, layout) = crate::present::ui_next::active_layout(engine_id);
            let typed = layout_wire(&layout.resolve(active_id, breakpoint, ultrawide));
            self.layout = Some(CachedLayout {
                style,
                layout: layout_key,
                breakpoint,
                ultrawide,
                typed,
                bytes: None,
            });
        }
        self.layout.as_mut().unwrap()
    }

    fn layout_typed(
        &mut self,
        engine_id: u32,
        style: Option<String>,
        layout_key: Option<String>,
        breakpoint: og_ui_model::Breakpoint,
        ultrawide: bool,
    ) -> wire::UiLayout {
        self.ensure_layout(engine_id, style, layout_key, breakpoint, ultrawide)
            .typed
            .clone()
    }

    fn layout_bytes(
        &mut self,
        engine_id: u32,
        style: Option<String>,
        layout_key: Option<String>,
        breakpoint: og_ui_model::Breakpoint,
        ultrawide: bool,
    ) -> Vec<u8> {
        let entry = self.ensure_layout(engine_id, style, layout_key, breakpoint, ultrawide);
        entry
            .bytes
            .get_or_insert_with(|| wire::encode_value(&entry.typed))
            .clone()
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
    let max_aspect = crate::present::ui_next::active_layout(engine_id)
        .1
        .hud
        .max_aspect
        .unwrap_or(og_ui_model::HUD_MAX_ASPECT);
    let bp = v.breakpoint();
    let ultrawide = og_ui_next::classes::is_ultrawide(v.width, v.height);
    let style_key = crate::present::ui_next::style_id(engine_id);
    let layout_key = crate::present::ui_next::layout_id(engine_id);
    let locale = crate::bind::i18n::og_i18n_locale(engine_id);

    let (locale_rev, viewport_rev, layout_rev) = match eng.state.try_borrow_mut() {
        Ok(mut st) => {
            let a = &mut st.ui_answers;
            let _ = a.ensure_viewport(v, max_aspect);
            let _ = a.ensure_layout(engine_id, style_key, layout_key, bp, ultrawide);
            let same_locale = a
                .locale_tag
                .as_ref()
                .is_some_and(|(active, dir, generation)| {
                    *active == locale.active
                        && *dir == locale.direction
                        && *generation == locale.generation
                });
            if !same_locale {
                a.locale_rev = a.locale_rev.wrapping_add(1).max(1);
                a.locale_tag = Some((locale.active, locale.direction, locale.generation));
            }
            (a.locale_rev, a.viewport_rev, a.layout_rev)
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
    let [x, y, width, height] = crate::present::ui_next::node_rect(world, node)?;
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
    let seeds = crate::present::ui_next::configured_seeds(id.unwrap_or(u32::MAX));
    answered(|a| {
        let last = a.map(|a| &mut a.theme);
        if let Some(Some((s, k, bytes))) = last.as_deref()
            && *s == settings
            && *k == seeds
        {
            return bytes.clone();
        }
        let bytes = wire::encode_value(&theme_wire(id.unwrap_or(u32::MAX), &settings));
        if let Some(last) = last {
            *last = Some((settings, seeds, bytes.clone()));
        }
        bytes
    })
}

/// og.ui.theme's answer: reads directly from the compiled theme tables
/// (zero JSON serialization/parsing and zero `og_css::parse_color`).
fn theme_wire(engine: u32, s: &super::UiSettings) -> crate::host::wire::UiTheme {
    let compiled = crate::present::ui_next::pack_compiled_theme(engine, s.high_contrast);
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
        (*crate::present::ui_next::durations()).clone()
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
