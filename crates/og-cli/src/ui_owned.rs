//! What a game's TSX sets that a token or a primitive owns
//! (crates/og-ui-next/CONVENTIONS.md §Components and packs). `og check`
//! reports each as warning OG9115 at the class, naming what owns it:
//!
//! - a padding on an element a padded pack slot dresses (`p-4` beside
//!   `packClass("Panel", "frame")`): the slot's pack sets that room from
//!   its art and density, and a variant of the slot (`Panel.frame.tight`,
//!   `.flush`) gives a closer one;
//! - a radius, shadow, ease, opacity, duration or delay named off the
//!   theme (`rounded-md`, `text-shadow-xs`, `ease-in`, `opacity-40`,
//!   `duration-90`): Tailwind's own steps, the same in every pack, where
//!   the theme has a named one.
//!
//! What stays is geometry, not a step: `rounded-none` (a square corner,
//! as a diamond marker is a square turned), `rounded-full`, `opacity-0`
//! and `opacity-100` (hidden and shown, what an enter or exit runs
//! between), `shadow-none`, `ease-linear` (a constant rate) and a time of
//! 0; and a bracket that reads data (`delay-[${…}ms]`), which a template
//! splits before the check sees it.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The check's code in `og check`'s warnings.
pub const CODE: u32 = 9115;

/// The theme's named steps and the pack slots that set their own pad.
#[derive(Clone, Debug, Default)]
pub struct Owned {
    /// Each theme section's names (`radius`, `shadow`, `ease` …).
    names: BTreeMap<&'static str, BTreeSet<String>>,
    colors: BTreeSet<String>,
    /// Slots (`Panel.frame`, `Panel.frame.tight`) whose classes pad.
    padded: BTreeSet<String>,
}

const SECTIONS: [&str; 7] = [
    "radius",
    "shadow",
    "insetShadow",
    "textShadow",
    "ease",
    "duration",
    "opacity",
];

impl Owned {
    /// From a scheme's theme JSON (`Pack::theme_json`) and the pack's
    /// slots (`Pack::variants`): a variant slot is padded when it or the
    /// slot it refines pads.
    pub fn new(theme: &str, variants: &BTreeMap<String, String>) -> Owned {
        let theme: Value = serde_json::from_str(theme).unwrap_or_default();
        let keys = |k: &str| -> BTreeSet<String> {
            theme
                .get(k)
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .map(|(n, _)| n.clone())
                .collect()
        };
        let names = SECTIONS.iter().map(|&s| (s, keys(s))).collect();
        let pads = |classes: &str| {
            classes
                .split_ascii_whitespace()
                .any(|c| padding(c).is_some())
        };
        let mut padded = BTreeSet::new();
        for (key, classes) in variants {
            let base = key.match_indices('.').nth(1).map(|(i, _)| &key[..i]);
            if pads(classes) || base.and_then(|b| variants.get(b)).is_some_and(|b| pads(b)) {
                padded.insert(key.clone());
            }
        }
        Owned {
            names,
            colors: keys("colors"),
            padded,
        }
    }

    /// Whether the slot `key` sets its own pad.
    pub fn pads(&self, key: &str) -> bool {
        self.padded.contains(key)
    }

    fn named(&self, section: &str, name: &str) -> bool {
        self.names.get(section).is_some_and(|n| n.contains(name))
    }

    fn colour(&self, v: &str) -> bool {
        let v = v.split('/').next().unwrap_or(v);
        self.colors.contains(v) || matches!(v, "current" | "transparent" | "inherit")
    }

    /// The message for a class that names a step off the theme.
    pub fn off_token(&self, class: &str) -> Option<String> {
        let utility = class.rsplit(':').next().unwrap_or(class);
        let utility = utility.trim_start_matches('!');
        let list = |section: &str, prefix: &str| {
            let names: Vec<_> = self
                .names
                .get(section)
                .into_iter()
                .flatten()
                .map(|n| format!("`{prefix}-{n}`"))
                .collect();
            names.join(", ")
        };
        let off = |what: &str, section: &str, prefix: &str| {
            Some(format!(
                "`{class}` is Tailwind's {what}, the same in every pack: use the theme's ({}), so a pack restyles it",
                list(section, prefix)
            ))
        };
        // `rounded`, `rounded-t`, `rounded-tl-md`.
        if let Some(rest) = utility.strip_prefix("rounded") {
            let step = match rest.strip_prefix('-') {
                None if rest.is_empty() => "",
                None => return None,
                Some(r) => match r.split_once('-') {
                    Some((side, step)) if SIDES.contains(&side) => step,
                    None if SIDES.contains(&r) => "",
                    _ => r,
                },
            };
            if step.starts_with('[')
                || matches!(step, "none" | "full")
                || self.named("radius", step)
            {
                return None;
            }
            return off("radius", "radius", "rounded");
        }
        for (prefix, section) in [
            ("inset-shadow", "insetShadow"),
            ("text-shadow", "textShadow"),
            ("shadow", "shadow"),
        ] {
            let Some(rest) = utility.strip_prefix(prefix) else {
                continue;
            };
            let name = match rest.strip_prefix('-') {
                Some(n) => n,
                None if rest.is_empty() => "",
                None => break,
            };
            if name.starts_with('[')
                || name == "none"
                || self.colour(name)
                || self.named(section, name)
                || self.named("shadow", name) && section == "insetShadow"
                || self.named("insetShadow", name) && section == "shadow"
            {
                return None;
            }
            return off("shadow", section, prefix);
        }
        if let Some(name) = utility.strip_prefix("ease-") {
            if name == "linear" || name.starts_with('[') || self.named("ease", name) {
                return None;
            }
            return Some(format!(
                "`{class}` is Tailwind's curve, the same in every pack: use the theme's ({}; `ease-exit` for what leaves), so a motion restyles it",
                list("ease", "ease")
            ));
        }
        if let Some(n) = utility.strip_prefix("opacity-") {
            if matches!(n, "0" | "100") || n.starts_with('[') || self.named("opacity", n) {
                return None;
            }
            return off("opacity", "opacity", "opacity");
        }
        for prefix in ["duration-", "delay-"] {
            if let Some(n) = utility.strip_prefix(prefix) {
                if n == "0" || n.starts_with('[') || self.named("duration", n) {
                    return None;
                }
                return off("time", "duration", prefix.trim_end_matches('-'));
            }
        }
        None
    }
}

const SIDES: [&str; 12] = [
    "t", "r", "b", "l", "s", "e", "tl", "tr", "bl", "br", "ss", "ee",
];

/// A padding utility's side (`p`, `px`, `pt` …), under any variants.
pub fn padding(class: &str) -> Option<&str> {
    let utility = class.rsplit(':').next().unwrap_or(class);
    let (side, value) = utility.trim_start_matches('!').split_once('-')?;
    (matches!(
        side,
        "p" | "px" | "py" | "pt" | "pr" | "pb" | "pl" | "ps" | "pe"
    ) && !value.is_empty())
    .then_some(side)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned() -> Owned {
        let theme = r##"{"radius":{"control":4},"shadow":{"glow":"x"},"insetShadow":{"lit":"x"},
            "textShadow":{"tag":"x"},"ease":{"out":[0,0,1,1],"exit":[0,0,1,1]},
            "duration":{"base":240},"opacity":{"dim":0.4},"colors":{"bg":"#000","accent":"#fff"}}"##;
        let variants = [
            ("Panel.frame", "nine-panel px-6 pt-5"),
            ("Panel.frame.flush", "p-0"),
            ("Chip.frame", "nine-plate"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .into();
        Owned::new(theme, &variants)
    }

    #[test]
    fn names_off_the_theme_are_reported_and_geometry_is_not() {
        let o = owned();
        for class in [
            "rounded-md",
            "rounded-t-lg",
            "rounded",
            "rounded-t",
            "text-shadow-xs",
            "shadow-sm",
            "hover:inset-shadow-sm",
            "ease-in",
            "opacity-40",
            "data-on:opacity-60",
            "duration-90",
            "exit:delay-150",
        ] {
            assert!(o.off_token(class).is_some(), "{class} passed");
        }
        for class in [
            "rounded-control",
            "rounded-tl-control",
            "rounded-none",
            "rounded-full",
            "rounded-[4px]",
            "text-shadow-tag",
            "text-shadow-bg",
            "shadow-glow",
            "shadow-accent/50",
            "inset-shadow-lit",
            "shadow-none",
            "ease-out",
            "ease-exit",
            "ease-linear",
            "opacity-0",
            "opacity-100",
            "opacity-dim",
            "duration-base",
            "delay-0",
            "w-[17rem]",
            "pb-[calc(env(hud-inset-bottom)+1rem)]",
            "roundedness",
        ] {
            assert_eq!(o.off_token(class), None, "{class}");
        }
        assert!(o.off_token("ease-in").unwrap().contains("`ease-exit`"));
        assert!(o.off_token("opacity-40").unwrap().contains("`opacity-dim`"));
    }

    #[test]
    fn a_slot_that_pads_and_its_variants_own_their_pad() {
        let o = owned();
        assert!(o.pads("Panel.frame"));
        assert!(o.pads("Panel.frame.flush"));
        assert!(!o.pads("Chip.frame"));
        assert_eq!(padding("compact:px-3"), Some("px"));
        assert_eq!(padding("pointer-events-none"), None);
        assert_eq!(padding("p-0"), Some("p"));
    }
}
