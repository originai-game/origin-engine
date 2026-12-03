//! Tailwind class strings to [`Record`]s (docs/ui.md
//! §3.1). NSH's resolver (`nsh-tailwind`) parses a class string into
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
/// Its RGB triplet `(1, 2, 3)` is checked via `c.0 >> 8 == CURRENT_RGB`, while
/// the low alpha byte preserves any `/alpha` modifier (e.g. `border-current/50`).
pub(super) const CURRENT_RGB: u32 = 0x01_02_03;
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

/// A theme and the class strings resolved against it, each parsed once.
pub struct Classes {
    theme: Theme,
    lists: FxHashMap<Box<str>, Parsed>,
    /// The pack's variant class strings by `Component.slot[.variant]`.
    variants: std::collections::BTreeMap<String, String>,
    /// The pack's nine-slice images by name ([`nine_slice`]).
    images: std::collections::BTreeMap<String, Slice>,
    materials: std::collections::BTreeMap<String, Option<og_draw::paint::PaintMaterial>>,
    emitters: std::collections::BTreeMap<String, Option<u64>>,
    /// A class string it parsed reads the window's exact size.
    sized: bool,
    /// Sorted deduplicated viewport width thresholds parsed from classes.
    widths: Vec<f32>,
    /// Sorted deduplicated container width thresholds parsed from `@...:` queries.
    container_widths: Vec<f32>,
    /// Whether any parsed class depends on `ultrawide:`.
    ultrawide: bool,
    /// The placeholder ink a field without its own takes: the theme's
    /// `fg-muted`, which the ink solver holds on every ground. `None` until
    /// first read.
    placeholder: Option<Option<Rgba>>,
}

/// Whether `class` is a pack-slot token (`@Component.slot[.variant]`, starting
/// with an ASCII uppercase letter) rather than a Tailwind `@container` marker
/// or `@sm:` / `@[400px]:` container query variant.
pub(crate) fn is_pack_slot(class: &str) -> Option<&str> {
    let key = class.strip_prefix('@')?;
    key.as_bytes()
        .first()
        .is_some_and(u8::is_ascii_uppercase)
        .then_some(key)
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
    resources: [(Vec<Box<str>>, Option<ClassList>); 5],
    /// Its last `stagger-<step>[/<cap>]`, in seconds.
    stagger: Option<[f32; 2]>,
    /// It has `transition-count`.
    count: bool,
    /// Its last `glide-<name>`.
    glide: Option<Box<str>>,
    /// `text-fit` / `text-fit-<px>`: minimum font size (CSS px) for shrink-to-fit.
    text_fit: Option<f32>,
    /// `rotate-edge`: rotate toward the enclosing edge-clamped anchor's bearing.
    edge_rotate: bool,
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

/// The utilities resolved by name after NSH picks one under its variants:
/// a pack image, material or emitter, an orbit, or a polygonal clip shape.
const RESOURCES: [&str; 5] = ["nine-", "material-", "emitter-", "orbit-", "clip-"];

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
        ..Slice::default()
    }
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
        Ok((
            Classes {
                theme,
                lists: FxHashMap::default(),
                variants: Default::default(),
                images: Default::default(),
                materials: Default::default(),
                emitters: Default::default(),
                sized: false,
                widths: Vec::new(),
                container_widths: Vec::new(),
                ultrawide: false,
                placeholder: None,
            },
            ignored,
        ))
    }

    /// The pack's variants (`Pack::variants`), which `@Component.slot` and
    /// `@Component.slot.variant` tokens in a class string stand for
    /// (`packClass` at runtime): the slot's classes, then the variant's.
    pub fn set_variants(&mut self, variants: std::collections::BTreeMap<String, String>) {
        self.variants = variants;
        self.lists.clear();
    }

    /// The pack's nine-slice images by name ([`nine_slice`]): a
    /// `nine-<name>` class draws its image as the box's, under any variant
    /// (the variant is not read); the last one named wins.
    pub fn set_images(&mut self, images: std::collections::BTreeMap<String, Slice>) {
        self.images = images;
    }

    /// Pack resources, including declared but unloaded ones
    /// when checking classes without a renderer. Explicit node props win;
    /// `*-none` removes a class resource.
    pub fn set_effects(
        &mut self,
        pack: &crate::pack::Pack,
        material: impl Fn(&str) -> Option<og_draw::paint::PaintMaterial>,
        emitter: impl Fn(&str) -> Option<u64>,
    ) {
        self.materials = pack
            .materials
            .iter()
            .map(|(name, src)| (name.clone(), material(src)))
            .collect();
        self.emitters = pack
            .emitters
            .iter()
            .map(|(name, src)| (name.clone(), emitter(src)))
            .collect();
    }

    /// `classes` with its `@Component.slot[.variant]` tokens replaced by the
    /// variants they name; Tailwind `@container` markers and `@sm:` container
    /// queries stay untouched, while unknown pack slots stay so they report.
    fn expand(&self, classes: &str) -> Option<String> {
        if !classes.contains('@') {
            return None;
        }
        let mut out = String::with_capacity(classes.len() * 4);
        self.expand_into(classes, "", &mut Vec::new(), &mut out)
            .then_some(out)
    }

    // Composed slots keep the active pack's definitions rather than copying
    // another slot's defaults. Leave an unknown or cyclic reference intact
    // so the ordinary class diagnostic reports it.
    fn expand_into(
        &self,
        classes: &str,
        prefix: &str,
        stack: &mut Vec<String>,
        out: &mut String,
    ) -> bool {
        let mut any_slot = false;
        for class in classes.split_ascii_whitespace() {
            let (local_prefix, slot) = class
                .rfind(":@")
                .map_or(("", class), |i| (&class[..i + 1], &class[i + 1..]));
            let Some(key) = is_pack_slot(slot) else {
                out.push_str(prefix);
                out.push_str(class);
                out.push(' ');
                continue;
            };
            any_slot = true;
            if stack.iter().any(|ancestor| ancestor == key) {
                out.push_str(prefix);
                out.push_str(class);
                out.push(' ');
                continue;
            }
            let combined = format!("{prefix}{local_prefix}");
            stack.push(key.to_owned());
            let end = key.match_indices('.').nth(1).map_or(key.len(), |(i, _)| i);
            match (self.variants.get(&key[..end]), self.variants.get(key)) {
                (Some(slot), own) => {
                    self.expand_into(slot, &combined, stack, out);
                    if end < key.len()
                        && let Some(own) = own
                    {
                        self.expand_into(own, &combined, stack, out);
                    }
                }
                (None, Some(own)) => {
                    self.expand_into(own, &combined, stack, out);
                }
                (None, None) => {
                    out.push_str(prefix);
                    out.push_str(class);
                    out.push(' ');
                }
            }
            stack.pop();
        }
        any_slot
    }

    fn parsed(&mut self, classes: &str) -> &Parsed {
        if !self.lists.contains_key(classes) {
            let expanded = self.expand(classes);
            let mut rest = String::new();
            let mut resources: [(Vec<Box<str>>, String); 5] = Default::default();
            let (mut stag, mut count) = (None, false);
            let mut glide = None;
            let mut fit = None;
            let mut edge_rotate = false;
            for class in expanded
                .as_deref()
                .unwrap_or(classes)
                .split_ascii_whitespace()
            {
                let (variants, utility) = class.rsplit_once(':').unwrap_or(("", class));
                match class {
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
                        stag = stagger(c);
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
                    _ => {}
                }
                let Some((kind, name)) = RESOURCES
                    .iter()
                    .enumerate()
                    .find_map(|(i, prefix)| utility.strip_prefix(prefix).map(|n| (i, n)))
                else {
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
            self.sized |= list.deps() & tailwind::deps::SIZE != 0;
            merge_thresholds(&mut self.widths, list.width_breakpoints());
            merge_thresholds(&mut self.container_widths, list.container_breakpoints());
            self.ultrawide |= list.uses_ultrawide();
            let resources = resources.map(|(names, stand)| {
                let list = (!names.is_empty()).then(|| tailwind::parse(&self.theme, &stand));
                if let Some(l) = &list {
                    self.sized |= l.deps() & tailwind::deps::SIZE != 0;
                    merge_thresholds(&mut self.widths, l.width_breakpoints());
                    merge_thresholds(&mut self.container_widths, l.container_breakpoints());
                    self.ultrawide |= l.uses_ultrawide();
                }
                (names, list)
            });
            self.lists.insert(
                classes.into(),
                Parsed {
                    list,
                    resources,
                    stagger: stag,
                    count,
                    glide,
                    text_fit: fit,
                    edge_rotate,
                },
            );
        }
        &self.lists[classes]
    }

    /// Whether a class string it resolved reads the window's exact size
    /// (`w-screen`, `h-[16vh]`): its records change with every resize, not
    /// only at a breakpoint.
    pub fn sized(&self) -> bool {
        self.sized
    }

    /// Viewport width thresholds (`min-[...]:`, `max-[...]:`, `sm:` ...) parsed so far.
    pub fn widths(&self) -> &[f32] {
        &self.widths
    }

    /// Container width thresholds (`@sm:`, `@[400px]:` ...) parsed so far.
    pub fn container_widths(&self) -> &[f32] {
        &self.container_widths
    }

    /// Whether any parsed class reads `ultrawide:`.
    pub fn uses_ultrawide(&self) -> bool {
        self.ultrawide
    }

    /// Unknown utilities and resource names not declared in the pack.
    pub fn unknown(&mut self, classes: &str) -> Vec<String> {
        let p = self.parsed(classes);
        let mut out: Vec<String> = p.list.unknown().iter().map(|c| c.to_string()).collect();
        let names = p.resources.clone().map(|(names, _)| names);
        for (i, prefix) in RESOURCES.iter().enumerate() {
            for name in &names[i] {
                let known = match i {
                    0 => self.images.contains_key(&**name),
                    1 => self.materials.contains_key(&**name),
                    2 => self.emitters.contains_key(&**name),
                    3 => orbit(name).is_some(),
                    _ => clip_shape(name).is_some(),
                };
                if &**name != "none" && !known {
                    out.push(format!("{prefix}{name}"));
                }
            }
        }
        out
    }

    /// The state bits `classes` reads (`hover:` …): an element whose
    /// classes read none keeps one record.
    pub fn tracked(&mut self, classes: &str) -> u16 {
        let p = self.parsed(classes);
        p.resources
            .iter()
            .fold(p.list.tracked_states(), |states, (_, list)| {
                states | list.as_ref().map_or(0, ClassList::tracked_states)
            })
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
        let expanded = self.expand(classes);
        let mut groups = Vec::new();
        let mut containers = Vec::new();
        for c in expanded
            .as_deref()
            .unwrap_or(classes)
            .split_ascii_whitespace()
        {
            match c {
                "group" => groups.push(String::new()),
                "@container" => containers.push(String::new()),
                c if c.starts_with("group/") => groups.push(c[6..].into()),
                c if c.starts_with("@container/") => containers.push(c[11..].into()),
                _ => {}
            }
        }
        let parsed = self.parsed(classes);
        let (list, resources) = (parsed.list.clone(), parsed.resources.clone());
        let deps = resources
            .iter()
            .filter_map(|(_, l)| l.as_ref())
            .fold(list.deps(), |d, l| d | l.deps());
        let (stag, count, glide, fit, edge_rotate) = (
            parsed.stagger,
            parsed.count,
            parsed.glide.clone(),
            parsed.text_fit,
            parsed.edge_rotate,
        );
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
        list.apply_data_responsive(
            &cx,
            &has,
            &container,
            &self.theme,
            Some(CURRENT_SENTINEL),
            &mut out,
            &mut props,
            |out| {
                for (name, value) in declarations(style) {
                    let value = self.theme.rem_lengths(value);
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
        // `ps-4`, `me-2`, `rounded-s-lg`: the start and end sides on the
        // page's direction's (NSH's core places them; this tree has none).
        // Only the sides: the layout's direction stays what it was.
        let (direction, logical) = (out.layout.direction, out.logical);
        nsh_tailwind::style::apply_direction(&mut out.layout, &mut out.view, &logical, env.rtl);
        out.layout.direction = direction;
        let mut record = record_of(&out, &props, &self.theme);
        record.groups = groups;
        record.containers = containers;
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
        record.stagger = stag;
        record.count = count;
        record.glide = glide;
        record.edge_rotate = edge_rotate;
        if let Some(min_px) = fit {
            record.text.fit_min = min_px;
            record.text.set |= Text::FIT;
        }
        record.deps = deps;
        for (kind, (names, list)) in resources.into_iter().enumerate() {
            let Some(list) = list else { continue };
            let mut stand = Style::default();
            list.apply_data_responsive(
                &cx,
                &has,
                &container,
                &self.theme,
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
                match kind {
                    0 => {
                        if let Some(image) = self.images.get(&**name) {
                            record.skin.image = *image;
                        }
                    }
                    1 => record.material = self.materials.get(&**name).copied().flatten(),
                    2 => record.emitter = self.emitters.get(&**name).copied().flatten(),
                    3 => record.orbit = orbit(name),
                    _ => {
                        if let Some(packed) = clip_shape(name) {
                            record.skin.corner_shape = packed;
                        }
                    }
                }
            }
        }
        if record.skin.placeholder.is_none() {
            record.skin.placeholder = self.placeholder(env);
        }
        record
    }

    /// The theme's placeholder ink: `fg-muted`, held on every ground,
    /// where half the field's ink alpha read too faint on dark art.
    fn placeholder(&mut self, env: &Env) -> Option<Rgba> {
        if let Some(c) = self.placeholder {
            return c;
        }
        self.placeholder = Some(None);
        let env = Env { states: 0, ..*env };
        let c = self
            .record_styled("placeholder:text-fg-muted", "", &env)
            .skin
            .placeholder;
        self.placeholder = Some(c);
        c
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
const NOT_DRAWN: [(&str, &str); 10] = [
    ("glassEffect", "a platform material"),
    ("glassTintColor", "a platform material"),
    ("tintColor", "a native image's tint"),
    ("backfaceVisibility", "3D: the tree draws 2D transforms"),
    ("accentColor", "an accent colour is not drawn yet"),
    ("direction", "the tree takes the page's direction"),
    ("writingDirection", "the tree takes the page's direction"),
    ("textAlignVertical", "vertical alignment inside a text"),
    ("verticalAlign", "the tree lays out no inline boxes"),
    ("strokeDasharray", "a line's dashes are not drawn"),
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
}
