//! Tailwind class strings to [`Record`]s.
//! NSH's resolver (`nsh-tailwind`) parses a class string into
//! rules once per distinct string and applies them for an element's
//! environment into NSH's `Style`; this module maps that `Style` onto the
//! record the arena lays out and paint draws. There is no cascade: later
//! utilities win, variants after plain utilities.

use crate::motion;
use crate::pack::NineSlice;
use crate::record::{
    GRADIENT_STOPS, Gradient, Record, Rgba, SHADOWS, Shadow, Shape, Slice, Text, TextShadows, Tint,
};
use nsh_tailwind::effects::{Filter, GradientKind, Keyframes};
use nsh_tailwind::geometry::{DefiniteLength, Points, Size};
use nsh_tailwind::style::{Color, Style, StyleValue, SvgPaint, TextAlign, TextTransform};
use nsh_tailwind::tailwind::{self, ClassEnvironment, ClassList, ClassProps, Context, Theme};
use nsh_tailwind::transform::TransformKind;
use og_draw::paint::PaintEffect;
use rune_taffy::CompactStyle;
use rustc_hash::FxHashMap;

pub use nsh_tailwind::tailwind::{deps, is_ultrawide, state};

/// Sentinel sRGB colour used to detect inherited `currentColor` usages
/// resolved by `nsh-tailwind` when an element specifies no `text-*` of its own.
/// Its RGB triplet `(1, 254, 2)` is checked via `c.0 >> 8 == CURRENT_RGB`, while
/// the low alpha byte preserves any `/alpha` modifier (e.g. `border-current/50`).
/// A colour equal to it reads as inherited, so it is a green no palette, shade
/// or mix comes to.
pub(super) const CURRENT_RGB: u32 = 0x01_fe_02;
pub(super) const CURRENT_SENTINEL: Color = Color((CURRENT_RGB << 8) | 0xff);

/// What an element's classes are resolved against.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Env {
    /// The UI's box, CSS px (breakpoints).
    pub window: [f32; 2],
    pub rtl: bool,
    /// The player touches the screen (`pointer-coarse:`).
    pub touch: bool,
    /// The player prefers reduced motion (`motion-reduce:`).
    pub reduce_motion: bool,
    /// The element's [`state`] bits (`hover:`, `active:`, `focus-visible:` …).
    pub states: u16,
}

/// Static metadata extracted once when parsing a Tailwind class string.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClassMeta {
    /// Interaction and accessibility state bits (`hover:`, `active:`, `disabled:`,
    /// `checked:`, `selected:`, etc.) read by this class string, excluding
    /// `STARTING` and `EXIT`.
    pub tracked: u16,
    /// Whether the class string declares any `starting:` rule.
    pub has_starting: bool,
    /// Whether the class string declares any `exit:` rule.
    pub has_exit: bool,
    /// `nsh_tailwind::tailwind::deps` bits read by this class string.
    pub deps: u16,
}

/// Style resolver contract used by [`crate::tree::Tree`].
///
/// Replaces brute-force state probing with a single AST metadata query
/// ([`StyleResolver::class_meta`]) plus a single base [`StyleResolver::resolve`].
pub trait StyleResolver {
    fn resolve(&self, class: &str, style: &str, states: u16, data: &str) -> Record;
    fn class_meta(&self, class: &str) -> ClassMeta;
    fn tone(&self, role: &str) -> Rgba {
        self.resolve(&format!("text-{role}"), "", 0, "").skin.ink
    }
}

/// Bounded LRU capacity for parsed Tailwind class AST entries.
const PARSED_CACHE_CAP: usize = 2048;

/// A theme and the class strings resolved against it, each parsed once and
/// cached in a bounded 2,048-entry LRU.
pub struct Classes {
    core: ClassesCore,
    lists: ParsedCache,
}

struct ClassesCore {
    theme: Theme,
    /// The pack's nine-slice images by name ([`nine_slice`]).
    images: std::collections::BTreeMap<String, Slice>,
    materials: std::collections::BTreeMap<String, Option<og_draw::paint::PaintMaterial>>,
    effects: std::collections::BTreeMap<String, Option<u64>>,
    /// The classes whose picture or effect the game's bundle does not hold
    /// ([`Classes::set_left_out`]).
    left_out: std::collections::BTreeSet<String>,
    /// Why a class it resolved draws nothing ([`Classes::take_missed`]).
    missed: Vec<String>,
    /// Pack-authored custom `@keyframes` names mapped to their table indices.
    keyframes: std::collections::BTreeMap<String, u32>,
    /// A class string it parsed reads the window's exact size.
    sized: bool,
    /// Sorted deduplicated viewport width thresholds parsed from classes.
    widths: Vec<f32>,
    /// Sorted deduplicated container width thresholds parsed from `@...:` queries.
    container_widths: Vec<f32>,
    /// Whether any parsed class depends on `ultrawide:`.
    ultrawide: bool,
    /// The placeholder ink a field without its own takes: the theme's
    /// `fg-subtle`, which the ink solver holds on every ground. `None` until
    /// first read.
    placeholder: Option<Option<Rgba>>,
}

#[derive(Default)]
struct ParsedCache {
    entries: FxHashMap<Box<str>, Parsed>,
    clock: u64,
}

/// Simple [`StyleResolver`] backed by a [`Classes`] instance and a fixed [`Env`].
pub struct ClassesResolver {
    classes: std::cell::RefCell<Classes>,
    env: Env,
}

impl ClassesResolver {
    pub fn new(classes: Classes, env: Env) -> Self {
        Self {
            classes: std::cell::RefCell::new(classes),
            env,
        }
    }
}

impl StyleResolver for ClassesResolver {
    fn resolve(&self, class: &str, style: &str, states: u16, data: &str) -> Record {
        let env = Env { states, ..self.env };
        self.classes
            .borrow_mut()
            .record_data(class, style, &env, data)
    }

    fn class_meta(&self, class: &str) -> ClassMeta {
        self.classes.borrow_mut().class_meta(class)
    }

    fn tone(&self, role: &str) -> Rgba {
        self.classes.borrow().tone(role)
    }
}

fn merge_thresholds(dst: &mut Vec<f32>, add: Vec<f32>) {
    if add.is_empty() {
        return;
    }
    dst.extend(add);
    dst.sort_by(f32::total_cmp);
    dst.dedup();
}

/// A class string parsed into Tailwind classes and pack resource selections.
struct Parsed {
    list: ClassList,
    /// Resource utilities projected to independent z-index lists so NSH
    /// applies its own variant and order rules to each resource kind.
    resources: [(Vec<Box<str>>, Option<ClassList>); 8],
    /// Pack-authored custom `animate-<name>` tracks (supports variants via z-index projection).
    custom_anim: (Vec<Box<str>>, Option<ClassList>),
    /// Pre-scanned `group` / `group/<name>` declarations.
    groups: Vec<String>,
    /// Pre-scanned `@container` / `@container/<name>` declarations.
    containers: Vec<String>,
    /// Pre-computed tracked interaction/presence state bits and deps.
    meta: ClassMeta,
    /// Cascade stagger timing (`stagger-*`).
    stagger: Option<crate::record::Stagger>,
    /// `flip-correct`: counter-scale child against parent FLIP morph.
    flip_correct: bool,
    /// Interactive pointer 3D tilt max degrees (`tilt*`).
    tilt: f32,
    /// Interactive pointer magnetic pull max CSS px (`magnet*`).
    magnet: f32,
    /// `animate-alternate`: ping-pong keyframe direction on odd iterations.
    animate_alternate: bool,
    /// It has `transition-count`.
    count: bool,
    /// Its last `glide-<name>`.
    glide: Option<Box<str>>,
    /// `text-fit` / `text-fit-<px>`: minimum font size (CSS px) for shrink-to-fit.
    text_fit: Option<f32>,
    /// `rotate-edge`: rotate toward the enclosing edge-clamped anchor's bearing.
    edge_rotate: bool,
    /// `decoration-skip-ink-auto` (`Some(true)`) / `decoration-skip-ink-none` (`Some(false)`).
    skip_ink: Option<bool>,
    /// Secondary outer text stroke width (`text-stroke-outer-<width>`), variant-aware.
    outer_stroke_w: (Vec<f32>, Option<ClassList>),
    /// Secondary outer text stroke colour (`text-stroke-outer-<color>`), variant-aware.
    outer_stroke_c: (Vec<(Rgba, bool)>, Option<ClassList>),
    /// Monotonic LRU access stamp.
    last_used: u64,
}

/// Scans colon-separated Tailwind variant prefixes on a single token to capture
/// state bits that `nsh-tailwind`'s `ClassList::tracked_states()` excludes
/// (`DISABLED`, the 7 accessibility bits, and explicit `starting:`/`exit:`).
fn scan_variant_states(variants: &str) -> (u16, bool, bool) {
    let mut bits = 0u16;
    let mut has_starting = false;
    let mut has_exit = false;
    if variants.is_empty() {
        return (0, false, false);
    }
    for v in variants.split(':') {
        let base = v.strip_prefix("not-").unwrap_or(v);
        match base {
            "disabled" | "enabled" => bits |= state::DISABLED,
            "hover" => bits |= state::HOVERED | state::DISABLED,
            "active" => bits |= state::PRESSED | state::DISABLED,
            "focus" => bits |= state::FOCUSED | state::DISABLED,
            "focus-within" => bits |= state::FOCUS_WITHIN | state::DISABLED,
            "focus-visible" => bits |= state::FOCUS_VISIBLE | state::DISABLED,
            "selected" | "aria-selected" => bits |= state::SELECTED,
            "checked" | "aria-checked" => bits |= state::CHECKED,
            "indeterminate" => bits |= state::INDETERMINATE,
            "aria-expanded" => bits |= state::EXPANDED,
            "aria-pressed" => bits |= state::ARIA_PRESSED,
            "aria-busy" => bits |= state::BUSY,
            "invalid" | "aria-invalid" => bits |= state::INVALID,
            "starting" => has_starting = true,
            "exit" => has_exit = true,
            _ => {}
        }
    }
    (bits, has_starting, has_exit)
}

/// Default minimum font size (CSS px) for `text-fit` auto-shrink.
const TEXT_FIT_FLOOR: f32 = 9.0;

/// Parses `text-fit`, `text-fit-<N>`, or `text-fit-[<N>px]` into its floor (CSS px).
fn text_fit(class: &str) -> Option<f32> {
    if class == "text-fit" {
        return Some(TEXT_FIT_FLOOR);
    }
    let rest = class.strip_prefix("text-fit-")?;
    let inner = rest
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(rest);
    let num = inner.strip_suffix("px").unwrap_or(inner);
    let px = num
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)?;
    Some(px.max(6.0))
}

/// `stagger-<step>` or `stagger-<step>/<cap>` in ms (`stagger-40/400`):
/// the step between the children entering together and the most it
/// spreads them over, in seconds (no cap: ten steps).
fn stagger(class: &str) -> Option<[f32; 2]> {
    let v = class.strip_prefix("stagger-")?;
    let (step, cap) = v.split_once('/').unwrap_or((v, ""));
    let step = step
        .parse::<f32>()
        .ok()
        .filter(|s| s.is_finite() && *s >= 0.0)?;
    let cap = match cap {
        "" => step * 10.0,
        c => c
            .parse::<f32>()
            .ok()
            .filter(|c| c.is_finite() && *c >= 0.0)?,
    };
    Some([step / 1000.0, cap / 1000.0])
}

/// Parses `stagger-from-{start,end,center,edges,random}`.
fn stagger_from(class: &str) -> Option<crate::record::StaggerFrom> {
    use crate::record::StaggerFrom;
    Some(match class.strip_prefix("stagger-from-")? {
        "start" => StaggerFrom::Start,
        "end" => StaggerFrom::End,
        "center" => StaggerFrom::Center,
        "edges" => StaggerFrom::Edges,
        "random" => StaggerFrom::Random,
        _ => return None,
    })
}

/// Parses `stagger-grid-<1..=64>` column count.
fn stagger_grid(class: &str) -> Option<u16> {
    let n = class.strip_prefix("stagger-grid-")?.parse::<u16>().ok()?;
    (1..=64).contains(&n).then_some(n)
}

/// Parses `stagger-ease-{linear,in,out,in-out}`.
fn stagger_ease(class: &str) -> Option<og_core::ease::Ease> {
    use og_core::ease::Ease;
    Some(match class.strip_prefix("stagger-ease-")? {
        "linear" => Ease::Linear,
        "in" => Ease::QuadIn,
        "out" => Ease::QuadOut,
        "in-out" => Ease::QuadInOut,
        _ => return None,
    })
}

/// Parses `tilt`, `tilt-sm|md|lg|none`, or `tilt-[<deg>]` (clamped `0..=45`).
fn parse_tilt(class: &str) -> Option<f32> {
    match class {
        "tilt" | "tilt-md" => return Some(12.0),
        "tilt-sm" => return Some(6.0),
        "tilt-lg" => return Some(18.0),
        "tilt-none" => return Some(0.0),
        _ => {}
    }
    let rest = class.strip_prefix("tilt-[")?.strip_suffix(']')?;
    let num = rest.strip_suffix("deg").unwrap_or(rest);
    let deg = num
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)?;
    Some(deg.min(45.0))
}

/// Parses `magnet`, `magnet-sm|md|lg|none`, or `magnet-[<px>]` (clamped `0..=48`).
fn parse_magnet(class: &str) -> Option<f32> {
    match class {
        "magnet" | "magnet-md" => return Some(8.0),
        "magnet-sm" => return Some(4.0),
        "magnet-lg" => return Some(14.0),
        "magnet-none" => return Some(0.0),
        _ => {}
    }
    let rest = class.strip_prefix("magnet-[")?.strip_suffix(']')?;
    let num = rest.strip_suffix("px").unwrap_or(rest);
    let px = num
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)?;
    Some(px.min(48.0))
}

/// Parses `text-stroke-outer-<width>` (e.g. `0`, `0.5`, `1`, `2`, `3`, `4`, `6`, `8`, `[3px]`).
fn parse_outer_stroke_width(val: &str) -> Option<f32> {
    if let Some(inner) = val.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let num = inner.strip_suffix("px").unwrap_or(inner);
        return num
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0);
    }
    val.parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
}

/// Parses `text-stroke-outer-<color>[/<alpha>]` into `(linear_rgba, is_current)`.
fn parse_outer_stroke_color(theme: &Theme, val: &str) -> Option<(Rgba, bool)> {
    let (base, alpha) = match val.split_once('/') {
        Some((b, pct)) => {
            let p = pct
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && (0.0..=100.0).contains(v))?;
            (b, p / 100.0)
        }
        None => (val, 1.0),
    };
    if base == "transparent" {
        return Some(([0.0; 4], false));
    }
    if base == "current" {
        return Some(([1.0, 1.0, 1.0, alpha], true));
    }
    let col = if let Some(inner) = base.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        Color::parse(&inner.replace('_', " "))?
    } else {
        theme.color(base)?
    };
    let mut lin = record::linear(col);
    lin[3] *= alpha;
    Some((lin, false))
}

/// The utilities resolved by name after NSH picks one under its variants:
/// a pack image, material or effect, an orbit, a polygonal clip shape, a
/// pack texture alpha mask, HDR emissive bloom gain (`glow-*`), or a layered
/// surface texture (`bg-tex-*`).
const RESOURCES: [&str; 8] = [
    "nine-",
    "material-",
    "effect-",
    "orbit-",
    "clip-",
    "mask-nine-",
    "glow-",
    "bg-tex-",
];

/// Parses `bg-tex-<name>` or `bg-tex-<name>/<0..100>` into `(image_name, opacity)`.
fn parse_bg_tex(raw: &str) -> Option<(&str, f32)> {
    let (name, opacity) = match raw.split_once('/') {
        Some((n, pct)) => {
            let v = pct.parse::<f32>().ok()?;
            if !v.is_finite() || !(0.0..=100.0).contains(&v) {
                return None;
            }
            (n, v / 100.0)
        }
        None => (raw, 1.0),
    };
    (!name.is_empty()).then_some((name, opacity))
}

/// Parses `glow-sm`, `glow-md` (and bare `glow`), `glow-lg`, `glow-xl`, or
/// `glow-[<N>]` into an HDR emissive bloom multiplier (`0.0..=GLOW_MAX`).
fn glow_value(name: &str) -> Option<f32> {
    Some(match name {
        "sm" => 0.45,
        "md" => 0.85,
        "lg" => 1.35,
        "xl" => 2.0,
        "2xl" => 2.8,
        _ => {
            let inner = name.strip_prefix('[')?.strip_suffix(']')?;
            let v = inner.trim().parse::<f32>().ok()?;
            if !v.is_finite() || v < 0.0 {
                return None;
            }
            v.clamp(0.0, og_draw::paint::GLOW_MAX)
        }
    })
}

/// Built-in GPU UI material utility (`material-shine`, `material-hologram`,
/// `material-dissolve-[0.35,0.1,16]`, etc.) matching `ui_builtin.wgsl`.
fn builtin_material(name: &str) -> Option<og_draw::paint::PaintMaterial> {
    use og_draw::paint::PaintMaterial;
    use og_draw::ui::UiBuiltin as B;
    let (kind, bracket) = match name.split_once("-[") {
        Some((k, rest)) => (k, Some(rest.strip_suffix(']')?)),
        None => (name, None),
    };
    let (builtin, mut params) = match kind {
        "dissolve" => (
            B::Dissolve,
            [
                [0.5, 0.08, 12.0, 0.0],
                [1.0, 0.45, 0.08, 1.0],
                [0.0; 4],
                [0.0; 4],
            ],
        ),
        "shine" => (
            B::Shine,
            [
                [-0.45, 0.16, 0.55, 0.75],
                [1.0, 0.96, 0.88, 1.0],
                [0.0; 4],
                [0.0; 4],
            ],
        ),
        "hologram" => (
            B::Hologram,
            [
                [4.0, 0.08, 1.5, 0.22],
                [0.25, 0.9, 1.0, 0.55],
                [0.0; 4],
                [0.0; 4],
            ],
        ),
        "glitch" => (
            B::Glitch,
            [[0.18, 6.0, 5.0, 8.0], [0.0; 4], [0.0; 4], [0.0; 4]],
        ),
        "ripple" => (
            B::Ripple,
            [
                [2.5, 28.0, 90.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [0.0; 4],
                [0.0; 4],
            ],
        ),
        "pixelate" => (
            B::Pixelate,
            [[4.0, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]],
        ),
        "color-adjust" => (
            B::ColorAdjust,
            [[0.0, 1.0, 1.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]],
        ),
        "outline" => (
            B::Outline,
            [
                [2.0, 0.0, 0.0, 0.0],
                [1.0, 1.0, 1.0, 1.0],
                [0.0; 4],
                [0.0; 4],
            ],
        ),
        _ => return None,
    };
    if let Some(args) = bracket {
        if args.is_empty() {
            return None;
        }
        for (count, part) in args.split(',').enumerate() {
            let v = part.trim().parse::<f32>().ok().filter(|v| v.is_finite())?;
            if count >= 8 {
                return None;
            }
            params[count / 4][count % 4] = v;
        }
    }
    Some(PaintMaterial::builtin(builtin, params))
}

/// Analytic polygonal clip/shape utility (`clip-hex`, `clip-hex-flat`,
/// `clip-octagon`, `clip-diamond`, `clip-slant`, `clip-slant-left`) packed as
/// [`og_draw::paint::corner_pack`].
fn clip_shape(name: &str) -> Option<u8> {
    use og_draw::paint::{CornerShape, corner_pack};
    Some(match name {
        "hex" => corner_pack(CornerShape::Hex, 0),
        "hex-flat" => corner_pack(CornerShape::Hex, 1),
        "octagon" => corner_pack(CornerShape::Octagon, 0),
        "diamond" => corner_pack(CornerShape::Diamond, 0),
        "slant" => corner_pack(CornerShape::Slant, 0),
        "slant-left" => corner_pack(CornerShape::Slant, 1),
        _ => return None,
    })
}

/// `orbit-[<from>,<step>]` (`orbit-[195,-46]`): its children sit on a
/// circle round its centre, the first at `from` degrees (0 to the right,
/// 90 up), each next `step` further, each its `gap-*` clear of its edge
/// ([`crate::record::Record::orbit`]).
fn orbit(name: &str) -> Option<[f32; 2]> {
    let mut it = name
        .strip_prefix('[')?
        .strip_suffix(']')?
        .split(',')
        .map(|v| v.trim().parse::<f32>().ok().filter(|v| v.is_finite()));
    let o = [it.next()??, it.next()??];
    it.next().is_none().then_some(o)
}

/// A pack image (`Pack::images`) as the box image it draws, its texture
/// the slot its `src` loaded into (0: none yet). A tinted one is a shape
/// the box's fill colours.
pub fn nine_slice(image: &NineSlice, texture: u32) -> Slice {
    Slice {
        texture,
        slice: image.slice,
        width: image.width.unwrap_or([0.0; 4]),
        fill: image.fill,
        tile: image.tile,
        tint: if image.tint { Tint::Fill } else { Tint::Own },
        size: image.size.map_or([0.0; 2], |[w, h]| [w as f32, h as f32]),
        mode: image.mode,
        layer: image.layer,
        content_inset: image.content_inset,
        fill_inset: image.fill_inset,
        center_width: image.center_width.unwrap_or(0.0),
        ..Slice::default()
    }
}

fn default_nsh_theme() -> &'static Theme {
    static THEME: std::sync::OnceLock<Theme> = std::sync::OnceLock::new();
    THEME.get_or_init(|| {
        let json =
            serde_json::Value::Object(crate::pack::PackBlob::default_cached().theme.to_map())
                .to_string();
        Theme::from_json_lenient(&json)
            .map(|(t, _)| t)
            .unwrap_or_default()
    })
}

impl Classes {
    /// Tailwind's default theme extended by `theme_json` (NSH's
    /// `Theme::from_json` keys). Answers the theme and the entries it left
    /// out.
    pub fn new(theme_json: Option<&str>) -> Result<(Classes, Vec<String>), String> {
        let (theme, ignored) = match theme_json {
            Some(json) => Theme::from_json_lenient(json).map_err(|e| e.0)?,
            None => (Theme::default(), Vec::new()),
        };
        Ok((Self::from_nsh_theme(theme), ignored))
    }

    /// Constructs [`Classes`] from a pre-compiled [`crate::pack::CompiledTheme`].
    /// When `compiled` matches the embedded default pack theme, reuses the
    /// process-cached `Theme` with zero JSON parsing.
    pub fn from_compiled(compiled: &crate::pack::CompiledTheme) -> Classes {
        let theme = if compiled == &crate::pack::PackBlob::default_cached().theme {
            default_nsh_theme().clone()
        } else {
            let json = serde_json::Value::Object(compiled.to_map()).to_string();
            Theme::from_json_lenient(&json)
                .map(|(t, _)| t)
                .unwrap_or_default()
        };
        Self::from_nsh_theme(theme)
    }

    fn from_nsh_theme(theme: Theme) -> Classes {
        Classes {
            core: ClassesCore {
                theme,
                images: Default::default(),
                materials: Default::default(),
                effects: Default::default(),
                left_out: Default::default(),
                missed: Vec::new(),
                keyframes: Default::default(),
                sized: false,
                widths: Vec::new(),
                container_widths: Vec::new(),
                ultrawide: false,
                placeholder: None,
            },
            lists: ParsedCache::default(),
        }
    }

    /// The pack's nine-slice images by name ([`nine_slice`]): a
    /// `nine-<name>` class draws its image as the box's, under any variant
    /// (the variant is not read); the last one named wins.
    pub fn set_images(&mut self, images: std::collections::BTreeMap<String, Slice>) {
        self.core.images = images;
    }

    /// Pack resources, including declared but unloaded ones
    /// when checking classes without a renderer. Explicit node props win;
    /// `*-none` removes a class resource.
    pub fn set_effects(
        &mut self,
        pack: &crate::pack::Pack,
        material: impl Fn(&str) -> Option<og_draw::paint::PaintMaterial>,
        effect: impl Fn(&str) -> Option<u64>,
    ) {
        self.core.materials = pack
            .materials
            .iter()
            .map(|(name, src)| (name.clone(), material(src)))
            .collect();
        self.core.effects = pack
            .effects
            .iter()
            .map(|(name, src)| (name.clone(), effect(src)))
            .collect();
    }

    /// Which of the pack's images, materials and effects, by `src`, the
    /// game's bundle does not hold: the cook keeps those the code names.
    pub fn set_left_out(
        &mut self,
        pack: &crate::pack::Pack,
        left_out: &std::collections::BTreeSet<String>,
    ) {
        let images = pack.images().iter().map(|(n, i)| ("nine-", n, &i.src));
        let materials = pack.materials.iter().map(|(n, s)| ("material-", n, s));
        let effects = pack.effects.iter().map(|(n, s)| ("effect-", n, s));
        self.core.left_out = images
            .chain(materials)
            .chain(effects)
            .filter(|(_, _, src)| left_out.contains(*src))
            .map(|(prefix, name, _)| format!("{prefix}{name}"))
            .collect();
    }

    /// Why the classes resolved since the last call draw nothing: an effect,
    /// a material or an image that is not in the bundle or is none.
    pub fn take_missed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.core.missed)
    }

    /// Registers pack-authored custom `@keyframes` names (mapping name -> table index)
    /// so `animate-<name>` resolves to `Keyframes::Custom(index)`.
    pub fn set_keyframes(&mut self, keyframes: std::collections::BTreeMap<String, u32>) {
        self.core.keyframes = keyframes;
        self.lists.entries.clear();
    }

    /// Resolves a theme color role (`"fg"`, `"accent"`, etc.) directly from the
    /// theme table in O(1) without running a Tailwind resolve pass.
    pub fn tone(&self, role: &str) -> Rgba {
        self.core
            .theme
            .color(role)
            .map(record::linear)
            .unwrap_or([0.0; 4])
    }

    /// Static interaction/presence metadata for `classes`, computed once on AST
    /// parse (1× solve, zero brute-force probes).
    pub fn class_meta(&mut self, classes: &str) -> ClassMeta {
        self.lists.get_or_insert(classes, &mut self.core).meta
    }
}

impl ClassesCore {
    fn parse_entry(&mut self, classes: &str, stamp: u64) -> Parsed {
        let mut rest = String::new();
        let mut resources: [(Vec<Box<str>>, String); 8] = Default::default();
        let mut custom_anim_names: Vec<Box<str>> = Vec::new();
        let mut custom_anim_stand = String::new();
        let mut outer_stroke_w_vals: Vec<f32> = Vec::new();
        let mut outer_stroke_w_stand = String::new();
        let mut outer_stroke_c_vals: Vec<(Rgba, bool)> = Vec::new();
        let mut outer_stroke_c_stand = String::new();
        let mut skip_ink: Option<bool> = None;
        let mut groups = Vec::new();
        let mut containers = Vec::new();
        let mut stag: Option<crate::record::Stagger> = None;
        let mut count = false;
        let mut flip_correct = false;
        let mut tilt = 0.0f32;
        let mut magnet = 0.0f32;
        let mut animate_alternate = false;
        let mut glide = None;
        let mut fit = None;
        let mut edge_rotate = false;
        let mut scanned_states = 0u16;
        let mut scanned_starting = false;
        let mut scanned_exit = false;
        for class in classes.split_ascii_whitespace() {
            match class {
                "group" => groups.push(String::new()),
                "@container" => containers.push(String::new()),
                c if c.starts_with("group/") => groups.push(c[6..].into()),
                c if c.starts_with("@container/") => containers.push(c[11..].into()),
                _ => {}
            }
            let (variants, utility) = class.rsplit_once(':').unwrap_or(("", class));
            let (st_bits, has_st, has_ex) = scan_variant_states(variants);
            scanned_states |= st_bits;
            scanned_starting |= has_st;
            scanned_exit |= has_ex;
            match utility {
                // A number in its text rolls to a new one on its
                // transition's curve (the tree's counts).
                "transition-count" => {
                    count = true;
                    continue;
                }
                // A selection's indicator slides from the one it
                // replaces (the tree's glides).
                c if c.starts_with("glide-") && c.len() > 6 => {
                    glide = Some(Box::from(&c[6..]));
                    continue;
                }
                c if stagger(c).is_some() => {
                    let [step, cap] = stagger(c).unwrap();
                    let s = stag.get_or_insert_with(crate::record::Stagger::default);
                    s.step = step;
                    s.cap = cap;
                    continue;
                }
                c if stagger_from(c).is_some() => {
                    let s = stag.get_or_insert_with(crate::record::Stagger::default);
                    s.from = stagger_from(c).unwrap();
                    continue;
                }
                c if stagger_grid(c).is_some() => {
                    let s = stag.get_or_insert_with(crate::record::Stagger::default);
                    s.cols = stagger_grid(c).unwrap();
                    continue;
                }
                c if stagger_ease(c).is_some() => {
                    let s = stag.get_or_insert_with(crate::record::Stagger::default);
                    s.ease = stagger_ease(c).unwrap();
                    continue;
                }
                "flip-correct" => {
                    flip_correct = true;
                    continue;
                }
                c if parse_tilt(c).is_some() => {
                    tilt = parse_tilt(c).unwrap();
                    continue;
                }
                c if parse_magnet(c).is_some() => {
                    magnet = parse_magnet(c).unwrap();
                    continue;
                }
                "animate-alternate" => {
                    animate_alternate = true;
                    continue;
                }
                c if text_fit(c).is_some() => {
                    fit = text_fit(c);
                    continue;
                }
                "rotate-edge" => {
                    edge_rotate = true;
                    continue;
                }
                "decoration-skip-ink-auto" => {
                    skip_ink = Some(true);
                    continue;
                }
                "decoration-skip-ink-none" => {
                    skip_ink = Some(false);
                    continue;
                }
                _ => {}
            }
            if let Some(val) = utility.strip_prefix("text-stroke-outer-") {
                if let Some(w) = parse_outer_stroke_width(val) {
                    outer_stroke_w_vals.push(w);
                    if !variants.is_empty() {
                        outer_stroke_w_stand.push_str(variants);
                        outer_stroke_w_stand.push(':');
                    }
                    outer_stroke_w_stand.push_str(&format!("z-[{}] ", outer_stroke_w_vals.len()));
                    continue;
                } else if let Some(col) = parse_outer_stroke_color(&self.theme, val) {
                    outer_stroke_c_vals.push(col);
                    if !variants.is_empty() {
                        outer_stroke_c_stand.push_str(variants);
                        outer_stroke_c_stand.push(':');
                    }
                    outer_stroke_c_stand.push_str(&format!("z-[{}] ", outer_stroke_c_vals.len()));
                    continue;
                }
            }
            if let Some(kf_name) = utility.strip_prefix("animate-")
                && self.keyframes.contains_key(kf_name)
            {
                custom_anim_names.push(Box::from(kf_name));
                if !variants.is_empty() {
                    custom_anim_stand.push_str(variants);
                    custom_anim_stand.push(':');
                }
                custom_anim_stand.push_str(&format!("z-[{}] ", custom_anim_names.len()));
                continue;
            }
            let utility = if utility == "glow" {
                "glow-md"
            } else {
                utility
            };
            let Some((kind, name)) = RESOURCES
                .iter()
                .enumerate()
                .find_map(|(i, prefix)| utility.strip_prefix(prefix).map(|n| (i, n)))
            else {
                // A later `corner-*` clears any earlier `clip-*` in exact rule order.
                if utility.starts_with("corner-") && !resources[4].0.is_empty() {
                    let (names, stand) = &mut resources[4];
                    names.push(Box::from("none"));
                    if !variants.is_empty() {
                        stand.push_str(variants);
                        stand.push(':');
                    }
                    stand.push_str(&format!("z-[{}] ", names.len()));
                }
                rest.push_str(class);
                rest.push(' ');
                continue;
            };
            let (names, stand) = &mut resources[kind];
            names.push(Box::from(name));
            if !variants.is_empty() {
                stand.push_str(variants);
                stand.push(':');
            }
            stand.push_str(&format!("z-[{}] ", names.len()));
        }
        let list = tailwind::parse(&self.theme, &rest);
        let mut deps = list.deps();
        self.sized |= deps & tailwind::deps::SIZE != 0;
        merge_thresholds(&mut self.widths, list.width_breakpoints());
        merge_thresholds(&mut self.container_widths, list.container_breakpoints());
        self.ultrawide |= list.uses_ultrawide();
        let mut raw_tracked = list.tracked_states();
        let resources = resources.map(|(names, stand)| {
            let list = (!names.is_empty()).then(|| tailwind::parse(&self.theme, &stand));
            if let Some(l) = &list {
                let ld = l.deps();
                deps |= ld;
                raw_tracked |= l.tracked_states();
                self.sized |= ld & tailwind::deps::SIZE != 0;
                merge_thresholds(&mut self.widths, l.width_breakpoints());
                merge_thresholds(&mut self.container_widths, l.container_breakpoints());
                self.ultrawide |= l.uses_ultrawide();
            }
            (names, list)
        });
        let custom_anim_list = (!custom_anim_names.is_empty())
            .then(|| tailwind::parse(&self.theme, &custom_anim_stand));
        let outer_stroke_w_list = (!outer_stroke_w_vals.is_empty())
            .then(|| tailwind::parse(&self.theme, &outer_stroke_w_stand));
        let outer_stroke_c_list = (!outer_stroke_c_vals.is_empty())
            .then(|| tailwind::parse(&self.theme, &outer_stroke_c_stand));
        for l in [
            &custom_anim_list,
            &outer_stroke_w_list,
            &outer_stroke_c_list,
        ]
        .into_iter()
        .flatten()
        {
            let ld = l.deps();
            deps |= ld;
            raw_tracked |= l.tracked_states();
            self.sized |= ld & tailwind::deps::SIZE != 0;
            merge_thresholds(&mut self.widths, l.width_breakpoints());
            merge_thresholds(&mut self.container_widths, l.container_breakpoints());
            self.ultrawide |= l.uses_ultrawide();
        }
        const INTERACTIVE_MASK: u16 = state::PRESSED
            | state::HOVERED
            | state::FOCUSED
            | state::FOCUS_WITHIN
            | state::FOCUS_VISIBLE;
        if (raw_tracked & INTERACTIVE_MASK) != 0 {
            scanned_states |= state::DISABLED;
        }
        let has_starting = scanned_starting || (raw_tracked & state::STARTING) != 0;
        let has_exit = scanned_exit || (raw_tracked & state::EXIT) != 0;
        let tracked = (raw_tracked | scanned_states) & !(state::STARTING | state::EXIT);
        let meta = ClassMeta {
            tracked,
            has_starting,
            has_exit,
            deps,
        };
        Parsed {
            list,
            resources,
            custom_anim: (custom_anim_names, custom_anim_list),
            groups,
            containers,
            meta,
            stagger: stag,
            flip_correct,
            tilt,
            magnet,
            animate_alternate,
            count,
            glide,
            text_fit: fit,
            edge_rotate,
            skip_ink,
            outer_stroke_w: (outer_stroke_w_vals, outer_stroke_w_list),
            outer_stroke_c: (outer_stroke_c_vals, outer_stroke_c_list),
            last_used: stamp,
        }
    }
}

impl ParsedCache {
    fn get_or_insert(&mut self, classes: &str, core: &mut ClassesCore) -> &Parsed {
        self.clock = self.clock.wrapping_add(1);
        let stamp = self.clock;
        if let Some(entry) = self.entries.get_mut(classes) {
            entry.last_used = stamp;
            return &self.entries[classes];
        }
        if self.entries.len() >= PARSED_CACHE_CAP
            && let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
        {
            self.entries.remove(&oldest_key);
        }
        let entry = core.parse_entry(classes, stamp);
        self.entries.insert(classes.into(), entry);
        &self.entries[classes]
    }
}

impl Classes {
    /// Whether a class string it resolved reads the window's exact size
    /// (`w-screen`, `h-[16vh]`): its records change with every resize, not
    /// only at a breakpoint.
    pub fn sized(&self) -> bool {
        self.core.sized
    }

    /// Viewport width thresholds (`min-[...]:`, `max-[...]:`, `sm:` ...) parsed so far.
    pub fn widths(&self) -> &[f32] {
        &self.core.widths
    }

    /// Container width thresholds (`@sm:`, `@[400px]:` ...) parsed so far.
    pub fn container_widths(&self) -> &[f32] {
        &self.core.container_widths
    }

    /// Whether any parsed class reads `ultrawide:`.
    pub fn uses_ultrawide(&self) -> bool {
        self.core.ultrawide
    }

    /// Unknown utilities and resource names not declared in the pack.
    pub fn unknown(&mut self, classes: &str) -> Vec<String> {
        let p = self.lists.get_or_insert(classes, &mut self.core);
        let mut out: Vec<String> = p.list.unknown().iter().map(|c| c.to_string()).collect();
        for (i, prefix) in RESOURCES.iter().enumerate() {
            for name in &p.resources[i].0 {
                let known = match i {
                    0 => self.core.images.contains_key(&**name),
                    1 => {
                        self.core.materials.contains_key(&**name)
                            || builtin_material(name).is_some()
                    }
                    2 => self.core.effects.contains_key(&**name),
                    3 => orbit(name).is_some(),
                    4 => clip_shape(name).is_some(),
                    5 => self.core.images.contains_key(&**name),
                    6 => glow_value(name).is_some(),
                    _ => parse_bg_tex(name)
                        .is_some_and(|(img, _)| self.core.images.contains_key(img)),
                };
                if &**name != "none" && !known {
                    out.push(format!("{prefix}{name}"));
                }
            }
        }
        out
    }

    /// The classes that paint: colours, borders, radii, shadows and finishes,
    /// which a game writes in its skin.
    pub fn paints(&mut self, classes: &str) -> Vec<String> {
        const PAINT: [&str; 25] = [
            "bg",
            "from",
            "via",
            "to",
            "border",
            "divide",
            "rounded",
            "shadow",
            "inset-shadow",
            "drop-shadow",
            "text-shadow",
            "text-stroke",
            "ring",
            "inset-ring",
            "outline",
            "backdrop",
            "decoration",
            "fill",
            "stroke",
            "caret",
            "accent",
            "surface",
            "corner",
            "glow",
            "nine",
        ];
        let named = |utility: &str, name: &str| {
            utility
                .strip_prefix(name)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        };
        classes
            .split_whitespace()
            .filter(|class| {
                // A variant ends at a colon outside its brackets.
                let mut depth = 0;
                let mut cut = 0;
                for (i, c) in class.char_indices() {
                    match c {
                        '[' | '(' => depth += 1,
                        ']' | ')' => depth -= 1,
                        ':' if depth == 0 => cut = i + 1,
                        _ => {}
                    }
                }
                let utility = class[cut..].trim_start_matches(['-', '!']);
                // `text-` takes a size or a colour, and so does no other.
                PAINT.iter().any(|name| named(utility, name))
                    || utility
                        .strip_prefix("text-")
                        .is_some_and(|ink| self.unknown(&format!("caret-{ink}")).is_empty())
            })
            .map(str::to_owned)
            .collect()
    }

    /// The state bits `classes` reads (`hover:` …): an element whose
    /// classes read none keeps one record.
    pub fn tracked(&mut self, classes: &str) -> u16 {
        self.class_meta(classes).tracked
    }

    /// The record `classes` give an element in `env`.
    pub fn record(&mut self, classes: &str, env: &Env) -> Record {
        self.record_styled(classes, "", env)
    }

    /// The record `classes` and the inline declarations `style` give an
    /// element in `env`: `style` is CSS text as the renderer's `setStyle`
    /// sends it (`width: 40%; opacity: 0.5`), applied over the classes
    /// through NSH's own declarations, so it takes what a style prop
    /// takes. A declaration NSH does not know is skipped.
    pub fn record_styled(&mut self, classes: &str, style: &str, env: &Env) -> Record {
        self.record_data(classes, style, env, "")
    }

    /// [`Classes::record_styled`] for an element with `data-*` attributes,
    /// ancestor groups, and ancestor `@container` widths: `data` encodes them
    /// separated by spaces (`name`, `group/name`, `group/@states`,
    /// `container/#width`).
    pub fn record_data(&mut self, classes: &str, style: &str, env: &Env, data: &str) -> Record {
        let placeholder = self.ensure_placeholder(env);
        let has = |group: Option<&str>, name: &str| {
            data.split(' ').any(|t| match group {
                None => t == name,
                Some(g) => t.strip_prefix(g).and_then(|r| r.strip_prefix('/')) == Some(name),
            })
        };
        let container = |name: &str| {
            data.split(' ').find_map(|t| {
                t.strip_prefix(name)?
                    .strip_prefix("/#")?
                    .parse::<f32>()
                    .ok()
            })
        };
        let parsed = self.lists.get_or_insert(classes, &mut self.core);
        let core = &self.core;
        let cx = Context {
            env: ClassEnvironment {
                pointer: if env.touch {
                    tailwind::Pointer::Coarse
                } else {
                    tailwind::Pointer::Fine
                },
                reduce_motion: env.reduce_motion,
                ..ClassEnvironment::default()
            },
            window: Size::new(Points(env.window[0]), Points(env.window[1])),
            rtl: env.rtl,
            states: env.states,
            position: 0,
            // A group's states, as `tree::ops` writes them in the
            // data: `name/@bits` (`/@bits` for an unnamed group).
            group: &|name| {
                data.split(' ')
                    .find_map(|t| t.strip_prefix(name)?.strip_prefix("/@")?.parse().ok())
                    .unwrap_or(0)
            },
        };
        // CSS's initial flex values under the classes: an item is `flex: 0
        // 1 auto` with the automatic minimum, so it shrinks with its
        // siblings but not below its content (NSH's defaults are React
        // Native's: no shrink, minimum 0).
        let mut out = Style::default();
        out.layout.flex_shrink = 1.0;
        out.layout.min_size = taffy::Size::auto();
        let mut props = ClassProps::default();
        parsed.list.apply_data_responsive(
            &cx,
            &has,
            &container,
            &core.theme,
            Some(CURRENT_SENTINEL),
            &mut out,
            &mut props,
            |out| {
                for (name, value) in declarations(style) {
                    let value = core.theme.rem_lengths(value);
                    let value = match value.parse::<f32>() {
                        Ok(n) => StyleValue::Number(n),
                        Err(_) => StyleValue::Str(&value),
                    };
                    let _ = out.set(&camel(name), value);
                }
            },
        );
        // What the classes set of the node's own props (`line-clamp-*`,
        // `pointer-events-*`, `text-ellipsis`) NSH keeps in the style.
        let mut own = ClassProps::default();
        out.node_props(&mut own);
        props.number_of_lines = own.number_of_lines.or(props.number_of_lines);
        props.ellipsize = own.ellipsize.or(props.ellipsize);
        props.selectable = own.selectable.or(props.selectable);
        props.pointer_events = own.pointer_events.or(props.pointer_events);
        // NSH maps start/end to physical sides once. Taffy needs the same
        // direction for flow and alignment, not a reversed flex-direction.
        let logical = out.logical;
        nsh_tailwind::style::apply_direction(&mut out.layout, &mut out.view, &logical, env.rtl);
        let mut record = record_of(&out, &props, &core.theme);
        record.groups = parsed.groups.clone();
        record.containers = parsed.containers.clone();
        // `space-x-*` ends each child but the last with a margin, the
        // start one with `space-x-reverse`: physical sides by direction.
        if let Some(space) = &props.space {
            let margin = |key, v: &Option<nsh_tailwind::style::PropertyValue>| {
                let mut s = Style::default();
                s.apply_value(key, v.as_ref()?).ok()?;
                Some(s.layout.margin)
            };
            use nsh_tailwind::style::StyleKey as K;
            let left = space.reverse_x != env.rtl;
            record.space.x = margin(K::MarginRight, &space.x).map(|m| (m.right, left));
            record.space.y = margin(K::MarginBottom, &space.y).map(|m| (m.bottom, space.reverse_y));
        }
        record.stagger = parsed.stagger;
        record.flip_correct = parsed.flip_correct;
        record.tilt = parsed.tilt;
        record.magnet = parsed.magnet;
        if parsed.animate_alternate
            && let Some(lp) = &mut record.motion.animate
        {
            lp.alternate = true;
        }
        if let (names, Some(list)) = &parsed.custom_anim {
            let mut stand = Style::default();
            list.apply_data_responsive(
                &cx,
                &has,
                &container,
                &core.theme,
                None,
                &mut stand,
                &mut ClassProps::default(),
                |_| {},
            );
            if let Some(name) = stand
                .z_index
                .and_then(|z| usize::try_from(z - 1).ok())
                .and_then(|i| names.get(i))
                && let Some(&idx) = core.keyframes.get(&**name)
            {
                let duration = if record.motion.duration > 0.0 {
                    record.motion.duration
                } else {
                    0.6
                };
                let ease = match record.motion.ease {
                    crate::motion::Ease::Bezier(e) => e,
                    crate::motion::Ease::Spring { .. } => [0.22, 1.0, 0.36, 1.0],
                };
                record.motion.animate = Some(crate::motion::Loop {
                    keyframes: crate::motion::Keyframes::Custom(idx),
                    duration,
                    delay: record.motion.delay,
                    ease,
                    iterations: None,
                    peak: 0.0,
                    alternate: parsed.animate_alternate,
                });
            }
        }
        record.count = parsed.count;
        record.glide = parsed.glide.clone();
        record.edge_rotate = parsed.edge_rotate;
        if let Some(skip) = parsed.skip_ink {
            record.skin.decoration.skip_ink = skip;
        }
        if let (vals, Some(list)) = &parsed.outer_stroke_w {
            let mut stand = Style::default();
            list.apply_data_responsive(
                &cx,
                &has,
                &container,
                &core.theme,
                None,
                &mut stand,
                &mut ClassProps::default(),
                |_| {},
            );
            if let Some(&w) = stand
                .z_index
                .and_then(|z| usize::try_from(z - 1).ok())
                .and_then(|i| vals.get(i))
            {
                record.skin.text_outer_stroke.width = w;
                record.outer_stroked = true;
            }
        }
        if let (vals, Some(list)) = &parsed.outer_stroke_c {
            let mut stand = Style::default();
            list.apply_data_responsive(
                &cx,
                &has,
                &container,
                &core.theme,
                None,
                &mut stand,
                &mut ClassProps::default(),
                |_| {},
            );
            if let Some(&(col, is_cur)) = stand
                .z_index
                .and_then(|z| usize::try_from(z - 1).ok())
                .and_then(|i| vals.get(i))
            {
                record.skin.text_outer_stroke.color = col;
                if is_cur {
                    record.skin.current |= crate::record::Skin::CURRENT_OUTER_STROKE;
                } else {
                    record.skin.current &= !crate::record::Skin::CURRENT_OUTER_STROKE;
                }
                record.outer_stroked_color = true;
            }
        }
        if record.outer_stroked && !record.outer_stroked_color {
            if record.inked {
                record.skin.text_outer_stroke.color = record.skin.ink;
            } else {
                record.skin.current |= crate::record::Skin::CURRENT_OUTER_STROKE;
                record.skin.text_outer_stroke.color = [1.0, 1.0, 1.0, 1.0];
            }
        }
        if let Some(min_px) = parsed.text_fit {
            record.text.fit_min = min_px;
            record.text.set |= Text::FIT;
        }
        record.deps = parsed.meta.deps;
        let mut missed = Vec::new();
        for (kind, (names, list)) in parsed.resources.iter().enumerate() {
            let Some(list) = list else { continue };
            let mut stand = Style::default();
            list.apply_data_responsive(
                &cx,
                &has,
                &container,
                &core.theme,
                None,
                &mut stand,
                &mut ClassProps::default(),
                |_| {},
            );
            let held = stand
                .z_index
                .and_then(|z| usize::try_from(z - 1).ok())
                .and_then(|i| names.get(i))
                .filter(|n| &***n != "none");
            if let Some(name) = held {
                let missing = match kind {
                    0 | 5 => core.missing("nine-", name, true),
                    1 if builtin_material(name).is_none() => {
                        core.missing("material-", name, core.materials.contains_key(&**name))
                    }
                    2 => core.missing("effect-", name, core.effects.contains_key(&**name)),
                    7 => parse_bg_tex(name).and_then(|(img, _)| core.missing("nine-", img, true)),
                    _ => None,
                };
                missed.extend(missing);
                match kind {
                    0 => {
                        if let Some(image) = core.images.get(&**name) {
                            record.skin.image = *image;
                        }
                    }
                    1 => {
                        record.material = core
                            .materials
                            .get(&**name)
                            .copied()
                            .flatten()
                            .or_else(|| builtin_material(name));
                    }
                    2 => record.effect = core.effects.get(&**name).copied().flatten(),
                    3 => record.orbit = orbit(name),
                    4 => {
                        if let Some(packed) = clip_shape(name) {
                            record.skin.corner_shape = packed;
                        }
                    }
                    5 => {
                        record.texture_mask = core
                            .images
                            .get(&**name)
                            .filter(|s| s.texture != 0)
                            .map(|s| (s.texture, s.uv));
                    }
                    6 => {
                        if let Some(g) = glow_value(name) {
                            record.skin.glow = g;
                        }
                    }
                    _ => {
                        if let Some((img, opacity)) = parse_bg_tex(name)
                            && opacity > 0.0
                            && let Some(s) = core.images.get(img)
                            && s.texture != 0
                        {
                            record.bg_tex = Some(crate::record::BgTex {
                                texture: s.texture,
                                uv: s.uv,
                                size: s.size,
                                opacity,
                                tile: s.tile,
                                tint: s.tint,
                            });
                        }
                    }
                }
            }
        }
        if record.skin.placeholder.is_none() {
            record.skin.placeholder = placeholder;
        }
        self.core.missed.append(&mut missed);
        record
    }

    /// The theme's placeholder ink: `fg-subtle`, held on every ground,
    /// where half the field's ink alpha read too faint on dark art.
    fn ensure_placeholder(&mut self, _env: &Env) -> Option<Rgba> {
        if let Some(c) = self.core.placeholder {
            return c;
        }
        let c = self.core.theme.color("fg-subtle").map(record::linear);
        self.core.placeholder = Some(c);
        c
    }
}

impl ClassesCore {
    /// Why `<prefix><name>` draws nothing, if it does: the bundle left it
    /// out, or (not `known`) no pack has it.
    fn missing(&self, prefix: &str, name: &str, known: bool) -> Option<String> {
        let class = format!("{prefix}{name}");
        if self.left_out.contains(&class) {
            return Some(format!(
                "`{class}` draws nothing: this build left it out, because no code writes the class. Write `{class}` in code, or `{prefix}${{kind}}` to keep every one"
            ));
        }
        (!known).then(|| format!("`{class}` draws nothing: there is no such class"))
    }
}

/// CSS text's declarations as (name, value), trimmed, empty ones left out.
fn declarations(css: &str) -> impl Iterator<Item = (&str, &str)> {
    css.split(';').filter_map(|d| {
        let (n, v) = d.split_once(':')?;
        let (n, v) = (n.trim(), v.trim());
        (!n.is_empty() && !v.is_empty()).then_some((n, v))
    })
}

/// What an inline `style` declaration's property does here
/// ([`style_property`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleProperty {
    /// NSH reads it and the tree draws or lays it out.
    Drawn,
    /// NSH reads it into a field the tree does not draw (the reason).
    NotDrawn(&'static str),
    /// No NSH style property has the name: the declaration is skipped.
    Unknown,
}

/// The style properties NSH reads into a field this tree does not draw,
/// with why: each is a field `every_nsh_style_field_is_read_or_named_not_drawn`
/// names as not drawn.
const NOT_DRAWN: [(&str, &str); 8] = [
    ("glassEffect", "a platform material"),
    ("glassTintColor", "a platform material"),
    ("tintColor", "a native image's tint"),
    ("accentColor", "an accent colour is not drawn yet"),
    ("direction", "the tree takes the page's direction"),
    ("writingDirection", "the tree takes the page's direction"),
    ("textAlignVertical", "vertical alignment inside a text"),
    ("verticalAlign", "the tree lays out no inline boxes"),
];

/// What the inline style property `name` does, by the name the renderer's
/// `setStyle` sends it under (`background-color`, or `--…`). A custom
/// property (`--x`) is not a style property NSH reads.
pub fn style_property(name: &str) -> StyleProperty {
    let key = camel(name.trim());
    if nsh_tailwind::style::StyleKey::parse(&key).is_none() {
        return StyleProperty::Unknown;
    }
    match NOT_DRAWN.iter().find(|(k, _)| *k == key) {
        Some((_, why)) => StyleProperty::NotDrawn(why),
        None => StyleProperty::Drawn,
    }
}

/// A CSS property name in React Native's camel case (`border-top-width`
/// is `borderTopWidth`), the names NSH's declarations take.
fn camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut up = false;
    for c in name.chars() {
        match c {
            '-' => up = !out.is_empty(),
            c if up => {
                out.push(c.to_ascii_uppercase());
                up = false;
            }
            c => out.push(c),
        }
    }
    out
}

mod record;
pub mod vocabulary;
use record::record_of;

#[cfg(test)]
mod tests {
    use super::{Classes, Env};
    use crate::record::Skin;

    /// Every `*-current` of an element with no `text-*` of its own takes
    /// the ink it inherits at paint, at its own alpha; one with its own
    /// text colour keeps it.
    #[test]
    fn current_colors_take_the_ink_they_inherit() {
        let (mut c, _) = Classes::new(None).unwrap();
        let ink = [0.2, 0.6, 0.1, 1.0];
        let r = c.record(
            "bg-linear-to-b from-current/40 via-current to-transparent drop-shadow-md drop-shadow-current underline decoration-current caret-current text-shadow-sm text-shadow-current",
            &Env::default(),
        );
        let stops: Vec<_> = r.skin.gradient.unwrap().stops_in(ink).collect();
        assert_eq!(stops[0].1, [0.2, 0.6, 0.1, 0.4]);
        assert_eq!(stops[1].1, ink);
        assert_eq!(stops[2].1[3], 0.0);
        let og_draw::paint::PaintEffect::DropShadow { color, .. } = r.effects()[0] else {
            panic!("a drop shadow");
        };
        let s = &r.skin;
        assert_eq!(
            s.resolve_current(Skin::CURRENT_EFFECT0, color, ink)[..3],
            ink[..3]
        );
        assert_eq!(
            s.resolve_current(Skin::CURRENT_DECORATION, s.decoration.color, ink),
            ink
        );
        assert_eq!(
            s.resolve_current(Skin::CURRENT_CARET, s.caret.unwrap(), ink),
            ink
        );
        assert_eq!(s.text_shadows.ink[0], nsh_tailwind::ShadowInk::Current);

        let own = c.record(
            "text-[#ff0000] bg-linear-to-b from-current",
            &Env::default(),
        );
        let first = own.skin.gradient.unwrap().stops_in(ink).next().unwrap().1;
        assert_eq!(first, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn gpu_paint_and_layout_utilities_parse_cleanly() {
        let (mut c, _) = Classes::new(None).unwrap();
        let env = Env::default();
        let classes = "fixed corner-cut surface-rim surface-grain surface-brackets surface-filigree surface-ticks pixelated bg-clip-text mask-scroll-y mix-blend-overlay break-all whitespace-pre-wrap border-t-[#ff0000] border-r-[#00ff00] border-b-[#0000ff] border-l-[#ffff00]";
        assert!(
            c.unknown(classes).is_empty(),
            "unknown: {:?}",
            c.unknown(classes)
        );
        let r = c.record(classes, &env);
        assert!(r.fixed);
        assert_eq!(
            r.skin.corner_shape,
            og_draw::paint::corner_pack(og_draw::paint::CornerShape::Bevel, 0b0101)
        );
        assert_eq!(
            r.skin.surface,
            og_draw::paint::SURFACE_RIM
                | og_draw::paint::SURFACE_GRAIN
                | og_draw::paint::SURFACE_MARKS
                | og_draw::paint::SURFACE_PIXELATED
        );
        assert!(r.bg_clip_text);
        assert_eq!(r.mask_scroll, 1);
        assert_eq!(r.skin.blend, og_draw::paint::PaintBlend::Overlay as u8);
        assert_eq!(r.text.word_break, 1);
        assert_eq!(r.text.whitespace, 3);
        assert!(r.skin.border_distinct);

        let multi = c.record(
            "bg-[linear-gradient(180deg,#ffffff,#000000),linear-gradient(90deg,#ff0000,#0000ff)] shadow-[0_1px_1px_#000,0_2px_2px_#000,0_3px_3px_#000,0_4px_4px_#000,0_5px_5px_#000] border-gradient-[linear-gradient(90deg,#ff0000,#00ff00)]",
            &env,
        );
        assert!(multi.skin.gradient.is_some());
        assert_eq!(multi.extra_gradients.len(), 1);
        assert_eq!(multi.skin.shadow_count, 4);
        assert_eq!(multi.extra_shadows.len(), 1);
        assert!(multi.border_gradient.is_some());

        // Theme-token `var(--color-*)` substitution inside arbitrary border/bg gradients
        // resolves both pack `Theme::from_json` colours and built-in palette colours cleanly.
        let (mut themed, _) = Classes::new(Some(
            r##"{"colors":{"gold":"#f5c542","accent":"#38e8ff"}}"##,
        ))
        .unwrap();
        let themed_cls = "border-gradient-[linear-gradient(135deg,var(--color-gold),var(--color-accent)/60)] bg-[linear-gradient(180deg,var(--color-gold),var(--color-amber-200))]";
        assert!(
            themed.unknown(themed_cls).is_empty(),
            "unknown: {:?}",
            themed.unknown(themed_cls)
        );
        let tr = themed.record(themed_cls, &env);
        assert!(tr.border_gradient.is_some());
        assert!(tr.skin.gradient.is_some());

        let extra = "text-fit rotate-edge";
        assert!(
            c.unknown(extra).is_empty(),
            "unknown: {:?}",
            c.unknown(extra)
        );
        let er = c.record(extra, &env);
        assert_eq!(er.text.fit_min, 9.0);
        assert!(er.edge_rotate);
        let custom_fit = c.record("text-fit-11", &env);
        assert_eq!(custom_fit.text.fit_min, 11.0);

        let clips =
            "clip-hex clip-hex-flat clip-octagon clip-diamond clip-slant clip-slant-left clip-none";
        assert!(
            c.unknown(clips).is_empty(),
            "unknown: {:?}",
            c.unknown(clips)
        );
        assert_eq!(
            c.record("clip-hex", &env).skin.corner_shape,
            og_draw::paint::corner_pack(og_draw::paint::CornerShape::Hex, 0)
        );
        assert_eq!(
            c.record("clip-hex-flat", &env).skin.corner_shape,
            og_draw::paint::corner_pack(og_draw::paint::CornerShape::Hex, 1)
        );
        assert_eq!(
            c.record("clip-octagon", &env).skin.corner_shape,
            og_draw::paint::corner_pack(og_draw::paint::CornerShape::Octagon, 0)
        );
        assert_eq!(
            c.record("clip-diamond", &env).skin.corner_shape,
            og_draw::paint::corner_pack(og_draw::paint::CornerShape::Diamond, 0)
        );
        assert_eq!(
            c.record("clip-slant", &env).skin.corner_shape,
            og_draw::paint::corner_pack(og_draw::paint::CornerShape::Slant, 0)
        );
        assert_eq!(
            c.record("clip-slant-left", &env).skin.corner_shape,
            og_draw::paint::corner_pack(og_draw::paint::CornerShape::Slant, 1)
        );
        assert_eq!(c.record("clip-hex clip-none", &env).skin.corner_shape, 0);
        assert_eq!(c.unknown("clip-bogus"), vec!["clip-bogus"]);
    }

    #[test]
    fn w3c_blends_3d_perspective_builtin_materials_and_texture_masks_parse() {
        let (mut c, _) = Classes::new(None).unwrap();
        let env = Env::default();

        // All 17 W3C blend modes parse with zero unknowns and map to PaintBlend 0..=16.
        let blends = [
            ("mix-blend-normal", 0u8),
            ("mix-blend-plus-lighter", 1),
            ("mix-blend-screen", 2),
            ("mix-blend-multiply", 3),
            ("mix-blend-overlay", 4),
            ("mix-blend-soft-light", 5),
            ("mix-blend-color-dodge", 6),
            ("mix-blend-darken", 7),
            ("mix-blend-lighten", 8),
            ("mix-blend-color-burn", 9),
            ("mix-blend-hard-light", 10),
            ("mix-blend-difference", 11),
            ("mix-blend-exclusion", 12),
            ("mix-blend-hue", 13),
            ("mix-blend-saturation", 14),
            ("mix-blend-color", 15),
            ("mix-blend-luminosity", 16),
        ];
        for (cls, expected) in blends {
            assert!(c.unknown(cls).is_empty(), "unknown blend: {cls}");
            assert_eq!(c.record(cls, &env).skin.blend, expected, "blend {cls}");
        }

        // 3D perspective & rotations.
        let p3d = "perspective-midrange rotate-x-20 rotate-y-15";
        assert!(c.unknown(p3d).is_empty(), "unknown: {:?}", c.unknown(p3d));
        let r3d = c.record(p3d, &env);
        assert!(r3d.perspective > 0.0);
        assert!((r3d.skin.transform.rotate_x - 20f32.to_radians()).abs() < 1e-4);
        assert!((r3d.skin.transform.rotate_y - 15f32.to_radians()).abs() < 1e-4);

        // Built-in GPU materials (defaults, bracket overrides, material-none, unknown).
        let builtins = [
            ("material-dissolve", og_draw::ui::UiBuiltin::Dissolve),
            ("material-shine", og_draw::ui::UiBuiltin::Shine),
            ("material-hologram", og_draw::ui::UiBuiltin::Hologram),
            ("material-glitch", og_draw::ui::UiBuiltin::Glitch),
            ("material-ripple", og_draw::ui::UiBuiltin::Ripple),
            ("material-pixelate", og_draw::ui::UiBuiltin::Pixelate),
            ("material-color-adjust", og_draw::ui::UiBuiltin::ColorAdjust),
            ("material-outline", og_draw::ui::UiBuiltin::Outline),
        ];
        for (cls, kind) in builtins {
            assert!(c.unknown(cls).is_empty(), "unknown material: {cls}");
            let m = c.record(cls, &env).material.expect(cls);
            assert_eq!(m.builtin, kind);
        }
        let param_cls = "material-dissolve-[0.35,0.1,16]";
        assert!(c.unknown(param_cls).is_empty());
        let pm = c.record(param_cls, &env).material.unwrap();
        assert_eq!(pm.builtin, og_draw::ui::UiBuiltin::Dissolve);
        assert_eq!(pm.params[0], [0.35, 0.1, 16.0, 0.0]);
        assert!(
            c.record("material-shine material-none", &env)
                .material
                .is_none()
        );
        assert_eq!(c.unknown("material-bogus"), vec!["material-bogus"]);

        // Texture alpha mask (`mask-nine-<name>`).
        let mut imgs = std::collections::BTreeMap::new();
        imgs.insert(
            "badge".into(),
            crate::record::Slice {
                texture: 7,
                uv: [0.0, 0.0, 1.0, 1.0],
                ..Default::default()
            },
        );
        c.set_images(imgs);
        assert!(c.unknown("mask-nine-badge").is_empty());
        assert_eq!(
            c.record("mask-nine-badge", &env).texture_mask,
            Some((7, [0.0, 0.0, 1.0, 1.0]))
        );
        assert!(
            c.record("mask-nine-badge mask-nine-none", &env)
                .texture_mask
                .is_none()
        );
        assert_eq!(c.unknown("mask-nine-missing"), vec!["mask-nine-missing"]);
    }

    #[test]
    fn glow_utilities_parse_cleanly() {
        let (mut c, _) = Classes::new(None).unwrap();
        let env = Env::default();
        for cls in [
            "glow",
            "glow-sm",
            "glow-md",
            "glow-lg",
            "glow-xl",
            "glow-2xl",
            "glow-none",
            "glow-[2.5]",
        ] {
            assert!(c.unknown(cls).is_empty(), "unknown glow class: {cls}");
        }
        assert!(c.record("glow", &env).skin.glow > 0.5);
        assert!(c.record("glow-sm", &env).skin.glow < c.record("glow-lg", &env).skin.glow);
        assert!(c.record("glow-lg", &env).skin.glow < c.record("glow-2xl", &env).skin.glow);
        assert_eq!(c.record("glow-lg glow-none", &env).skin.glow, 0.0);
        assert!((c.record("glow-[2.5]", &env).skin.glow - 2.5).abs() < 1e-4);
        assert_eq!(c.unknown("glow-bogus"), vec!["glow-bogus"]);
    }

    #[test]
    fn bg_tex_utilities_parse_with_optional_opacity() {
        let (mut c, _) = Classes::new(None).unwrap();
        let env = Env::default();
        let mut imgs = std::collections::BTreeMap::new();
        imgs.insert(
            "surface-tex".into(),
            crate::record::Slice {
                texture: 11,
                uv: [0.0, 0.0, 1.0, 1.0],
                tile: true,
                tint: crate::record::Tint::Fill,
                ..Default::default()
            },
        );
        c.set_images(imgs);

        assert!(c.unknown("bg-tex-surface-tex").is_empty());
        assert!(c.unknown("bg-tex-surface-tex/35").is_empty());
        assert!(c.unknown("bg-tex-none").is_empty());
        assert_eq!(c.unknown("bg-tex-missing"), vec!["bg-tex-missing"]);
        assert_eq!(
            c.unknown("bg-tex-surface-tex/150"),
            vec!["bg-tex-surface-tex/150"]
        );

        let full = c.record("bg-tex-surface-tex", &env).bg_tex.expect("bg_tex");
        assert_eq!(full.texture, 11);
        assert!((full.opacity - 1.0).abs() < 1e-4);
        assert!(full.tile);
        assert_eq!(full.tint, crate::record::Tint::Fill);

        let faded = c
            .record("bg-tex-surface-tex/35", &env)
            .bg_tex
            .expect("faded bg_tex");
        assert!((faded.opacity - 0.35).abs() < 1e-4);

        assert!(
            c.record("bg-tex-surface-tex/35 bg-tex-none", &env)
                .bg_tex
                .is_none()
        );
    }

    #[test]
    fn phase3_motion_feel_keyframes_skip_ink_and_outer_stroke_parse() {
        let (mut c, _) = Classes::new(None).unwrap();
        let env = Env::default();
        let mut kf = std::collections::BTreeMap::new();
        kf.insert("shimmer".into(), 0u32);
        c.set_keyframes(kf);

        let cls = "stagger-40/320 stagger-from-center stagger-grid-4 stagger-ease-out flip-correct tilt-lg magnet-[12px] animate-shimmer animate-alternate decoration-skip-ink-none text-stroke-outer-3 text-stroke-outer-[#112233]/80";
        assert!(c.unknown(cls).is_empty(), "unknown: {:?}", c.unknown(cls));
        let r = c.record(cls, &env);
        let st = r.stagger.expect("stagger");
        assert!((st.step - 0.04).abs() < 1e-4);
        assert!((st.cap - 0.32).abs() < 1e-4);
        assert_eq!(st.from, crate::record::StaggerFrom::Center);
        assert_eq!(st.cols, 4);
        assert_eq!(st.ease, og_core::ease::Ease::QuadOut);
        assert!(r.flip_correct);
        assert!((r.tilt - 18.0).abs() < 1e-4);
        assert!((r.magnet - 12.0).abs() < 1e-4);
        let lp = r.motion.animate.expect("custom animate");
        assert_eq!(lp.keyframes, crate::motion::Keyframes::Custom(0));
        assert!(lp.alternate);
        assert!(!r.skin.decoration.skip_ink);
        assert!(r.outer_stroked);
        assert!(r.outer_stroked_color);
        assert!((r.skin.text_outer_stroke.width - 3.0).abs() < 1e-4);
        assert!((r.skin.text_outer_stroke.color[3] - 0.8).abs() < 1e-3);

        // Default skip_ink is true; unknown outer stroke is rejected.
        assert!(c.record("underline", &env).skin.decoration.skip_ink);
        assert_eq!(
            c.unknown("text-stroke-outer-notacolor"),
            vec!["text-stroke-outer-notacolor"]
        );
    }

    #[test]
    fn tailwind_overrides_and_variant_custom_utilities() {
        let pack = crate::pack::Pack::new(&[crate::pack::Layer::default_pack()]);
        let mut c = Classes::from_compiled(&pack.compiled_theme(false));
        let env = Env::default();

        // Variant prefixes on engine-custom utilities pass unknown() cleanly.
        assert!(
            c.unknown("hover:tilt motion-reduce:tilt-none md:stagger-40 data-active:glide-tab")
                .is_empty()
        );

        // Per-corner and logical radii are cleared by later shorthand `rounded-none`.
        assert_eq!(
            c.record("rounded-t-lg rounded-none", &env).skin.radius,
            [0.0; 4]
        );
        assert_eq!(
            c.record("rounded-s-lg rounded-none", &env).skin.radius,
            [0.0; 4]
        );

        // Later physical padding/inset clears earlier logical padding/inset.
        let p = taffy::Style::from(&c.record("ps-4 p-0", &env).layout).padding;
        assert_eq!(p.left, taffy::LengthPercentage::length(0.0));
        let ins = taffy::Style::from(&c.record("start-4 inset-0", &env).layout).inset;
        assert_eq!(ins.left, taffy::LengthPercentageAuto::length(0.0));

        // Later non-interactive solid bg clears earlier gradient.
        assert!(
            c.record(
                "bg-linear-to-b from-zinc-800 to-zinc-900 bg-amber-600",
                &env
            )
            .skin
            .gradient
            .is_none()
        );

        // CSS `border-none` hides borders until `border-solid` restores them.
        assert_eq!(
            c.record("border-none border-solid border-2", &env)
                .skin
                .border,
            [2.0; 4]
        );

        // Later `corner-*` clears earlier `clip-*`, and vice versa.
        assert_eq!(c.record("clip-hex corner-bevel", &env).skin.corner_shape, 2);
        assert_eq!(
            c.record("corner-bevel clip-hex", &env).skin.corner_shape,
            super::clip_shape("hex").unwrap()
        );

        // `w-md` matches `max-w-md` container width (not hijacked by 32px icon size token).
        let w = taffy::Style::from(&c.record("w-md", &env).layout)
            .size
            .width;
        let max_w = taffy::Style::from(&c.record("max-w-md", &env).layout)
            .max_size
            .width;
        assert_eq!(w, taffy::Dimension::length(360.0));
        assert_eq!(max_w, taffy::LengthPercentageAuto::length(360.0));
    }
}
