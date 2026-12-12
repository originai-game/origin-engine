//! What a host answers its UI of the surface and its
//! localization, as the IDL's records (`og.ui.viewport`,
//! `og.i18n`): every host converts here.

use og_api::wire;
use og_ui_model::Viewport;

/// A viewport as og.ui.viewport answers it, with its HUD band (at most
/// `max_aspect` wide, or uncapped when `max_aspect <= 0`).
pub fn viewport(v: &Viewport, max_aspect: f32) -> wire::Viewport {
    let [small, large] = v.extremes();
    wire::Viewport {
        width: v.width,
        height: v.height,
        dpr: v.dpr,
        safe_area: wire::Insets {
            left: v.safe_area.left,
            top: v.safe_area.top,
            right: v.safe_area.right,
            bottom: v.safe_area.bottom,
        },
        small_width: Some(small[0]),
        small_height: Some(small[1]),
        large_width: Some(large[0]),
        large_height: Some(large[1]),
        coarse_pointer: v.coarse_pointer,
        reduced_motion: Some(v.reduced_motion),
        high_contrast: Some(v.high_contrast),
        covered: Some(rect(&v.covered)),
        breakpoint: match v.breakpoint() {
            og_ui_model::Breakpoint::PhonePortrait => wire::Breakpoint::PhonePortrait,
            og_ui_model::Breakpoint::PhoneLandscape => wire::Breakpoint::PhoneLandscape,
            og_ui_model::Breakpoint::Tablet => wire::Breakpoint::Tablet,
            og_ui_model::Breakpoint::Desktop => wire::Breakpoint::Desktop,
        },
        hud: Some(rect(&v.hud_rect(max_aspect))),
    }
}

/// A rectangle as the IDL's `UiRect`.
pub fn rect(r: &og_ui_model::Rect) -> wire::UiRect {
    wire::UiRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
}

/// `og_i18n_t`'s arguments (OGWire `Record<string, WireValue>`): a number
/// stays one, anything else is its text.
pub fn t_args(args: Option<&[u8]>) -> std::collections::BTreeMap<String, og_i18n::Arg> {
    use og_i18n::Arg;
    use wire::ToJson;
    wire::decode::<std::collections::BTreeMap<String, wire::WireValue>>(args, "args")
        .map(|o| {
            og_core::sort::map(o.into_iter().map(|(k, v)| {
                let a = match v {
                    wire::WireValue::Number(n) => Arg::Num(n),
                    wire::WireValue::String(s) => Arg::Str(s),
                    wire::WireValue::Bool(b) => Arg::Str(b.to_string()),
                    other => Arg::Str(other.to_json().to_string()),
                };
                (k, a)
            }))
        })
        .unwrap_or_default()
}

/// `og_i18n_locale`'s answer for `l`, its UI drawn with `fonts`.
pub fn locale_info(l: &og_i18n::Localization, fonts: Vec<String>) -> wire::LocaleInfo {
    let active = l.catalog.active();
    wire::LocaleInfo {
        requested: l.catalog.requested().unwrap_or("").to_string(),
        active: active.map_or("", |t| t.locale.as_str()).to_string(),
        direction: l.catalog.direction().as_str().to_string(),
        locales: l.catalog.locales(),
        fonts,
        generation: l.generation,
    }
}

/// `og_i18n_format_number`: OGWire `DecimalFormat`.
pub fn format_number(l: &og_i18n::Localization, value: f64, format: Option<&[u8]>) -> String {
    let f: wire::DecimalFormat = wire::decode(format, "format").unwrap_or_default();
    let decimals = f.decimals.map(|n| n.min(20) as u8);
    og_i18n::format_decimal(value, decimals, f.grouping.unwrap_or(true), &l.tag())
}

pub fn format_compact(l: &og_i18n::Localization, value: f64, decimals: Option<u32>) -> String {
    og_i18n::format::format_compact_with_precision(
        value,
        decimals.map(|n| n.min(20) as u8),
        &l.tag(),
    )
}

pub fn format_currency(l: &og_i18n::Localization, amount: f64, currency: &str) -> String {
    og_i18n::format_currency(amount, currency, &l.tag())
}

/// `og_i18n_format_date`: OGWire `DateFormat`.
pub fn format_date(l: &og_i18n::Localization, time_ms: f64, format: Option<&[u8]>) -> String {
    let f: wire::DateFormat = wire::decode(format, "format").unwrap_or_default();
    let style = og_i18n::DateStyle::named(f.style.as_str()).unwrap_or(og_i18n::DateStyle::Medium);
    og_i18n::format_date(
        time_ms,
        f.offset_minutes.clamp(-1440, 1440),
        style,
        &l.tag(),
    )
}

/// `og_i18n_format_time`: OGWire `TimeFormat`.
pub fn format_time(l: &og_i18n::Localization, time_ms: f64, format: Option<&[u8]>) -> String {
    let f: wire::TimeFormat = wire::decode(format, "format").unwrap_or_default();
    let style = og_i18n::TimeStyle::named(f.style.as_str()).unwrap_or(og_i18n::TimeStyle::Short);
    og_i18n::format_time(
        time_ms,
        f.offset_minutes.clamp(-1440, 1440),
        style,
        &l.tag(),
    )
}

pub fn format_duration(l: &og_i18n::Localization, seconds: f64, style: Option<&str>) -> String {
    match style {
        Some("short") => og_i18n::format::format_duration_short(seconds, &l.tag()),
        Some("stopwatch") => og_i18n::format::format_stopwatch(seconds, &l.tag()),
        _ => og_i18n::format_duration(seconds, &l.tag()),
    }
}
