//! What a host answers its UI of the surface and the resolved layout, as
//! the IDL's records (`og.ui.viewport`, `useLayout`): every host converts
//! here.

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

pub fn layout(r: &crate::layout::ResolvedLayout) -> wire::UiLayout {
    use crate::layout::{
        HudTouchClearance, HudZone, LayoutAlign, LayoutDensity, LayoutFlowDirection, LayoutMeasure,
        ScreenArrangement,
    };
    wire::UiLayout {
        id: r.id.clone(),
        density: match r.density {
            LayoutDensity::Auto => wire::UiDensity::Auto,
            LayoutDensity::Compact => wire::UiDensity::Compact,
            LayoutDensity::Comfortable => wire::UiDensity::Comfortable,
            LayoutDensity::Touch => wire::UiDensity::Touch,
            LayoutDensity::Pad => wire::UiDensity::Pad,
        },
        hud: wire::UiHudLayout {
            max_aspect: r.hud.max_aspect,
            margin: r.hud.margin,
            gap: r.hud.gap,
            touch_clearance: match r.hud.touch_clearance {
                HudTouchClearance::Stack => wire::UiTouchClearance::Stack,
                HudTouchClearance::Inset => wire::UiTouchClearance::Inset,
                HudTouchClearance::Overlay => wire::UiTouchClearance::Overlay,
            },
            slots: r
                .hud
                .slots
                .iter()
                .map(|(k, s)| {
                    (
                        k.clone(),
                        wire::UiHudSlot {
                            zone: match s.zone {
                                HudZone::TopStart => wire::UiHudZone::TopStart,
                                HudZone::TopCenter => wire::UiHudZone::TopCenter,
                                HudZone::TopEnd => wire::UiHudZone::TopEnd,
                                HudZone::CenterStart => wire::UiHudZone::CenterStart,
                                HudZone::Center => wire::UiHudZone::Center,
                                HudZone::CenterEnd => wire::UiHudZone::CenterEnd,
                                HudZone::BottomStart => wire::UiHudZone::BottomStart,
                                HudZone::BottomCenter => wire::UiHudZone::BottomCenter,
                                HudZone::BottomEnd => wire::UiHudZone::BottomEnd,
                                HudZone::Floating => wire::UiHudZone::Floating,
                            },
                            order: s.order,
                            gap: s.gap,
                            align: match s.align {
                                LayoutAlign::Start => wire::UiLayoutAlign::Start,
                                LayoutAlign::Center => wire::UiLayoutAlign::Center,
                                LayoutAlign::End => wire::UiLayoutAlign::End,
                                LayoutAlign::Stretch => wire::UiLayoutAlign::Stretch,
                            },
                            direction: match s.direction {
                                LayoutFlowDirection::Row => wire::UiFlowDirection::Row,
                                LayoutFlowDirection::Column => wire::UiFlowDirection::Column,
                            },
                            compact: s.compact,
                            scale: s.scale,
                            opacity: s.opacity,
                            hidden: s.hidden,
                        },
                    )
                })
                .collect(),
        },
        screens: r
            .screens
            .iter()
            .map(|(k, s)| {
                (
                    k.clone(),
                    wire::UiScreenRule {
                        arrangement: match s.arrangement {
                            ScreenArrangement::RailStart => wire::UiScreenArrangement::RailStart,
                            ScreenArrangement::RailEnd => wire::UiScreenArrangement::RailEnd,
                            ScreenArrangement::Center => wire::UiScreenArrangement::Center,
                            ScreenArrangement::Split => wire::UiScreenArrangement::Split,
                            ScreenArrangement::BottomStack => {
                                wire::UiScreenArrangement::BottomStack
                            }
                            ScreenArrangement::Sheet => wire::UiScreenArrangement::Sheet,
                        },
                        measure: match s.measure {
                            LayoutMeasure::Xs => wire::UiLayoutMeasure::Xs,
                            LayoutMeasure::Sm => wire::UiLayoutMeasure::Sm,
                            LayoutMeasure::Md => wire::UiLayoutMeasure::Md,
                            LayoutMeasure::Lg => wire::UiLayoutMeasure::Lg,
                            LayoutMeasure::Xl => wire::UiLayoutMeasure::Xl,
                            LayoutMeasure::Full => wire::UiLayoutMeasure::Full,
                        },
                        padding: s.padding,
                        gap: s.gap,
                        show_aside: s.show_aside,
                        show_footer: s.show_footer,
                    },
                )
            })
            .collect(),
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
