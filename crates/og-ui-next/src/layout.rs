//! Declarative responsive UI layouts (`file.layout`, `@layouts/*`, and
//! pack/theme `layout` layers). A layout separates spatial topology (screen
//! arrangements, HUD docking zones, ultrawide capping, touch clearance, and
//! per-breakpoint overrides) from visual styling and component TSX.
//!
//! Layouts compose in order: engine defaults → active style pack's layout →
//! configured layout (`project.ts` `ui.layout` or `og.ui.configure`).
//! Each layer is a sparse patch; resolving for a `(Breakpoint, ultrawide)`
//! yields concrete values with no missing fields.

use bincode::Options;
#[cfg(feature = "source")]
use og_core::reflect::source::schemars::JsonSchema;
use og_ui_model::Breakpoint;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Target control and spacing density emitted as `density-<name>` data on the
/// UI root (`Auto` resolves named lengths from the viewport and pointer).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutDensity {
    #[default]
    Auto,
    Compact,
    Comfortable,
    Touch,
    Pad,
}

impl LayoutDensity {
    /// The `density-<name>` token emitted into the root's `data` tokens;
    /// `None` for `Auto`.
    pub fn as_token(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Compact => Some("compact"),
            Self::Comfortable => Some("comfortable"),
            Self::Touch => Some("touch"),
            Self::Pad => Some("pad"),
        }
    }

    /// Resolves `Auto` against the active input modality: gamepad selects
    /// `Pad`, coarse pointer (touch) selects `Touch`, and fine pointer selects
    /// `Comfortable`. Explicit densities stay unchanged.
    pub fn resolve(self, coarse_pointer: bool, gamepad: bool) -> Self {
        match self {
            Self::Auto if gamepad => Self::Pad,
            Self::Auto if coarse_pointer => Self::Touch,
            Self::Auto => Self::Comfortable,
            explicit => explicit,
        }
    }
}

/// Semantic docking region inside a `<HudStage>` or anchor for a HUD region.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "kebab-case")]
pub enum HudZone {
    #[default]
    TopStart,
    TopCenter,
    TopEnd,
    CenterStart,
    Center,
    CenterEnd,
    BottomStart,
    BottomCenter,
    BottomEnd,
    Floating,
}

/// How corner and bottom HUD slots clear on-screen touch controls when a touch
/// surface is active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "kebab-case")]
pub enum HudTouchClearance {
    /// Bottom corner slots sit in a row above the touch band.
    #[default]
    Stack,
    /// Bottom corner slots receive extra bottom padding clearing the touch band.
    Inset,
    /// Touch controls overlay without shifting bottom slots.
    Overlay,
}

/// Cross-axis alignment inside a HUD zone or screen region.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutAlign {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

/// Main-axis stacking direction for items inside a HUD slot or zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutFlowDirection {
    Row,
    #[default]
    Column,
}

/// Spatial arrangement of a `<ScreenStage>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "kebab-case")]
pub enum ScreenArrangement {
    /// Leading column anchored to the start edge with optional trailing aside.
    RailStart,
    /// Trailing column anchored to the end edge with optional leading aside.
    RailEnd,
    /// Centered single column bounded by `measure`.
    #[default]
    Center,
    /// Balanced two-column split (`main` and `aside`).
    Split,
    /// Anchored toward the bottom edge (portrait menus, loading footer).
    BottomStack,
    /// Full-width bottom sheet anchored to the bottom edge.
    Sheet,
}

/// Width cap for `<ScreenStage>`'s primary column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutMeasure {
    Xs,
    Sm,
    #[default]
    Md,
    Lg,
    Xl,
    Full,
}

/// Parent layout extended by a `file.layout` declaration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(untagged)]
pub enum LayoutBase<R = String> {
    Builtin(
        #[cfg_attr(
            feature = "source",
            schemars(regex(pattern = "^@layouts/[a-z0-9]+(-[a-z0-9]+)*$"))
        )]
        String,
    ),
    Asset(#[cfg_attr(feature = "source", schemars(extend("x-og-ref-factories" = ["layout"])))] R),
}

/// Per-breakpoint refinement table shared by HUD slots and screen rules.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BreakpointOverrides<T> {
    pub phone_portrait: Option<T>,
    pub phone_landscape: Option<T>,
    pub tablet: Option<T>,
    pub desktop: Option<T>,
    pub ultrawide: Option<T>,
}

/// Sparse patch for one HUD slot (used both inline and inside breakpoint overrides).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HudSlotPatch {
    /// When `true` inside a breakpoint override, clears inherited override
    /// fields from parent layouts before applying the rest of this patch.
    pub reset: Option<bool>,
    pub zone: Option<HudZone>,
    pub order: Option<i32>,
    #[cfg_attr(feature = "source", schemars(range(min = 0), extend("x-og-unit" = "px")))]
    pub gap: Option<f32>,
    pub align: Option<LayoutAlign>,
    pub direction: Option<LayoutFlowDirection>,
    pub compact: Option<bool>,
    #[cfg_attr(feature = "source", schemars(range(min = 0.25, max = 4.0)))]
    pub scale: Option<f32>,
    #[cfg_attr(feature = "source", schemars(range(min = 0.0, max = 1.0)))]
    pub opacity: Option<f32>,
    pub hidden: Option<bool>,
}

impl HudSlotPatch {
    fn overlay(&self, over: &Self) -> Self {
        if over.reset == Some(true) {
            return Self {
                reset: None,
                ..over.clone()
            };
        }
        Self {
            reset: None,
            zone: over.zone.or(self.zone),
            order: over.order.or(self.order),
            gap: over.gap.or(self.gap),
            align: over.align.or(self.align),
            direction: over.direction.or(self.direction),
            compact: over.compact.or(self.compact),
            scale: over.scale.or(self.scale),
            opacity: over.opacity.or(self.opacity),
            hidden: over.hidden.or(self.hidden),
        }
    }

    fn validate(&self, at: &str) -> Result<(), String> {
        if let Some(gap) = self.gap
            && (!gap.is_finite() || gap < 0.0)
        {
            return Err(format!("{at}.gap: expected a finite number >= 0"));
        }
        if let Some(scale) = self.scale
            && (!scale.is_finite() || !(0.25..=4.0).contains(&scale))
        {
            return Err(format!("{at}.scale: expected a finite number in 0.25..=4"));
        }
        if let Some(opacity) = self.opacity
            && (!opacity.is_finite() || !(0.0..=1.0).contains(&opacity))
        {
            return Err(format!("{at}.opacity: expected a finite number in 0..=1"));
        }
        Ok(())
    }
}

/// Authored HUD slot rule with optional per-breakpoint overrides.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HudSlotSpec {
    pub zone: Option<HudZone>,
    pub order: Option<i32>,
    #[cfg_attr(feature = "source", schemars(range(min = 0), extend("x-og-unit" = "px")))]
    pub gap: Option<f32>,
    pub align: Option<LayoutAlign>,
    pub direction: Option<LayoutFlowDirection>,
    pub compact: Option<bool>,
    #[cfg_attr(feature = "source", schemars(range(min = 0.25, max = 4.0)))]
    pub scale: Option<f32>,
    #[cfg_attr(feature = "source", schemars(range(min = 0.0, max = 1.0)))]
    pub opacity: Option<f32>,
    pub hidden: Option<bool>,
    /// When `true`, clears all inherited breakpoint overrides from parent
    /// layouts before applying this slot's own `overrides`.
    pub clear_overrides: Option<bool>,
    pub overrides: Option<BreakpointOverrides<HudSlotPatch>>,
}

impl HudSlotSpec {
    fn base_patch(&self) -> HudSlotPatch {
        HudSlotPatch {
            reset: None,
            zone: self.zone,
            order: self.order,
            gap: self.gap,
            align: self.align,
            direction: self.direction,
            compact: self.compact,
            scale: self.scale,
            opacity: self.opacity,
            hidden: self.hidden,
        }
    }

    fn overlay(&self, over: &Self) -> Self {
        let base_overrides = if over.clear_overrides == Some(true) {
            None
        } else {
            self.overrides.as_ref()
        };
        let overrides = match (base_overrides, &over.overrides) {
            (None, None) => None,
            (Some(a), None) => Some(a.clone()),
            (None, Some(b)) => Some(b.clone()),
            (Some(a), Some(b)) => Some(BreakpointOverrides {
                phone_portrait: merge_opt(
                    &a.phone_portrait,
                    &b.phone_portrait,
                    HudSlotPatch::overlay,
                ),
                phone_landscape: merge_opt(
                    &a.phone_landscape,
                    &b.phone_landscape,
                    HudSlotPatch::overlay,
                ),
                tablet: merge_opt(&a.tablet, &b.tablet, HudSlotPatch::overlay),
                desktop: merge_opt(&a.desktop, &b.desktop, HudSlotPatch::overlay),
                ultrawide: merge_opt(&a.ultrawide, &b.ultrawide, HudSlotPatch::overlay),
            }),
        };
        Self {
            zone: over.zone.or(self.zone),
            order: over.order.or(self.order),
            gap: over.gap.or(self.gap),
            align: over.align.or(self.align),
            direction: over.direction.or(self.direction),
            compact: over.compact.or(self.compact),
            scale: over.scale.or(self.scale),
            opacity: over.opacity.or(self.opacity),
            hidden: over.hidden.or(self.hidden),
            clear_overrides: None,
            overrides,
        }
    }

    fn validate(&self, at: &str) -> Result<(), String> {
        self.base_patch().validate(at)?;
        if let Some(o) = &self.overrides {
            for (name, patch) in [
                ("phonePortrait", &o.phone_portrait),
                ("phoneLandscape", &o.phone_landscape),
                ("tablet", &o.tablet),
                ("desktop", &o.desktop),
                ("ultrawide", &o.ultrawide),
            ] {
                if let Some(p) = patch {
                    p.validate(&format!("{at}.overrides.{name}"))?;
                }
            }
        }
        Ok(())
    }

    fn resolve(&self, default_gap: f32, bp: Breakpoint, ultrawide: bool) -> ResolvedHudSlot {
        let mut p = self.base_patch();
        if let Some(o) = &self.overrides {
            let bp_patch = match bp {
                Breakpoint::PhonePortrait => &o.phone_portrait,
                Breakpoint::PhoneLandscape => &o.phone_landscape,
                Breakpoint::Tablet => &o.tablet,
                Breakpoint::Desktop => &o.desktop,
            };
            if let Some(patch) = bp_patch {
                p = p.overlay(patch);
            }
            if ultrawide && let Some(patch) = &o.ultrawide {
                p = p.overlay(patch);
            }
        }
        ResolvedHudSlot {
            zone: p.zone.unwrap_or(HudZone::TopStart),
            order: p.order.unwrap_or(0),
            gap: p.gap.unwrap_or(default_gap),
            align: p.align.unwrap_or(LayoutAlign::Start),
            direction: p.direction.unwrap_or(LayoutFlowDirection::Column),
            compact: p.compact.unwrap_or(false),
            scale: p.scale.unwrap_or(1.0),
            opacity: p.opacity.unwrap_or(1.0),
            hidden: p.hidden.unwrap_or(false),
        }
    }
}

/// Authored HUD topology configuration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HudLayoutSpec {
    /// Maximum HUD aspect ratio on ultrawide displays (`0` disables capping;
    /// unset uses the engine default 16:9).
    #[cfg_attr(feature = "source", schemars(range(min = 0)))]
    pub max_aspect: Option<f32>,
    /// Outer safe margin inside the HUD band in CSS px.
    #[cfg_attr(feature = "source", schemars(range(min = 0), extend("x-og-unit" = "px")))]
    pub margin: Option<f32>,
    /// Default gap between items inside HUD docking zones in CSS px.
    #[cfg_attr(feature = "source", schemars(range(min = 0), extend("x-og-unit" = "px")))]
    pub gap: Option<f32>,
    /// How bottom HUD zones clear touch controls on coarse pointers.
    pub touch_clearance: Option<HudTouchClearance>,
    /// Named HUD docking slots (`vitals`, `minimap`, `abilities`, `ammo`, …).
    #[serde(default)]
    pub slots: BTreeMap<String, HudSlotSpec>,
}

impl HudLayoutSpec {
    fn overlay(&self, over: &Self) -> Self {
        let mut slots = self.slots.clone();
        for (name, spec) in &over.slots {
            slots
                .entry(name.clone())
                .and_modify(|have| *have = have.overlay(spec))
                .or_insert_with(|| spec.clone());
        }
        Self {
            max_aspect: over.max_aspect.or(self.max_aspect),
            margin: over.margin.or(self.margin),
            gap: over.gap.or(self.gap),
            touch_clearance: over.touch_clearance.or(self.touch_clearance),
            slots,
        }
    }

    fn validate(&self) -> Result<(), String> {
        if let Some(a) = self.max_aspect
            && (!a.is_finite() || a < 0.0)
        {
            return Err("hud.maxAspect: expected a finite number >= 0".into());
        }
        if let Some(m) = self.margin
            && (!m.is_finite() || m < 0.0)
        {
            return Err("hud.margin: expected a finite number >= 0".into());
        }
        if let Some(g) = self.gap
            && (!g.is_finite() || g < 0.0)
        {
            return Err("hud.gap: expected a finite number >= 0".into());
        }
        for (name, slot) in &self.slots {
            if !is_kebab(name) {
                return Err(format!("hud.slots.{name}: expected a kebab-case slot name"));
            }
            slot.validate(&format!("hud.slots.{name}"))?;
        }
        Ok(())
    }
}

/// Sparse patch for one screen stage rule.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenRulePatch {
    /// When `true` inside a breakpoint override, clears inherited override
    /// fields from parent layouts before applying the rest of this patch.
    pub reset: Option<bool>,
    pub arrangement: Option<ScreenArrangement>,
    pub measure: Option<LayoutMeasure>,
    #[cfg_attr(feature = "source", schemars(range(min = 0), extend("x-og-unit" = "px")))]
    pub padding: Option<f32>,
    #[cfg_attr(feature = "source", schemars(range(min = 0), extend("x-og-unit" = "px")))]
    pub gap: Option<f32>,
    pub show_aside: Option<bool>,
    pub show_footer: Option<bool>,
}

impl ScreenRulePatch {
    fn overlay(&self, over: &Self) -> Self {
        if over.reset == Some(true) {
            return Self {
                reset: None,
                ..over.clone()
            };
        }
        Self {
            reset: None,
            arrangement: over.arrangement.or(self.arrangement),
            measure: over.measure.or(self.measure),
            padding: over.padding.or(self.padding),
            gap: over.gap.or(self.gap),
            show_aside: over.show_aside.or(self.show_aside),
            show_footer: over.show_footer.or(self.show_footer),
        }
    }

    fn validate(&self, at: &str) -> Result<(), String> {
        if let Some(p) = self.padding
            && (!p.is_finite() || p < 0.0)
        {
            return Err(format!("{at}.padding: expected a finite number >= 0"));
        }
        if let Some(g) = self.gap
            && (!g.is_finite() || g < 0.0)
        {
            return Err(format!("{at}.gap: expected a finite number >= 0"));
        }
        Ok(())
    }
}

/// Authored `<ScreenStage>` rule with optional per-breakpoint overrides.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenRuleSpec {
    pub arrangement: Option<ScreenArrangement>,
    pub measure: Option<LayoutMeasure>,
    #[cfg_attr(feature = "source", schemars(range(min = 0), extend("x-og-unit" = "px")))]
    pub padding: Option<f32>,
    #[cfg_attr(feature = "source", schemars(range(min = 0), extend("x-og-unit" = "px")))]
    pub gap: Option<f32>,
    pub show_aside: Option<bool>,
    pub show_footer: Option<bool>,
    /// When `true`, clears all inherited breakpoint overrides from parent
    /// layouts before applying this screen's own `overrides`.
    pub clear_overrides: Option<bool>,
    pub overrides: Option<BreakpointOverrides<ScreenRulePatch>>,
}

impl ScreenRuleSpec {
    fn base_patch(&self) -> ScreenRulePatch {
        ScreenRulePatch {
            reset: None,
            arrangement: self.arrangement,
            measure: self.measure,
            padding: self.padding,
            gap: self.gap,
            show_aside: self.show_aside,
            show_footer: self.show_footer,
        }
    }

    fn overlay(&self, over: &Self) -> Self {
        let base_overrides = if over.clear_overrides == Some(true) {
            None
        } else {
            self.overrides.as_ref()
        };
        let overrides = match (base_overrides, &over.overrides) {
            (None, None) => None,
            (Some(a), None) => Some(a.clone()),
            (None, Some(b)) => Some(b.clone()),
            (Some(a), Some(b)) => Some(BreakpointOverrides {
                phone_portrait: merge_opt(
                    &a.phone_portrait,
                    &b.phone_portrait,
                    ScreenRulePatch::overlay,
                ),
                phone_landscape: merge_opt(
                    &a.phone_landscape,
                    &b.phone_landscape,
                    ScreenRulePatch::overlay,
                ),
                tablet: merge_opt(&a.tablet, &b.tablet, ScreenRulePatch::overlay),
                desktop: merge_opt(&a.desktop, &b.desktop, ScreenRulePatch::overlay),
                ultrawide: merge_opt(&a.ultrawide, &b.ultrawide, ScreenRulePatch::overlay),
            }),
        };
        Self {
            arrangement: over.arrangement.or(self.arrangement),
            measure: over.measure.or(self.measure),
            padding: over.padding.or(self.padding),
            gap: over.gap.or(self.gap),
            show_aside: over.show_aside.or(self.show_aside),
            show_footer: over.show_footer.or(self.show_footer),
            clear_overrides: None,
            overrides,
        }
    }

    fn validate(&self, at: &str) -> Result<(), String> {
        self.base_patch().validate(at)?;
        if let Some(o) = &self.overrides {
            for (name, patch) in [
                ("phonePortrait", &o.phone_portrait),
                ("phoneLandscape", &o.phone_landscape),
                ("tablet", &o.tablet),
                ("desktop", &o.desktop),
                ("ultrawide", &o.ultrawide),
            ] {
                if let Some(p) = patch {
                    p.validate(&format!("{at}.overrides.{name}"))?;
                }
            }
        }
        Ok(())
    }

    fn resolve(&self, bp: Breakpoint, ultrawide: bool) -> ResolvedScreenRule {
        let mut p = self.base_patch();
        if let Some(o) = &self.overrides {
            let bp_patch = match bp {
                Breakpoint::PhonePortrait => &o.phone_portrait,
                Breakpoint::PhoneLandscape => &o.phone_landscape,
                Breakpoint::Tablet => &o.tablet,
                Breakpoint::Desktop => &o.desktop,
            };
            if let Some(patch) = bp_patch {
                p = p.overlay(patch);
            }
            if ultrawide && let Some(patch) = &o.ultrawide {
                p = p.overlay(patch);
            }
        }
        ResolvedScreenRule {
            arrangement: p.arrangement.unwrap_or(ScreenArrangement::Center),
            measure: p.measure.unwrap_or(LayoutMeasure::Md),
            padding: p.padding.unwrap_or(24.0),
            gap: p.gap.unwrap_or(16.0),
            show_aside: p.show_aside.unwrap_or(true),
            show_footer: p.show_footer.unwrap_or(true),
        }
    }
}

/// Inline layout patch carried inside a `file.pack` or theme `layout` dimension
/// (no `extends` or `about`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayoutPatchInput {
    pub density: Option<LayoutDensity>,
    pub hud: Option<HudLayoutSpec>,
    #[serde(default)]
    pub screens: BTreeMap<String, ScreenRuleSpec>,
    #[serde(default)]
    pub variants: BTreeMap<String, String>,
}

/// Checked `file.layout` author declaration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars", extend("x-og-output-kind" = "layout"))
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(bound(deserialize = "R: Deserialize<'de>"))]
pub struct LayoutInput<R = String> {
    /// Ignored author annotation.
    pub about: Option<serde_json::Value>,
    /// Parent layout (`@layouts/<slug>` or a `ref(...)` to a `file.layout`).
    pub extends: Option<LayoutBase<R>>,
    /// Target spacing and hit-target density.
    pub density: Option<LayoutDensity>,
    /// HUD band, safe margins, touch clearance, and named docking slots.
    pub hud: Option<HudLayoutSpec>,
    /// Per-screen stage rules keyed by kebab-case screen name (`main-menu`, `pause`, …).
    #[serde(default)]
    pub screens: BTreeMap<String, ScreenRuleSpec>,
    /// Slot class overrides (`Screen.*`, `Hud.*`, or any `Component.slot[.variant]`).
    #[serde(default)]
    pub variants: BTreeMap<String, String>,
}

/// Compiled native layout layer (carried in cooked `og.UiLayout` blobs and
/// optionally inside a style pack's [`crate::pack::Layer`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub density: Option<LayoutDensity>,
    pub hud: HudLayoutSpec,
    pub screens: BTreeMap<String, ScreenRuleSpec>,
    pub variants: BTreeMap<String, String>,
}

/// Concrete resolved HUD slot for the active `(Breakpoint, ultrawide)`.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedHudSlot {
    pub zone: HudZone,
    pub order: i32,
    pub gap: f32,
    pub align: LayoutAlign,
    pub direction: LayoutFlowDirection,
    pub compact: bool,
    pub scale: f32,
    pub opacity: f32,
    pub hidden: bool,
}

/// Concrete resolved HUD topology for the active `(Breakpoint, ultrawide)`.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedHudLayout {
    pub max_aspect: f32,
    pub margin: f32,
    pub gap: f32,
    pub touch_clearance: HudTouchClearance,
    pub slots: BTreeMap<String, ResolvedHudSlot>,
}

/// Concrete resolved `<ScreenStage>` rule for the active `(Breakpoint, ultrawide)`.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedScreenRule {
    pub arrangement: ScreenArrangement,
    pub measure: LayoutMeasure,
    pub padding: f32,
    pub gap: f32,
    pub show_aside: bool,
    pub show_footer: bool,
}

/// Concrete resolved layout returned by `og.ui.layout` / `og.ui.frameLayout`.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedLayout {
    pub id: String,
    pub density: LayoutDensity,
    pub hud: ResolvedHudLayout,
    pub screens: BTreeMap<String, ResolvedScreenRule>,
}

impl Layout {
    /// Build and validate a native layout layer from a `file.layout` input.
    pub fn from_input<R>(input: LayoutInput<R>) -> Result<Self, String> {
        Self::from_patch(LayoutPatchInput {
            density: input.density,
            hud: input.hud,
            screens: input.screens,
            variants: input.variants,
        })
    }

    /// Build and validate a native layout layer from an inline pack/dimension patch.
    pub fn from_patch(patch: LayoutPatchInput) -> Result<Self, String> {
        let hud = patch.hud.unwrap_or_default();
        hud.validate()?;
        for (name, rule) in &patch.screens {
            if !is_kebab(name) {
                return Err(format!("screens.{name}: expected a kebab-case screen name"));
            }
            rule.validate(&format!("screens.{name}"))?;
        }
        let mut variants = BTreeMap::new();
        for (key, class) in patch.variants {
            if !is_variant_key(&key) {
                return Err(format!("variants.{key}: expected Component.slot[.variant]"));
            }
            variants.insert(key, class.trim().to_owned());
        }
        Ok(Self {
            density: patch.density,
            hud,
            screens: patch.screens,
            variants,
        })
    }

    /// Engine baseline layout: left-rail desktop menus (bottom-stack on portrait
    /// phone), centered modals/results, and 4-corner + bottom-center HUD with
    /// 16:9 ultrawide capping and stacked touch clearance.
    pub fn builtin_default() -> Self {
        let slot = |zone: HudZone, order: i32, compact_phone: bool| HudSlotSpec {
            zone: Some(zone),
            order: Some(order),
            align: Some(match zone {
                HudZone::TopEnd | HudZone::CenterEnd | HudZone::BottomEnd => LayoutAlign::End,
                HudZone::TopCenter | HudZone::Center | HudZone::BottomCenter => LayoutAlign::Center,
                _ => LayoutAlign::Start,
            }),
            direction: Some(LayoutFlowDirection::Column),
            compact: Some(false),
            scale: Some(1.0),
            opacity: Some(1.0),
            hidden: Some(false),
            overrides: compact_phone.then(|| BreakpointOverrides {
                phone_portrait: Some(HudSlotPatch {
                    compact: Some(true),
                    ..Default::default()
                }),
                phone_landscape: Some(HudSlotPatch {
                    compact: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };

        let mut slots = BTreeMap::new();
        slots.insert("objectives".into(), slot(HudZone::TopStart, 0, true));
        slots.insert("status".into(), slot(HudZone::TopStart, 1, true));
        slots.insert("banner".into(), slot(HudZone::TopCenter, 0, true));
        slots.insert("pause".into(), slot(HudZone::TopEnd, -10, true));
        slots.insert("minimap".into(), slot(HudZone::TopEnd, 0, true));
        slots.insert("feed".into(), slot(HudZone::TopEnd, 1, true));
        slots.insert("prompt".into(), slot(HudZone::Center, 0, false));
        slots.insert("vitals".into(), slot(HudZone::BottomStart, 0, true));
        slots.insert("abilities".into(), slot(HudZone::BottomCenter, 0, true));
        slots.insert("ammo".into(), slot(HudZone::BottomEnd, 0, true));

        let screen =
            |arrangement: ScreenArrangement,
             measure: LayoutMeasure,
             padding: f32,
             gap: f32,
             show_aside: bool,
             phone_portrait: Option<ScreenRulePatch>,
             phone_landscape: Option<ScreenRulePatch>| ScreenRuleSpec {
                arrangement: Some(arrangement),
                measure: Some(measure),
                padding: Some(padding),
                gap: Some(gap),
                show_aside: Some(show_aside),
                show_footer: Some(true),
                clear_overrides: None,
                overrides: (phone_portrait.is_some() || phone_landscape.is_some()).then_some(
                    BreakpointOverrides {
                        phone_portrait,
                        phone_landscape,
                        ..Default::default()
                    },
                ),
            };

        let mut screens = BTreeMap::new();
        screens.insert(
            "main-menu".into(),
            screen(
                ScreenArrangement::RailStart,
                LayoutMeasure::Md,
                32.0,
                16.0,
                true,
                Some(ScreenRulePatch {
                    arrangement: Some(ScreenArrangement::BottomStack),
                    measure: Some(LayoutMeasure::Full),
                    padding: Some(20.0),
                    show_aside: Some(false),
                    ..Default::default()
                }),
                Some(ScreenRulePatch {
                    arrangement: Some(ScreenArrangement::RailStart),
                    measure: Some(LayoutMeasure::Sm),
                    padding: Some(16.0),
                    show_aside: Some(false),
                    ..Default::default()
                }),
            ),
        );
        screens.insert(
            "pause".into(),
            screen(
                ScreenArrangement::RailStart,
                LayoutMeasure::Sm,
                32.0,
                16.0,
                true,
                Some(ScreenRulePatch {
                    arrangement: Some(ScreenArrangement::BottomStack),
                    measure: Some(LayoutMeasure::Full),
                    padding: Some(20.0),
                    show_aside: Some(false),
                    ..Default::default()
                }),
                Some(ScreenRulePatch {
                    padding: Some(16.0),
                    show_aside: Some(false),
                    ..Default::default()
                }),
            ),
        );
        screens.insert(
            "title".into(),
            screen(
                ScreenArrangement::Center,
                LayoutMeasure::Lg,
                32.0,
                20.0,
                false,
                Some(ScreenRulePatch {
                    padding: Some(20.0),
                    ..Default::default()
                }),
                Some(ScreenRulePatch {
                    padding: Some(16.0),
                    ..Default::default()
                }),
            ),
        );
        screens.insert(
            "settings".into(),
            screen(
                ScreenArrangement::Split,
                LayoutMeasure::Lg,
                28.0,
                16.0,
                true,
                Some(ScreenRulePatch {
                    arrangement: Some(ScreenArrangement::Sheet),
                    measure: Some(LayoutMeasure::Full),
                    padding: Some(16.0),
                    show_aside: Some(false),
                    ..Default::default()
                }),
                Some(ScreenRulePatch {
                    arrangement: Some(ScreenArrangement::Center),
                    measure: Some(LayoutMeasure::Lg),
                    padding: Some(16.0),
                    show_aside: Some(false),
                    ..Default::default()
                }),
            ),
        );
        for (name, measure) in [
            ("controls", LayoutMeasure::Lg),
            ("save-load", LayoutMeasure::Lg),
            ("leaderboard", LayoutMeasure::Xl),
        ] {
            screens.insert(
                name.into(),
                screen(
                    ScreenArrangement::Center,
                    measure,
                    28.0,
                    16.0,
                    false,
                    Some(ScreenRulePatch {
                        arrangement: Some(ScreenArrangement::Sheet),
                        measure: Some(LayoutMeasure::Full),
                        padding: Some(16.0),
                        ..Default::default()
                    }),
                    Some(ScreenRulePatch {
                        padding: Some(16.0),
                        ..Default::default()
                    }),
                ),
            );
        }
        screens.insert(
            "results".into(),
            screen(
                ScreenArrangement::Center,
                LayoutMeasure::Lg,
                28.0,
                20.0,
                true,
                Some(ScreenRulePatch {
                    arrangement: Some(ScreenArrangement::BottomStack),
                    measure: Some(LayoutMeasure::Full),
                    padding: Some(20.0),
                    show_aside: Some(false),
                    ..Default::default()
                }),
                Some(ScreenRulePatch {
                    padding: Some(16.0),
                    ..Default::default()
                }),
            ),
        );
        screens.insert(
            "game-over".into(),
            screen(
                ScreenArrangement::Center,
                LayoutMeasure::Md,
                28.0,
                20.0,
                false,
                Some(ScreenRulePatch {
                    arrangement: Some(ScreenArrangement::BottomStack),
                    measure: Some(LayoutMeasure::Full),
                    padding: Some(20.0),
                    ..Default::default()
                }),
                Some(ScreenRulePatch {
                    padding: Some(16.0),
                    ..Default::default()
                }),
            ),
        );
        screens.insert(
            "mode-select".into(),
            screen(
                ScreenArrangement::Center,
                LayoutMeasure::Xl,
                28.0,
                16.0,
                true,
                Some(ScreenRulePatch {
                    arrangement: Some(ScreenArrangement::Sheet),
                    measure: Some(LayoutMeasure::Full),
                    padding: Some(16.0),
                    show_aside: Some(false),
                    ..Default::default()
                }),
                Some(ScreenRulePatch {
                    padding: Some(16.0),
                    ..Default::default()
                }),
            ),
        );
        screens.insert(
            "loading".into(),
            screen(
                ScreenArrangement::BottomStack,
                LayoutMeasure::Full,
                28.0,
                16.0,
                false,
                Some(ScreenRulePatch {
                    padding: Some(20.0),
                    ..Default::default()
                }),
                Some(ScreenRulePatch {
                    padding: Some(16.0),
                    ..Default::default()
                }),
            ),
        );
        for (name, measure) in [
            ("credits", LayoutMeasure::Md),
            ("calibration", LayoutMeasure::Lg),
            ("flow-chapters", LayoutMeasure::Lg),
            ("flow-gallery", LayoutMeasure::Xl),
            ("flow-chart", LayoutMeasure::Full),
        ] {
            screens.insert(
                name.into(),
                screen(
                    ScreenArrangement::Center,
                    measure,
                    28.0,
                    16.0,
                    false,
                    Some(ScreenRulePatch {
                        padding: Some(16.0),
                        ..Default::default()
                    }),
                    Some(ScreenRulePatch {
                        padding: Some(16.0),
                        ..Default::default()
                    }),
                ),
            );
        }

        Self {
            density: Some(LayoutDensity::Auto),
            hud: HudLayoutSpec {
                max_aspect: Some(og_ui_model::HUD_MAX_ASPECT),
                margin: Some(16.0),
                gap: Some(12.0),
                touch_clearance: Some(HudTouchClearance::Stack),
                slots,
            },
            screens,
            variants: BTreeMap::new(),
        }
    }

    /// Overlay `over` onto `self`: later non-`None` fields and map entries win.
    pub fn overlay(&self, over: &Self) -> Self {
        let mut screens = self.screens.clone();
        for (name, rule) in &over.screens {
            screens
                .entry(name.clone())
                .and_modify(|have| *have = have.overlay(rule))
                .or_insert_with(|| rule.clone());
        }
        let mut variants = self.variants.clone();
        variants.extend(over.variants.clone());
        Self {
            density: over.density.or(self.density),
            hud: self.hud.overlay(&over.hud),
            screens,
            variants,
        }
    }

    /// Resolve concrete values for the active viewport size class.
    pub fn resolve(&self, id: String, bp: Breakpoint, ultrawide: bool) -> ResolvedLayout {
        self.resolve_for(id, bp, ultrawide, false, false)
    }

    /// Resolve concrete values for the active viewport size class and input
    /// modality (auto-selecting `Pad` density on gamepad and `Touch` on coarse
    /// pointer when `density` is `Auto`).
    pub fn resolve_for(
        &self,
        id: String,
        bp: Breakpoint,
        ultrawide: bool,
        coarse_pointer: bool,
        gamepad: bool,
    ) -> ResolvedLayout {
        let default_gap = self.hud.gap.unwrap_or(12.0);
        let slots = self
            .hud
            .slots
            .iter()
            .map(|(k, v)| (k.clone(), v.resolve(default_gap, bp, ultrawide)))
            .collect();
        let screens = self
            .screens
            .iter()
            .map(|(k, v)| (k.clone(), v.resolve(bp, ultrawide)))
            .collect();
        let raw_density = self.density.unwrap_or(LayoutDensity::Auto);
        let density = if gamepad || coarse_pointer {
            raw_density.resolve(coarse_pointer, gamepad)
        } else {
            raw_density
        };
        ResolvedLayout {
            id,
            density,
            hud: ResolvedHudLayout {
                max_aspect: self.hud.max_aspect.unwrap_or(og_ui_model::HUD_MAX_ASPECT),
                margin: self.hud.margin.unwrap_or(16.0),
                gap: default_gap,
                touch_clearance: self.hud.touch_clearance.unwrap_or(HudTouchClearance::Stack),
                slots,
            },
            screens,
        }
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        bincode::DefaultOptions::new()
            .with_fixint_encoding()
            .serialize(self)
            .map_err(|e| format!("native UI layout: {e}"))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        bincode::DefaultOptions::new()
            .with_fixint_encoding()
            .with_limit(bytes.len() as u64)
            .reject_trailing_bytes()
            .deserialize(bytes)
            .map_err(|e| format!("native UI layout: {e}"))
    }
}

fn merge_opt<T: Clone>(a: &Option<T>, b: &Option<T>, combine: impl Fn(&T, &T) -> T) -> Option<T> {
    match (a, b) {
        (None, None) => None,
        (Some(a), None) => Some(a.clone()),
        (None, Some(b)) => Some(b.clone()),
        (Some(a), Some(b)) => Some(combine(a, b)),
    }
}

fn is_kebab(name: &str) -> bool {
    !name.is_empty()
        && name.split('-').all(|w| {
            !w.is_empty()
                && w.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

fn is_variant_key(k: &str) -> bool {
    let parts: Vec<&str> = k.split('.').collect();
    let name = |p: &str| {
        !p.is_empty()
            && p.starts_with(|c: char| c.is_ascii_lowercase())
            && p.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    matches!(parts.len(), 2 | 3)
        && parts[0].starts_with(|c: char| c.is_ascii_uppercase())
        && parts[0].chars().all(|c| c.is_ascii_alphanumeric())
        && parts[1..].iter().all(|p| name(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_roundtrip_overlay_and_resolve() {
        let base = Layout::builtin_default();
        let over = Layout::from_input::<String>(
            serde_json::from_str(
                r#"{
                    "density": "touch",
                    "hud": {
                        "maxAspect": 2.0,
                        "margin": 12,
                        "slots": {
                            "vitals": {
                                "zone": "top-start",
                                "overrides": {
                                    "phonePortrait": { "zone": "bottom-start", "compact": true }
                                }
                            }
                        }
                    },
                    "screens": {
                        "main-menu": { "arrangement": "center" }
                    },
                    "variants": {
                        "Screen.stage": "gap-6"
                    }
                }"#,
            )
            .unwrap(),
        )
        .unwrap();

        let bytes = over.to_bytes().unwrap();
        let decoded = Layout::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, over);
        assert!(Layout::from_bytes(&bytes[..bytes.len() - 1]).is_err());

        let merged = base.overlay(&decoded);
        let desktop = merged.resolve("test".into(), Breakpoint::Desktop, false);
        assert_eq!(desktop.density, LayoutDensity::Touch);
        assert_eq!(desktop.hud.max_aspect, 2.0);
        assert_eq!(desktop.hud.slots["vitals"].zone, HudZone::TopStart);
        assert_eq!(
            desktop.screens["main-menu"].arrangement,
            ScreenArrangement::Center
        );
        // Phone portrait override from `over` applies on top of `base`.
        let phone = merged.resolve("test".into(), Breakpoint::PhonePortrait, false);
        assert_eq!(phone.hud.slots["vitals"].zone, HudZone::BottomStart);
        assert!(phone.hud.slots["vitals"].compact);
        assert_eq!(
            phone.screens["main-menu"].arrangement,
            ScreenArrangement::BottomStack
        );
    }
}
