//! The engine's default pack, from the design tokens
//! (`packages/design/tokens/*.css`): the token table resolved,
//! every colour evaluated (the seeds' relative colours included) and the
//! values written as theme JSON. `default/pack.json` is this module's
//! output, checked in and held equal by a test; regenerate it with
//! `crates/og-ui-next/scripts/gen-pack.sh`.
//!
//! Names follow the tokens: a theme entry is the token's name without its
//! family's prefix (`--color-fg-muted` is the colour `fg-muted`,
//! `--radius-card` the radius `card`, `--font-scale-body-size` the font
//! size `body`), so the theme speaks the design language's words.

#[cfg(feature = "design-gen")]
use crate::tokens::Tokens;
#[cfg(feature = "design-gen")]
use serde_json::{Map, Value, json};

#[cfg(feature = "design-gen")]
const SEED: &str = include_str!("../../../../packages/design/tokens/seed.css");
#[cfg(feature = "design-gen")]
const COLOR: &str = include_str!("../../../../packages/design/tokens/color.css");
#[cfg(feature = "design-gen")]
const MOTION: &str = include_str!("../../../../packages/design/tokens/motion.css");

/// The token files the theme reads, in the order the design applies them.
/// Compiled only under the `design-gen` feature.
#[cfg(feature = "design-gen")]
const FILES: [&str; 8] = [
    SEED,
    COLOR,
    include_str!("../../../../packages/design/tokens/type.css"),
    include_str!("../../../../packages/design/tokens/space.css"),
    include_str!("../../../../packages/design/tokens/density.css"),
    include_str!("../../../../packages/design/tokens/effect.css"),
    MOTION,
    include_str!("../../../../packages/design/tokens/role.css"),
];

/// The palette's files: the seeds and the colours derived from them.
#[cfg(feature = "design-gen")]
const PALETTE: [&str; 2] = [SEED, COLOR];

/// The generated default pack JSON (used by cook/tooling drift checks; runtime
/// decodes `default/pack.ogp` via [`super::PackBlob::default_cached`]).
pub const DEFAULT_PACK: &str = include_str!("../../default/pack.json");

/// The token table of `files`.
#[cfg(feature = "design-gen")]
fn table(files: &[&str]) -> Tokens {
    Tokens::parse(&files.concat())
}

/// The design's motion durations (`--motion-duration-<name>`) by name, in
/// milliseconds: read directly from the pre-compiled binary [`super::PackBlob`]
/// with zero CSS or JSON parsing.
pub fn durations() -> std::collections::BTreeMap<String, f32> {
    super::blob::PackBlob::default_cached()
        .theme
        .duration_ms
        .clone()
}

/// Every token's name in `files`, in their order.
#[cfg(feature = "design-gen")]
fn names(files: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for file in files {
        for (_, body) in crate::sheet::blocks(file) {
            for (name, _) in crate::sheet::declarations(body) {
                if name.starts_with("--") && !out.iter().any(|n| n == name) {
                    out.push(name.to_owned());
                }
            }
        }
    }
    out
}

/// A resolved colour as `#rrggbb` or `#rrggbbaa`.
#[cfg(feature = "design-gen")]
fn hex(text: &str) -> Option<String> {
    let c = og_css::color::parse_str(text).ok()?.literal()?;
    let [r, g, b] = c.rgb;
    let a = (c.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(match a {
        255 => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => format!("#{r:02x}{g:02x}{b:02x}{a:02x}"),
    })
}

/// The design palette (`--color-*`), derived from `seeds` via the Rust
/// OKLCH perceptual palette engine as a dark or a light palette (`dark`),
/// or directly from `color.css` when no custom seeds are given.
#[cfg(feature = "design-gen")]
pub fn colors(seeds: &str, dark: bool) -> Map<String, Value> {
    if !seeds.trim().is_empty() {
        return crate::theme::palette_from_seed_css(seeds, dark);
    }
    let t = table(&PALETTE);
    let mut out = Map::new();
    for n in names(&PALETTE) {
        let Some(name) = n.strip_prefix("--color-") else {
            continue;
        };
        if let Some(c) = t.get(&n).and_then(hex) {
            out.insert(name.to_owned(), Value::String(c));
        }
    }
    out
}

/// `12px` or `12` as points.
#[cfg(feature = "design-gen")]
fn px(text: &str) -> Option<f64> {
    let t = text.trim();
    t.strip_suffix("px").unwrap_or(t).trim().parse().ok()
}

/// `-0.01em` as ems.
#[cfg(feature = "design-gen")]
fn em(text: &str) -> Option<f64> {
    text.trim().strip_suffix("em")?.parse().ok()
}

#[cfg(feature = "design-gen")]
fn round(v: f64) -> Value {
    json!((v * 10000.0).round() / 10000.0)
}

/// `cubic-bezier(a, b, c, d)` as its four numbers.
#[cfg(feature = "design-gen")]
fn bezier(text: &str) -> Option<Value> {
    let inner = text
        .trim()
        .strip_prefix("cubic-bezier(")?
        .strip_suffix(')')?;
    let n: Vec<f64> = inner
        .split(',')
        .map(|x| x.trim().parse().ok())
        .collect::<Option<_>>()?;
    (n.len() == 4).then(|| json!(n))
}

/// A box shadow with each layer's colour evaluated (a token's relative
/// colour or `var()` as `#rrggbbaa`), which NSH's theme reads.
#[cfg(feature = "design-gen")]
fn shadow(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0;
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        match hex(word).filter(|_| word.contains('(')) {
            Some(c) => out.push_str(&c),
            None => out.push_str(word),
        }
        word.clear();
    };
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ' ' | ',' if depth == 0 => {
                flush(&mut word, &mut out);
                out.push(c);
                continue;
            }
            _ => {}
        }
        word.push(c);
    }
    flush(&mut word, &mut out);
    out
}

/// The theme in a token table.
#[cfg(feature = "design-gen")]
fn theme(t: &Tokens, names: &[String]) -> Map<String, Value> {
    let mut sections: Map<String, Value> = Map::new();
    let mut put = |section: &str, name: &str, v: Value| {
        let s = sections
            .entry(section)
            .or_insert_with(|| Value::Object(Map::new()));
        s.as_object_mut().unwrap().insert(name.to_owned(), v);
    };
    for n in names {
        let Some(v) = t.get(n) else { continue };
        let v = v.trim();
        let after = |p: &str| n.strip_prefix(p);
        if let Some(name) = after("--color-") {
            if let Some(c) = hex(v) {
                put("colors", name, Value::String(c));
            }
        } else if let Some(name) = after("--metal-") {
            if let Some(c) = hex(v) {
                put("colors", &format!("metal-{name}"), Value::String(c));
            }
        } else if let Some(name) = after("--hue-") {
            if let Some(c) = hex(v) {
                put("colors", &format!("hue-{name}"), Value::String(c));
            }
        } else if let Some((section, name)) = after("--space-")
            .map(|n| ("space", n))
            .or_else(|| after("--size-").map(|n| ("size", n)))
        {
            if let Some(fixed) = px(v) {
                let mut values = Map::new();
                for density in ["compact", "comfortable", "touch", "pad"] {
                    let value = t
                        .get(&format!("--density-{density}-{section}-{name}"))
                        .and_then(px)
                        .unwrap_or(fixed);
                    values.insert(density.into(), json!(value));
                }
                let value = if values.values().all(|v| *v == json!(fixed)) {
                    json!(fixed)
                } else {
                    Value::Object(values)
                };
                put(section, name, value);
            }
        } else if let Some(name) = after("--radius-") {
            if let Some(r) = px(v) {
                put("radius", name, json!(r));
            }
        } else if let Some(step) = after("--font-scale-").and_then(|s| s.strip_suffix("-size")) {
            let line = t
                .get(&format!("--font-scale-{step}-line-height"))
                .and_then(px);
            if let (Some(size), Some(line)) = (px(v), line) {
                put("fontSize", step, json!([size, round(line / size)]));
            }
        } else if let Some(step) = after("--font-cjk-line-height-") {
            let size = t.get(&format!("--font-scale-{step}-size")).and_then(px);
            if let (Some(line), Some(size)) = (px(v), size) {
                put("leading", &format!("cjk-{step}"), round(line / size));
            }
        } else if let Some(step) =
            after("--font-scale-").and_then(|s| s.strip_suffix("-letter-spacing"))
        {
            if let Some(e) = em(v) {
                put("tracking", step, round(e));
            }
        } else if let Some(name) = after("--font-tracking-") {
            if let Some(e) = em(v) {
                put("tracking", name, round(e));
            }
        } else if let Some(name) = after("--font-leading-") {
            if let Ok(l) = v.parse::<f64>() {
                put("leading", name, round(l));
            }
        } else if let Some(name) = after("--font-weight-") {
            if let Ok(w) = v.parse::<u16>() {
                put("fontWeight", name, json!(w));
            }
        } else if let Some(name) = ["sans", "display", "mono", "rounded"]
            .iter()
            .find(|f| n == &format!("--font-{f}"))
        {
            put("fontFamily", name, Value::String(v.to_owned()));
        } else if n == "--role-tag-halo" {
            // The halo text over the scene wears: `text-shadow-tag`.
            put("textShadow", "tag", Value::String(shadow(v)));
        } else if let Some(name) = after("--text-shadow-") {
            put("textShadow", name, Value::String(shadow(v)));
        } else if let Some(name) = after("--inset-shadow-") {
            put("insetShadow", name, Value::String(shadow(v)));
        } else if let Some(name) = after("--shadow-") {
            put("shadow", name, Value::String(shadow(v)));
        } else if let Some(name) = after("--motion-easing-") {
            if let Some(b) = bezier(v) {
                put("ease", name, b);
            } else if v.starts_with("linear(") {
                // Export spring/snappy/bounce overshoot curves as cubic-bezier
                // approximations so `ease-spring`, `ease-snappy`, `ease-bounce`
                // resolve cleanly in Tailwind utilities.
                let approx = match name {
                    "spring" => Some([0.34, 1.32, 0.64, 1.0]),
                    "snappy" => Some([0.22, 1.24, 0.36, 1.0]),
                    "bounce" => Some([0.34, 1.56, 0.64, 1.0]),
                    _ => None,
                };
                if let Some(b) = approx {
                    put("ease", name, json!(b));
                }
            }
        } else if let Some(name) = after("--motion-duration-") {
            // `duration-base`, `delay-fast`: milliseconds.
            if let Some(ms) = v
                .strip_suffix("ms")
                .and_then(|n| n.trim().parse::<f64>().ok())
            {
                put("duration", name, json!(ms));
            }
        } else if let Some(name) = after("--motion-scale-") {
            if let Ok(f) = v.parse::<f64>() {
                put("scale", name, round(f));
            }
        } else if let Some(name) = after("--opacity-") {
            if let Ok(f) = v.parse::<f64>() {
                put("opacity", name, round(f));
            }
        } else if let Some(name) = after("--stroke-") {
            // `ring-regular`, `border-thick`: a line width of the scale.
            if let Some(w) = px(v) {
                put("stroke", name, json!(w));
            }
        } else if let Some(name) = after("--measure-") {
            if let Some(w) = px(v) {
                put("container", name, json!(w));
            }
        } else if let Some(name) = after("--vars-material-blur") {
            let name = name.strip_prefix('-').unwrap_or("regular");
            if let Some(b) = px(v) {
                put("blur", name, json!(b));
            }
        }
    }
    // One rem is the body type step (docs/ui.md, Units), not NSH's 16:
    // a bracketed `[1.143rem]` is 16 px of the design, as `p-4` is.
    if let Some(body) = t.get("--font-scale-body-size").and_then(px) {
        sections.insert("rem".to_owned(), json!(body));
    }
    sections
}

#[cfg(feature = "design-gen")]
mod assets;
#[cfg(feature = "design-gen")]
mod slots;
#[cfg(feature = "design-gen")]
use assets::{Timing, icons, shapes, sounds};
#[cfg(feature = "design-gen")]
pub use slots::SLOTS;

/// What the theme takes in high contrast: the entries of the
/// `:root[data-contrast=more]` tokens' theme that differ from the plain one.
#[cfg(feature = "design-gen")]
fn contrast(names: &[String]) -> Value {
    let t = table(&FILES);
    let (plain, more) = (theme(&t, names), theme(&t.table(true), names));
    let mut out = Map::new();
    for (section, v) in more {
        let (Value::Object(m), Some(Value::Object(p))) = (v, plain.get(&section)) else {
            continue;
        };
        let changed: Map<String, Value> =
            m.into_iter().filter(|(k, v)| p.get(k) != Some(v)).collect();
        if !changed.is_empty() {
            out.insert(section, Value::Object(changed));
        }
    }
    Value::Object(out)
}

/// `default/pack.json`: the design tokens as a pack.
#[cfg(feature = "design-gen")]
pub fn default_pack_json() -> String {
    let names = names(&FILES);
    let motion = table(&[MOTION]);
    let pack = json!({
        "about": "The engine's default pack, generated from packages/design/tokens/*.css by crates/og-ui-next/scripts/gen-pack.sh; never edit it by hand. Theme names are the tokens' without their prefix: --color-fg-muted is the colour fg-muted, --radius-card the radius card, --font-scale-body-size the font size body.",
        "theme": theme(&table(&FILES), &names),
        "contrast": contrast(&names),
        "variants": SLOTS.iter().flat_map(|area| area.iter()).map(|&(slot, _, dress)| {
            let dress = match slot {
                "Press.feedback" => Timing(&motion).press(),
                "Screen.frame" => Timing(&motion).screen(),
                "Modal.frame" => Timing(&motion).modal(),
                "Modal.scrim" => Timing(&motion).scrim(),
                "List.cascade" => Timing(&motion).cascade(),
                "Count.roll" => Timing(&motion).count(),
                "Tab.indicator" => Timing(&motion).indicator("tab"),
                "Cursor.glide" => Timing(&motion).glide(),
                "Bar.fill" => Timing(&motion).bar(),
                "Bar.trail" => Timing(&motion).trail(),
                _ => dress.to_owned(),
            };
            (slot.to_string(), json!(dress))
        }).collect::<Map<_, _>>(),
        "images": shapes(),
        "materials": {
            "celebrate-light": "@styles/shared/fx/reward.ui-material.ts",
            "celebrate-scrim": "@styles/shared/fx/reward-scrim.ui-material.ts"
        },
        "effects": EFFECTS.iter().map(|(name, file, _)| {
            ((*name).to_owned(), json!(format!("@styles/shared/fx/{file}.ts")))
        }).collect::<Map<_, _>>(),
        "icons": icons(),
        "iconSet": "@styles/shared/icons/game.ts",
        "sounds": sounds(),
    });
    let mut out = serde_json::to_string_pretty(&pack).unwrap();
    out.push('\n');
    out
}

/// The default pack's effects: the name a class picks one by
/// (`effect-<name>`), its declaration under the shared styles' `fx/`, and
/// what it shows. `og api list --kind vfx` lists them from here.
pub const EFFECTS: &[(&str, &str, &str)] = &[
    (
        "ambience",
        "ambience.particles",
        "slow motes drifting over a screen, looping",
    ),
    (
        "confetti",
        "confetti.particles",
        "a burst of paper confetti that flutters down",
    ),
    (
        "embers",
        "embers.particles",
        "embers rising and dying, looping",
    ),
    (
        "firework",
        "firework.particles",
        "a firework shell bursting into falling sparks",
    ),
    ("sparks", "sparks.particles", "a short spray of sparks"),
    (
        "trail",
        "trail.particles",
        "a ribbon of light left behind a moving node",
    ),
    (
        "celebrate-ring",
        "celebrate-ring.particles",
        "a ring of light opening behind a reward",
    ),
    (
        "celebrate-flash",
        "celebrate-flash.particles",
        "the flash a celebration starts with",
    ),
    (
        "bolt",
        "bolt.vfx",
        "a drawn lightning bolt striking, played once",
    ),
    (
        "explosion",
        "explosion.vfx",
        "a drawn explosion: blast, fireball and smoke, played once",
    ),
    ("fire", "fire.vfx", "a drawn flame burning, looping"),
    (
        "ice",
        "ice.vfx",
        "drawn ice bursting into shards, played once",
    ),
    ("magic", "magic.vfx", "a drawn burst of magic, played once"),
    (
        "poison",
        "poison.vfx",
        "a drawn cloud of poison bubbling up, played once",
    ),
    (
        "shadow",
        "shadow.vfx",
        "drawn shadow tendrils lashing out, played once",
    ),
    (
        "smoke",
        "smoke.vfx",
        "a drawn puff of smoke thinning, played once",
    ),
    (
        "splash",
        "splash.vfx",
        "a drawn splash of water, played once",
    ),
    (
        "flourish-charge",
        "flourish/charge.particles",
        "motes drawn in to a point before a reveal",
    ),
    (
        "flourish-charge-glow",
        "flourish/charge-glow.particles",
        "the glow that swells as a reveal charges",
    ),
    (
        "flourish-coin-glints",
        "flourish/coin-glints.particles",
        "glints off a shower of coins",
    ),
    (
        "flourish-coins",
        "flourish/coins.particles",
        "coins thrown up and falling",
    ),
    (
        "flourish-flash",
        "flourish/flash.particles",
        "the flash of a reveal",
    ),
    (
        "flourish-glints",
        "flourish/glints.particles",
        "star glints around a prize",
    ),
    (
        "flourish-light-column",
        "flourish/light-column.particles",
        "a column of light over a prize",
    ),
    (
        "flourish-motes",
        "flourish/motes.particles",
        "motes floating up round a prize",
    ),
    (
        "flourish-rays",
        "flourish/rays.particles",
        "rays turning behind a prize",
    ),
    (
        "flourish-rise",
        "flourish/rise.particles",
        "streaks rising as a level goes up",
    ),
    (
        "flourish-shards",
        "flourish/shards.particles",
        "shards thrown out as a seal breaks",
    ),
    (
        "flourish-shock-ring",
        "flourish/shock-ring.particles",
        "a shock ring off a reveal",
    ),
    (
        "flourish-twinkle",
        "flourish/twinkle.particles",
        "small twinkles that linger",
    ),
    (
        "flourish-wash",
        "flourish/wash.particles",
        "a wash of light across the screen",
    ),
    ("hit-flash", "hit/flash.particles", "the flash of a blow"),
    ("hit-motes", "hit/motes.particles", "motes of a heal rising"),
    (
        "hit-pop",
        "hit/pop.particles",
        "the drawn pop of a blow, turned at random",
    ),
    ("hit-puff", "hit/puff.particles", "the dust a blow leaves"),
    ("hit-ring", "hit/ring.particles", "a shock ring off a blow"),
    ("hit-shards", "hit/shards.particles", "shards knocked loose"),
    ("hit-slash", "hit/slash.particles", "the cut of a blade"),
    (
        "hit-sparks",
        "hit/sparks.particles",
        "sparks that arc and fall",
    ),
    (
        "hit-streaks",
        "hit/streaks.particles",
        "streaks flying off a blow",
    ),
    (
        "hit-wisps",
        "hit/wisps.particles",
        "wisps curling off a hit",
    ),
    (
        "hit-crit",
        "hit/crit.vfx",
        "a critical hit: the cut, the flash, a shock ring, streaks and falling sparks",
    ),
    (
        "hit-heal",
        "hit/heal.vfx",
        "a heal: wisps that rise and the motes that twinkle round them",
    ),
    (
        "hit-normal",
        "hit/normal.vfx",
        "a hit: the drawn pop of the blow and its streaks",
    ),
    (
        "hit-shield",
        "hit/shield.vfx",
        "a hit a shield takes: the ring it rings with, and shards of it",
    ),
    (
        "hit-weak",
        "hit/weak.vfx",
        "a weak point struck: the pop, shards and the dust they leave",
    ),
];

#[cfg(test)]
mod tests {
    #[cfg(feature = "design-gen")]
    use super::*;

    #[cfg(feature = "design-gen")]
    #[test]
    fn default_pack_json_is_the_generators_output() {
        assert!(
            default_pack_json() == DEFAULT_PACK,
            "crates/og-ui-next/default/pack.json is stale: run crates/og-ui-next/scripts/gen-pack.sh"
        );
    }

    /// A recipe's classes are checked when it cooks; the default pack's are checked here.
    #[test]
    fn every_default_slot_is_made_of_classes() {
        let pack = crate::pack::Pack::new(&[crate::pack::Layer::default_pack()]);
        let (mut classes, ignored) =
            crate::classes::Classes::new(Some(&pack.theme_json())).expect("the default theme");
        assert!(ignored.is_empty(), "the default theme: {ignored:?}");
        classes.set_variants(pack.variants().clone());
        classes.set_effects(&pack, |_| None, |_| None);
        classes.set_images(
            pack.images()
                .iter()
                .map(|(name, image)| (name.clone(), crate::classes::nine_slice(image, 0)))
                .collect(),
        );
        let mut unknown = Vec::new();
        for (key, class) in pack.variants() {
            for u in classes.unknown(class) {
                unknown.push(format!("{key}: `{u}`"));
            }
        }
        assert!(unknown.is_empty(), "not classes: {}", unknown.join("; "));
    }
}
