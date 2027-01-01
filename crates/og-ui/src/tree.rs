//! The TSX UI as the new core runs it: the renderer's op batches
//! ([`ops`]) make and patch its elements in an [`Arena`], each with the
//! record its classes resolve to. A frame applies what changed to the
//! text its subtree inherits, lays out what is dirty and paints again
//! only when something changed; a frame in which motion moved transforms
//! and opacities alone writes them into the last paint's tables and keeps
//! its quads. A frame with nothing changed does no work and allocates
//! nothing.

use crate::arena::{Arena, Id};
use crate::icons::IconAtlas;
use crate::record::{Decoration, Record, Rgba, Text, TextShadows, TextStroke};
use og_draw::glyphs::Atlas;
use og_draw::paint::{Paint, PaintGroup, PaintQuad};
use og_i18n::Direction;
use og_text::fonts::Collection;

const NONE: u32 = u32::MAX;

/// What an op node is: a box (a View, a Button, a Scroll …), a text, an
/// image or an icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Box,
    /// A `<Text>`: a paragraph of the runs, spans and icons in it ([`para`]).
    Text,
    Label,
    Image,
    Icon,
}

/// A `glide-<name>` element that left the screen: its name, the time,
/// the box it was last drawn in (surface space) and the ancestors it was
/// under, nearest first.
type Left = (Box<str>, f64, [f32; 4], Vec<u32>);

/// The effective look an element passes to its children.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Inherit {
    size: f32,
    ink: Rgba,
    text: Text,
    opacity: f32,
    text_shadows: TextShadows,
    text_stroke: TextStroke,
    text_outer_stroke: TextStroke,
    decoration: Decoration,
}

/// Direct scalar transform/opacity overrides driven by `PatchOp::SetScalar`
/// (`Opacity`, `ScaleX`, `ScaleY`, `TranslateX`, `TranslateY`, `RotateRad`):
/// bypasses inline CSS styles and Taffy layout, hitting `retable()` directly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DirectXf {
    pub opacity: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub tx: f32,
    pub ty: f32,
    pub rotate: f32,
}

impl Default for DirectXf {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            scale_x: 1.0,
            scale_y: 1.0,
            tx: 0.0,
            ty: 0.0,
            rotate: 0.0,
        }
    }
}

struct El {
    node: Id,
    /// Its `disabled` prop.
    disabled: bool,
    /// It answers a press: an element with a press or tap handler.
    clickable: bool,
    /// A press moves it: its own `active:` classes transform it (`restyle`).
    squash: bool,
    /// Internal native child (e.g. `<Scroll>` built-in document/scrollbar) owned by Rust:
    /// styled like an op node without consuming a JS node id.
    internal: bool,
    /// The renderer's id of the op node ([`ops`]).
    js: u32,
    /// Mount layer rank (`hud`=0 .. `system`=6) for top-level roots.
    layer: u8,
    /// An op node's events (bits by [`ops::Event`]) and its class entry.
    listens: u32,
    class: u32,
    /// The element its arena node is a child of (a fixed one: none).
    arena_parent: u32,
    /// The element it inherits from, and its direct logical children.
    parent: u32,
    children: Vec<u32>,
    kind: Kind,
    leaf: Option<Id>,
    /// Its text, a text leaf's or an icon's name: rewritten in place, so a
    /// new text no longer than its capacity allocates nothing.
    text: String,
    hidden: u16,
    dead: bool,
    record: Record,
    /// Not drawn since it was made or inserted: `Some(true)` inserted into
    /// a parent on screen. Its style is not drawn yet, so a restyle enters
    /// it again instead of running a transition (CSS never transitions an
    /// element's first style).
    entering: Option<bool>,
    eff: Inherit,
    /// A `<Line>`'s points and how they map onto its box; `None` for any
    /// other node.
    line: Option<Box<Line>>,
    /// A `<Path>`'s parsed SVG path, fill rule and viewBox; `None` for any
    /// other node.
    path: Option<Box<PathProps>>,
    /// An `<Effect>`'s props and its running system; `None` for any
    /// other node.
    effect: Option<Box<effect::Effect>>,
    /// Where an op node with `anchor` sits in the world, how it is placed
    /// there and where it was last placed; `None` for one that sets no
    /// placement prop ([`El::anchored`] for whether it is anchored).
    anchor: Option<Box<Anchor>>,
    /// An op node's own image props over its classes' box image; `None`
    /// for a node that sets none.
    image: Option<Box<ImageProps>>,
    /// The IDL material binding and its resolved parameters.
    material: Option<
        Box<(
            og_api::wire::UiMaterialBinding,
            og_draw::paint::PaintMaterial,
        )>,
    >,
    /// An op node's `data-*` props that are on (names without `data-`,
    /// sorted), and its data context's entry ([`ops::Classes::data_id`]):
    /// these and its nearest groups', which its classes' `data-*:` and
    /// `group-data-*:` variants read; 0 none.
    attrs: Vec<Box<str>>,
    data: u32,
    /// The paragraph it is laid out in ([`para`]), `NONE` for none; and a
    /// paragraph's own members.
    inline: u32,
    para: Option<Box<para::Para>>,
    /// It waits in [`Tree::paras`] to be laid out again.
    queued: bool,
    /// A span's `ruby`: the annotation drawn over it, its leaf's text.
    ruby: Box<str>,
    /// Whether this element is a `<Scroll>` host element (establishes a
    /// stacking context so scrollbar `z-10` tracks never leak outside).
    scroller: bool,
    /// Built-in `<Scroll>` document & dual-axis scrollbar elements (`None` for non-scroll nodes).
    scroll: Option<Box<ops::ScrollParts>>,
    /// Direct scalar transform/opacity overrides (retable fast path, zero relayout).
    direct_xf: DirectXf,
    /// True once any direct transform scalar (`ScaleX`/`ScaleY`/`Translate*`/`RotateRad`) is
    /// bound on this node so a dedicated transform slot stays reserved for `retable()`.
    has_direct_xf: bool,
    /// Last quantized content-box inline width and block height for
    /// `@container` / `@container/<name>` elements (`< 0.0` until first measured).
    container_w: f32,
    container_h: f32,
    /// Pending programmatic scroll target `[left, top]` applied on next clamp/paint.
    pending_scroll: [Option<f32>; 2],
}

/// What a frame did: whether it laid out and painted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub laid_out: bool,
    pub painted: bool,
}

pub struct Tree {
    /// The surface's size in CSS px ([`Tree::resize`]).
    size: (f32, f32),
    els: Vec<El>,
    /// Development refresh only; retained state and stable structural node keys.
    refresh: Option<(
        checkpoint::TreeCheckpoint,
        std::collections::BTreeMap<u32, String>,
    )>,
    /// Freed element indices in [`Tree::els`] awaiting reuse by [`Tree::create`].
    free_els: Vec<u32>,
    arena: Arena,
    /// What the root passes down: the theme's body text and ink
    /// ([`Tree::set_resolver`]).
    root: Inherit,
    /// The text shadow a root on the `hud` layer passes down instead of the
    /// root's none: the theme's halo for text over the scene
    /// (`text-shadow-tag`), so a HUD's text reads on sky and grass without
    /// a plate under it. A text's own `text-shadow-*` replaces it.
    scene_halo: TextShadows,
    paint: bool,
    /// A text drawn last waits for a glyph ([`Tree::settle`]).
    unfinished: bool,
    /// Device safe-area insets (top, right, bottom, left), which
    /// `env(safe-area-inset-*)` and `*-safe-*` read ([`Tree::set_insets`]).
    safe_insets: [f32; 4],
    /// HUD-band insets (top, right, bottom, left), which `env(hud-inset-*)`
    /// and `*-hud-*` read ([`Tree::set_insets`]).
    hud_insets: [f32; 4],
    /// Elements carrying `@container` or `@container/<name>`.
    containers: Vec<u32>,
    /// Dynamic sorted container width thresholds shared with the class resolver.
    container_thresholds: std::rc::Rc<std::cell::RefCell<Vec<f32>>>,
    /// Optional tree-wide density mode (`"compact"`, `"comfortable"`, `"touch"`,
    /// `"pad"`), exposed to `data-density-<name>:` variants.
    density: Option<Box<str>>,
    /// Active gamepad input detected while `density` is `Auto` (`None`):
    /// automatically exposes `data-density-pad:` until keyboard/pointer takes over.
    auto_pad: bool,
    /// Number of live `position: fixed` elements (fast-paths fixed subtree sync
    /// to zero allocations when 0).
    fixed_count: u32,
    /// What it paints (og-draw's arena, drawn by og-render's paint
    /// pass), refilled in place: its generation moves each repaint. A
    /// host may take it (swap it for an older one): the tree keeps its own
    /// copy, `retained`, which a frame of motion alone changes in place.
    pub drawn: Paint,
    retained: Paint,
    /// Set when a direct scalar transform/opacity (`DirectXf`) changed since last frame:
    /// triggers the zero-relayout `retable()` fast path instead of a full `repaint()`.
    direct_xf_dirty: bool,
    /// Set when an anchored element moved/scaled/tilted without changing visibility or depth:
    /// triggers `retable()` transform-table update instead of regenerating all quads.
    anchor_xf_dirty: bool,
    /// Its paints counted ([`Paint::serial`]), the last made afresh, and
    /// what that one made of each element ([`paint::Placed`]).
    serial: u64,
    quads_serial: u64,
    placed: Vec<paint::Placed>,
    /// Each arena node's semantics for the accessibility tree, written by
    /// the op applier ([`crate::a11y`]).
    pub sem: crate::a11y::Semantics,
    /// Each element's place on screen, whether it shows, and the clip its
    /// children paint in (x0, y0, x1, y1).
    abs: Vec<(f32, f32, bool, [f32; 4])>,
    /// The part of the screen each element's children show in as its
    /// scrollers and overflow boxes cut it (x0, y0, x1, y1), the surface
    /// not counted: what the probe calls clipped.
    cuts: Vec<[f32; 4]>,
    /// The rounded overflow clip each element's children paint in, its
    /// own or its nearest clipping ancestor's: its index + 1 in
    /// [`Paint::rounds`] (its padding box, inner corner radii and
    /// transform), 0 none.
    rounds: Vec<u32>,
    /// The elements with an anchor, in no order (a dead or unanchored one
    /// leaves at the next [`Tree::place_anchors`]).
    anchored: Vec<u32>,
    /// Current tick or interpolated camera for 3D diegetic world panels.
    world_view: Option<crate::view::WorldView>,
    /// [`Tree::settle_anchors`]'s order and the boxes it placed, kept.
    anchor_order: Vec<u32>,
    anchor_placed: Vec<[f32; 4]>,
    /// The names node anchors target, each once ([`AnchorTarget::Node`]).
    names: Vec<Box<str>>,
    /// The elements with a `spotlight`, in no order (a dead or cleared one
    /// leaves at the next [`Tree::present`]).
    spotlights: Vec<u32>,
    /// The elements with `shrinkTo`, in no order (a dead or cleared one
    /// leaves at the next [`Tree::measure`]).
    shrinkers: Vec<u32>,
    /// What a `style` has just placed, and since when ([`placed`]).
    resting: Vec<(u32, f64)>,
    /// Each text leaf's layout and glyph quads ([`crate::text`]).
    texts: crate::text::Texts,
    /// The collection's revision texts were last measured at: when it
    /// moves (a pack or a locale's font loaded), every text is again.
    faces: Option<u64>,
    /// The atlas plots the last paint's glyph quads read: marked used on
    /// each frame that keeps that paint, so they are not emptied under it.
    plots: Vec<u32>,
    /// Device pixels a CSS px of the surface ([`Tree::set_scale`]) and
    /// the player's text size ([`Tree::set_text_scale`]).
    scale: f32,
    text_scale: f32,
    /// Characters text was laid out with that no face has, each once,
    /// until [`Tree::take_missing`]: the host loads a font pack that
    /// covers them, and the text draws in it once it is
    /// in the collection.
    missing: Vec<char>,
    /// What the host logs once ([`Tree::take_warnings`]), and the nodes
    /// whose filters were drawn unfiltered for want of layers, each said
    /// once.
    warnings: Vec<String>,
    warned_layers: Vec<u32>,
    /// The screen transition cover [`Tree::set_cover`] gave this frame.
    cover: Option<(crate::cover::Cover, bool)>,
    /// The pad's virtual cursor ([`Tree::virtual_cursor`]), and its pack-themed
    /// palette (`focus`, `accent`, `rim`, `ink`, and contrast shadow).
    vcursor: vcursor::State,
    cursor_theme: vcursor::Theme,
    /// Paragraphs to lay out again, and whether they are being; the ones
    /// warned of a box they cannot hold in a line.
    paras: Vec<u32>,
    /// Paragraph roots containing inline `Kind::Box` children whose Taffy
    /// dimensions feed back into Parley `RichBox` placeholders.
    para_box_roots: Vec<u32>,
    composing: bool,
    warned_paras: Vec<u32>,
    /// The selection in a `select-text` text, and the press making it.
    select: Option<para::Selected>,
    select_press: Option<para::SelectPress>,
    /// Each element's transform in `drawn.transforms` (its own composed
    /// with its ancestors'; 0 none), what its children compose onto.
    xfs: Vec<u32>,
    /// Each element's mask in the last paint, its own or its nearest
    /// masked ancestor's: a gradient of [`Tree::drawn`] plus 1, 0 none.
    masks: Vec<u32>,
    /// Each element's colour matrix in the last paint, its own composed
    /// over its ancestors': one of [`Tree::drawn`]'s filters plus 1, 0 none.
    filters: Vec<u32>,
    /// Each element's blend mode in the last paint ([`og_draw::paint::PaintBlend`]):
    /// 0 normal, 1 add, 2 screen, 3 multiply.
    blends: Vec<u8>,
    /// The transforms of the last paint, which `xfs` index: [`Tree::drawn`]
    /// is the host's to take, and the probe reads where a text was drawn
    /// after it has.
    painted_transforms: Vec<[f32; 8]>,
    painted_rounds: Vec<og_draw::paint::PaintRound>,
    /// The host's: an image's source (a texture handle) as the slot it
    /// draws, read as the tree paints, so a replaced texture follows.
    textures: Option<Textures>,
    materials: Option<Materials>,
    /// The live elements depth first, a parent before its children, made
    /// again when the structure changes; `el_of` maps
    /// an arena node to its element, `walk` is its stack.
    order: Vec<u32>,
    ordered: bool,
    el_of: Vec<u32>,
    walk: Vec<Id>,
    /// Compositing and hit order, with the reusable quad reorder buffer.
    stacking: stacking::Stacking,
    /// The op nodes: renderer id to element (NONE: free), their classes'
    /// records once per distinct class and style, and the events since the
    /// renderer last took them ([`ops`]).
    by_js: Vec<u32>,
    classes: ops::Classes,
    pub events: Vec<ops::Fired>,
    /// A batch changed a `data-*` prop, a class or the op tree's shape:
    /// the data contexts are worked out again after it (`true` = full-tree
    /// top-down refresh; targeted updates use `data_dirty_nodes`/`subtrees`).
    data_dirty: bool,
    data_dirty_nodes: Vec<u32>,
    data_dirty_subtrees: Vec<u32>,
    /// Current paragraph base writing direction is right-to-left.
    rtl: bool,
    /// The string tables op batches named (op 12), for the host to
    /// register ([`Tree::take_strings`]).
    strings: Vec<String>,
    /// What moves, keyed by arena node ([`crate::motion`]), at the UI
    /// tick's `time`; `shown` is what each element passes down this frame
    /// as motion shows it ([`Shown`]).
    motion: crate::motion::Motion,
    time: f64,
    last_tick_time: f64,
    ui_trauma: f32,
    ui_shake_phase: f32,
    feel_moving: bool,
    /// True when any painted text leaf or span used kinetic `charFx` on the last repaint.
    has_char_fx: bool,
    shown: Vec<Shown>,
    /// Op nodes kept drawn while their exit runs: removed (false) or
    /// released too (true); `gone` is the settled exits' scratch list.
    leaving: Vec<(u32, bool)>,
    /// The elements whose `entering` is set, cleared by [`Tree::present`].
    entering: Vec<u32>,
    /// The time the cascade ranks are for, and how many children of each
    /// parent with a `stagger-*` entered then ([`ops`]'s `cascade`).
    cascade: (f64, Vec<(u32, u32)>),
    /// The texts rolling to a new number (`transition-count`).
    counts: Vec<Count>,
    /// Elements with a `glide-<name>` that left the screen ([`ops`]'s
    /// `glide_from`).
    glides: Vec<Left>,
    gone: Vec<Id>,
    /// Op nodes' hover, press, focus and modals ([`input`]), and where
    /// the pointer was in the last frame and how many frames had painted
    /// then (`paints` counts them).
    input: input::Input,
    last_pointer: (f32, f32, u64),
    paints: u64,
    /// Last painted caret blink phase for the focused `<Input>` (1 Hz toggle).
    caret_blink: bool,
    /// The `<Effect>` nodes' tick and which wait for what they play
    /// ([`effect`]).
    effects: effect::Clock,
    /// The theme colours toned icons have asked for, by role, resolved
    /// once a resolver ([`Tree::tone`]).
    tone_colors: std::cell::RefCell<std::collections::HashMap<Box<str>, Rgba>>,
    /// Each scroller's [`Tree::scroll_bounds`], by element, as of the
    /// arena revision it was found at; cleared by each op batch.
    scroll_bounds_memo: std::cell::RefCell<rustc_hash::FxHashMap<u32, ScrollBounds>>,
    /// O(1) index from element `name` prop to live element indices (sorted ascending).
    named_els: rustc_hash::FxHashMap<Box<str>, Vec<u32>>,
}

/// What an element passes down in a frame, as motion shows it: its
/// opacity times its parent's, its ink, text shadow and text outline (each
/// its own, else its parent's), and whether it is in an exit, which
/// nothing hits.
#[derive(Clone, Copy)]
struct Shown {
    alpha: f32,
    ink: Rgba,
    text_shadows: TextShadows,
    text_stroke: TextStroke,
    text_outer_stroke: TextStroke,
    out: bool,
    /// A press, a hover and the cursor reach it (`pointer-events-*`).
    touch: bool,
    /// Its icons' paint (`fill-*`); `None` the ink.
    fill: Option<Rgba>,
    /// Its entry of [`Paint::alphas`], `alpha`'s, which what it draws and
    /// what of its subtree draws at its opacity name; `NONE` when it
    /// draws nothing or `alpha` is no entry's.
    slot: u32,
    /// Inherited `pixelated` mode: snaps box edges and forces nearest-neighbor
    /// sampling (`IMAGE_PIXELATED`) on descendant images and nine-slices.
    pixelated: bool,
}

mod anchors;
mod checkpoint;
mod count;
mod effect;
mod hit;
mod inherit;
mod input;
mod ops;
mod paint;
mod para;
mod placed;
mod shrink;
mod stacking;
mod thumb;
mod vcursor;
pub(crate) use anchors::{Anchor, CLAMP_MARGIN, Declutter, Occlusion, Placement, SafeArea};
pub use anchors::{AnchorTarget, Sighting};
pub use checkpoint::{InputFieldState, TreeCheckpoint, VirtualCursorCheckpoint};
use count::Count;
pub use effect::{EffectPart, EffectSource, EffectSprite, undrawn_emitter};
pub(crate) use hit::TOUCH_TARGET;
pub use input::{Cue, HapticTable, Play, SKIN_SCOPE, SoundTable, felt, heard};
use ops::EventBit;
pub use ops::{ClassMeta, ClassesResolver, Event as OpEvent, Fired, Resolve, StyleResolver};
pub(crate) use paint::{ImageProps, Line, PathProps};
pub use vcursor::{Pad as CursorPad, Pointer as CursorPointer, VirtualCursorDesc};

/// An image's source, a texture handle as the game holds it, as its
/// texture's slot (`og_draw::TextureHandle::slot`; 0 none) and its size in
/// texels (0 unknown) ([`Tree::set_textures`]).
pub type Textures = Box<dyn Fn(f64) -> (u32, [f32; 2])>;

/// Resolves an IDL TSX material binding against the host's loaded assets.
pub type Materials =
    Box<dyn Fn(&og_api::wire::UiMaterialBinding) -> Result<og_draw::paint::PaintMaterial, String>>;

/// A scroller's offset range `(min, max)`, as of the arena revision it
/// was found at ([`Tree::scroll_bounds`]).
type ScrollBounds = (u64, [f32; 2], [f32; 2]);

impl Default for Tree {
    fn default() -> Self {
        Tree::new()
    }
}

impl Tree {
    /// Adds UI-layer trauma shake (`0.0..=1.0`), decaying smoothly over time.
    /// Ignored under `reduced_motion`.
    pub fn add_ui_trauma(&mut self, amount: f32) {
        if self.motion.reduced() || !amount.is_finite() || amount <= 0.0 {
            return;
        }
        self.ui_trauma = (self.ui_trauma + amount).clamp(0.0, 1.0);
        self.paint = true;
    }

    /// Whether any visible modal dialog/sheet is currently active in the UI tree.
    pub fn has_modal(&self) -> bool {
        !self.input.modal_els.is_empty()
    }

    /// Effective typewriter `revealChars` for element `e` (inherits from parent `<Text>`
    /// when `e` is a single-run `Kind::Label`).
    pub(super) fn effective_reveal(&self, e: u32) -> Option<f32> {
        if let Some(r) = self.input.per(e).and_then(|p| p.reveal_chars) {
            return Some(r);
        }
        let el = &self.els[e as usize];
        if el.kind == Kind::Label && el.parent != NONE {
            return self.input.per(el.parent).and_then(|p| p.reveal_chars);
        }
        None
    }

    /// Effective kinetic `charFx` code for element `e` (walks inline `<Text>` ancestors).
    pub(super) fn effective_char_fx(&self, e: u32) -> u8 {
        let mut c = e;
        while c != NONE {
            let fx = self.input.per(c).map_or(0, |p| p.char_fx);
            if fx != 0 {
                return fx;
            }
            let el = &self.els[c as usize];
            if !matches!(el.kind, Kind::Label | Kind::Text) {
                break;
            }
            c = el.parent;
        }
        0
    }

    /// Current deterministic UI trauma shake offset `(dx, dy, rot_rad)`.
    pub(crate) fn ui_trauma_offset(&self) -> Option<[f32; 3]> {
        if self.motion.reduced() || self.ui_trauma <= 1e-4 {
            return None;
        }
        let t2 = self.ui_trauma * self.ui_trauma;
        let ph = self.ui_shake_phase;
        Some([
            t2 * 14.0 * og_core::math::sin(ph * 47.0 + 0.7),
            t2 * 12.0 * og_core::math::cos(ph * 59.0 + 1.3),
            t2 * 0.018 * og_core::math::sin(ph * 31.0 + 2.1),
        ])
    }

    /// Replaces pack-authored custom `@keyframes` tracks used by `Keyframes::Custom(idx)`.
    pub fn set_keyframes(&mut self, keyframes: Vec<Vec<crate::motion::KeyframeStop>>) {
        self.motion.set_keyframes(keyframes);
    }

    /// Sets the camera used to project 3D diegetic world panels (`worldSize`).
    pub fn set_world_view(&mut self, view: Option<crate::view::WorldView>) {
        self.world_view = view;
    }

    /// How an image's source resolves to its texture (the host's assets).
    pub fn set_textures(&mut self, textures: Textures) {
        self.textures = Some(textures);
        self.paint = true;
    }

    /// The loaded custom materials a `material` prop can name.
    pub fn set_materials(&mut self, materials: Materials) {
        self.materials = Some(materials);
    }

    /// Refresh tuned defaults without changing explicit per-node parameters.
    pub fn refresh_materials(&mut self) -> Result<(), String> {
        for el in &mut self.els {
            if el.dead {
                continue;
            }
            if let Some(binding) = &mut el.material {
                let resolve = self
                    .materials
                    .as_ref()
                    .ok_or("UI materials are unavailable")?;
                let next = resolve(&binding.0)?;
                if next != binding.1 {
                    binding.1 = next;
                    self.paint = true;
                }
            }
        }
        Ok(())
    }

    /// The textures [`Tree::set_textures`] resolves against changed: the
    /// next frame paints its images again.
    pub fn repaint_images(&mut self) {
        self.paint = true;
    }

    /// An empty tree. Its root passes down the default body text until a
    /// class resolver gives it the theme's ([`Tree::set_resolver`]).
    pub fn new() -> Tree {
        let root = Record::default();
        Tree {
            size: (0.0, 0.0),
            root: Inherit {
                size: root.font_size,
                ink: [1.0; 4],
                text: root.text,
                opacity: 1.0,
                text_shadows: TextShadows::default(),
                text_stroke: TextStroke::default(),
                text_outer_stroke: TextStroke::default(),
                decoration: Decoration::default(),
            },
            scene_halo: TextShadows::default(),
            els: Vec::new(),
            refresh: None,
            free_els: Vec::new(),
            arena: Arena::new(),
            paint: true,
            unfinished: false,
            safe_insets: [0.0; 4],
            hud_insets: [0.0; 4],
            containers: Vec::new(),
            container_thresholds: std::rc::Rc::default(),
            density: None,
            auto_pad: false,
            fixed_count: 0,
            drawn: Paint::default(),
            retained: Paint::default(),
            direct_xf_dirty: false,
            anchor_xf_dirty: false,
            serial: 0,
            quads_serial: 0,
            placed: Vec::new(),
            sem: crate::a11y::Semantics::default(),
            abs: Vec::new(),
            cuts: Vec::new(),
            rounds: Vec::new(),
            anchored: Vec::new(),
            world_view: None,
            anchor_order: Vec::new(),
            anchor_placed: Vec::new(),
            names: Vec::new(),
            spotlights: Vec::new(),
            shrinkers: Vec::new(),
            resting: Vec::new(),
            texts: Default::default(),
            faces: None,
            plots: Vec::new(),
            scale: 1.0,
            text_scale: 1.0,
            xfs: Vec::new(),
            masks: Vec::new(),
            filters: Vec::new(),
            blends: Vec::new(),
            painted_transforms: Vec::new(),
            painted_rounds: Vec::new(),
            textures: None,
            materials: None,
            order: Vec::new(),
            ordered: false,
            el_of: Vec::new(),
            walk: Vec::new(),
            stacking: Default::default(),
            by_js: Vec::new(),
            classes: ops::Classes::default(),
            events: Vec::new(),
            data_dirty: false,
            data_dirty_nodes: Vec::new(),
            data_dirty_subtrees: Vec::new(),
            rtl: false,
            strings: Vec::new(),
            motion: crate::motion::Motion::new(),
            time: 0.0,
            last_tick_time: 0.0,
            ui_trauma: 0.0,
            ui_shake_phase: 0.0,
            feel_moving: false,
            has_char_fx: false,
            shown: Vec::new(),
            leaving: Vec::new(),
            entering: Vec::new(),
            cascade: (f64::NAN, Vec::new()),
            counts: Vec::new(),
            glides: Vec::new(),
            gone: Vec::new(),
            input: input::Input::new(),
            last_pointer: (f32::NAN, f32::NAN, 0),
            paints: 0,
            caret_blink: true,
            effects: Default::default(),
            tone_colors: Default::default(),
            scroll_bounds_memo: Default::default(),
            named_els: Default::default(),
            missing: Vec::new(),
            warnings: Vec::new(),
            warned_layers: Vec::new(),
            cover: None,
            vcursor: Default::default(),
            cursor_theme: vcursor::Theme::default(),
            paras: Vec::new(),
            para_box_roots: Vec::new(),
            composing: false,
            warned_paras: Vec::new(),
            select: None,
            select_press: None,
        }
    }

    pub fn len(&self) -> usize {
        self.els.len()
    }

    pub fn is_empty(&self) -> bool {
        self.els.is_empty()
    }

    /// `e`'s box image's source: a texture handle's number ("" none).
    fn set_src(&mut self, e: u32, src: &str) {
        let props = self.els[e as usize].image.get_or_insert_with(|| {
            Box::new(ImageProps {
                handle: f64::NAN,
                ..Default::default()
            })
        });
        props.handle = src.trim().parse::<f64>().unwrap_or(f64::NAN);
        self.paint = true;
    }

    /// Direct `<View frame={{ ... }} />` prop: parses JSON nine-slice / three-slice
    /// parameters directly onto the element without requiring a pack `nine-*` slot.
    fn set_frame(&mut self, e: u32, value: &str) {
        fn parse_insets(v: &serde_json::Value) -> Option<[f32; 4]> {
            if let Some(n) = v.as_f64() {
                let f = n as f32;
                return Some([f, f, f, f]);
            }
            let arr = v.as_array()?;
            match arr.len() {
                1 => {
                    let f = arr[0].as_f64()? as f32;
                    Some([f, f, f, f])
                }
                2 => {
                    let v = arr[0].as_f64()? as f32;
                    let h = arr[1].as_f64()? as f32;
                    Some([v, h, v, h])
                }
                4 => Some([
                    arr[0].as_f64()? as f32,
                    arr[1].as_f64()? as f32,
                    arr[2].as_f64()? as f32,
                    arr[3].as_f64()? as f32,
                ]),
                _ => None,
            }
        }

        let trimmed = value.trim();
        if trimmed.is_empty() {
            if let Some(props) = self.els[e as usize].image.as_deref_mut() {
                props.frame = None;
                props.handle = f64::NAN;
            }
            self.restyle(e);
            return;
        }
        let Ok(obj) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            return;
        };
        let handle = obj
            .get("src")
            .and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
            })
            .unwrap_or(f64::NAN);
        let slice_insets = obj.get("slice").and_then(parse_insets).unwrap_or([0.0; 4]);
        let width_insets = obj.get("width").and_then(parse_insets).unwrap_or([0.0; 4]);
        let fill = obj.get("fill").and_then(|v| v.as_bool()).unwrap_or(false);
        let tile = obj.get("tile").and_then(|v| v.as_bool()).unwrap_or(false);
        let tint = if obj.get("tint").and_then(|v| v.as_bool()).unwrap_or(false) {
            crate::record::Tint::Ink
        } else {
            crate::record::Tint::Own
        };
        let mode = match obj.get("mode").and_then(|v| v.as_str()) {
            Some("three-center") => crate::pack::FrameMode::ThreeCenter,
            Some("stretch") => crate::pack::FrameMode::Stretch,
            _ => crate::pack::FrameMode::Nine,
        };
        let layer = match obj.get("layer").and_then(|v| v.as_str()) {
            Some("under") => crate::pack::FrameLayer::Under,
            Some("over") => crate::pack::FrameLayer::Over,
            _ if !fill && mode == crate::pack::FrameMode::Nine => crate::pack::FrameLayer::Over,
            _ => crate::pack::FrameLayer::Under,
        };
        let content_inset = obj
            .get("contentInset")
            .and_then(parse_insets)
            .unwrap_or(width_insets);
        let fill_inset = obj
            .get("fillInset")
            .and_then(parse_insets)
            .unwrap_or([0.0; 4]);
        let center_width = obj
            .get("centerWidth")
            .and_then(|v| v.as_f64())
            .map(|n| n as f32)
            .unwrap_or(0.0);

        let frame = crate::record::Slice {
            texture: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            slice: slice_insets,
            width: width_insets,
            fill,
            tile,
            tint,
            wipe: 1.0,
            wipe_start: 0.0,
            wipe_ccw: false,
            wipe_round: false,
            size: [0.0; 2],
            mode,
            layer,
            content_inset,
            fill_inset,
            center_width,
        };

        let props = self.els[e as usize].image.get_or_insert_with(|| {
            Box::new(ImageProps {
                handle: f64::NAN,
                ..Default::default()
            })
        });
        props.handle = handle;
        props.frame = Some(frame);
        self.restyle(e);
    }

    /// The surface's size changed: the next frame lays out and paints
    /// again. A record that depends on the size class is the resolver's,
    /// which the host replaces when the class moves.
    pub fn resize(&mut self, width: f32, height: f32) {
        if self.size != (width, height) {
            self.size = (width, height);
            self.paint = true;
        }
    }

    /// Device safe-area (`safe`, read by `env(safe-area-inset-*)` and `*-safe-*`)
    /// and HUD-band (`hud`, read by `env(hud-inset-*)` and `*-hud-*`) insets on
    /// the tree's surface (top, right, bottom, left). A change lays elements
    /// that read them out again.
    pub fn set_insets(&mut self, safe: [f32; 4], hud: [f32; 4]) {
        if self.safe_insets == safe && self.hud_insets == hud {
            return;
        }
        self.safe_insets = safe;
        self.hud_insets = hud;
        for e in 0..self.els.len() as u32 {
            let el = &self.els[e as usize];
            if !el.dead && el.record.has_safe() {
                self.inherit(e);
            }
        }
        self.paint = true;
    }

    /// Tree-wide density mode (`"compact"`, `"comfortable"`, `"touch"`, `"pad"`),
    /// exposed to `data-density-<name>:` variants across the tree.
    pub fn set_density(&mut self, density: Option<&str>) {
        if self.density.as_deref() == density {
            return;
        }
        self.density = density.map(Box::from);
        self.data_dirty = true;
        self.paint = true;
    }

    /// Updates whether the player is currently navigating with a gamepad. When
    /// `density` is `Auto` (`None`), gamepad input automatically activates
    /// `data-density-pad:` across the tree.
    pub fn set_gamepad(&mut self, pad: bool) {
        if self.auto_pad == pad {
            return;
        }
        self.auto_pad = pad;
        if self.density.is_none() {
            self.data_dirty = true;
            self.paint = true;
        }
    }

    /// Shares the resolver's dynamic container-query breakpoints so `@container`
    /// widths quantize cleanly to exact query thresholds.
    pub fn set_container_thresholds(
        &mut self,
        thresholds: std::rc::Rc<std::cell::RefCell<Vec<f32>>>,
    ) {
        self.container_thresholds = thresholds;
    }

    /// Quantizes a measured container width to the largest known threshold `<= w`,
    /// guaranteeing exact match equivalence for every `min` (`w >= t`) and `max`
    /// (`w < t`) container query while bounding data-context cache entries.
    fn quantize_container(&self, w: f32) -> f32 {
        // Default Tailwind + Origin Engine measure thresholds.
        const BASE: [f32; 20] = [
            200.0, 256.0, 280.0, 288.0, 320.0, 360.0, 384.0, 420.0, 448.0, 512.0, 560.0, 576.0,
            672.0, 720.0, 768.0, 896.0, 960.0, 1024.0, 1152.0, 1280.0,
        ];
        let mut best = 0.0f32;
        for &t in &BASE {
            if t <= w && t > best {
                best = t;
            }
        }
        for &t in self.container_thresholds.borrow().iter() {
            if t <= w && t > best {
                best = t;
            }
        }
        best
    }

    /// Updates quantized content-box widths and heights of live `@container`
    /// nodes after layout. Returns `true` when any container crossed a
    /// breakpoint threshold without oscillating back to a previously visited
    /// size in the same measure pass.
    fn sync_containers(&mut self, visited: &mut Vec<(u32, f32, f32)>) -> bool {
        let mut changed = false;
        let mut i = 0;
        while i < self.containers.len() {
            let e = self.containers[i];
            let el = &self.els[e as usize];
            if el.dead || !self.classes.has_container(el.class) {
                self.containers.swap_remove(i);
                continue;
            }
            let b = self.arena.box_of(el.node);
            let content_w = (b.w - b.inset[0] - b.inset[2]).max(0.0);
            let content_h = (b.h - b.inset[1] - b.inset[3]).max(0.0);
            let qw = self.quantize_container(content_w);
            let qh = self.quantize_container(content_h);
            let prev_w = self.els[e as usize].container_w;
            let prev_h = self.els[e as usize].container_h;
            if prev_w != qw || prev_h != qh {
                // Guard against cyclic `w-fit` author rules oscillating between two sizes.
                if visited
                    .iter()
                    .any(|&(id, vw, vh)| id == e && vw == qw && vh == qh)
                {
                    i += 1;
                    continue;
                }
                if prev_w >= 0.0 {
                    visited.push((e, prev_w, prev_h));
                }
                self.els[e as usize].container_w = qw;
                self.els[e as usize].container_h = qh;
                self.mark_data_subtree(e);
                changed = true;
            }
            i += 1;
        }
        changed
    }

    /// Whether the tree's motion is still on its way to rest as of the
    /// last frame ([`crate::motion::Motion::settling`]): what a capture
    /// waits out before it judges a frame.
    pub fn settling(&self) -> bool {
        self.motion.settling()
            || !self.counts.is_empty()
            || self.ui_trauma > 1e-4
            || self.feel_moving
    }

    /// The characters laid-out text drew that no face has, since the last
    /// call: a frame that found none allocates nothing.
    pub fn take_missing(&mut self) -> Vec<char> {
        std::mem::take(&mut self.missing)
    }

    /// What the paint could not draw as asked since the last call (a
    /// filter past the frame's layers), for the host's log.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// Device pixels a CSS px of the surface: glyphs raster at their
    /// drawn size, on its pixels.
    pub fn set_scale(&mut self, scale: f32) {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        if self.scale != scale {
            self.scale = scale;
            self.paint = true;
        }
    }

    /// The player's text size (`UiDesc.textScale`): every text's font
    /// size, and its line height and spacing with it, times `scale`. A
    /// change lays every text out again.
    pub fn set_text_scale(&mut self, scale: f32) {
        if self.text_scale == scale {
            return;
        }
        self.text_scale = scale;
        for e in 0..self.els.len() as u32 {
            if self.els[e as usize].dead {
                continue;
            }
            let has_leaf = self.els[e as usize].leaf.is_some();
            let inline = self.els[e as usize].inline != NONE;
            let has_glyph = self
                .input
                .per(e)
                .is_some_and(|p| p.art != 0 && !p.glyph.is_empty());
            if has_leaf || has_glyph {
                self.inherit(e);
            }
            if inline {
                // A paragraph's spans and inline icon/image em-squares depend on text_scale.
                self.para_touch(e);
            }
        }
        self.paint = true;
    }

    /// The paragraph direction and the locale (BCP 47) texts are laid out
    /// in: the base direction of each, its `locl` forms and the faces its
    /// characters fall back to. A change lays every text out again.
    pub fn set_writing(&mut self, direction: Direction, locale: &str) {
        self.rtl = direction == Direction::Rtl;
        if self.texts.set_writing(direction, locale) {
            self.arena.remeasure();
            self.paint = true;
        }
    }

    /// Lays out what changed and paints. Texts are laid out from `fonts`
    /// and their glyphs rastered into `atlas`; `icons` draws icons.
    pub fn frame(&mut self, fonts: &mut Collection, atlas: &mut Atlas, icons: &IconAtlas) -> Frame {
        let (laid_out, painted) = self.present(fonts, atlas, icons);
        Frame { laid_out, painted }
    }

    /// The UI tick's time in seconds (unscaled: a paused game's menus
    /// still move) and the player's reduced-motion setting, which the next
    /// [`Tree::present`] samples motion at. Never a wall clock.
    pub fn set_time(&mut self, t: f64, reduced_motion: bool) {
        self.time = t;
        self.motion.set_reduced_motion(reduced_motion);
        // Purely decorative effects stop requesting frames while reduced.
        self.paint |= self.effects.reduced != reduced_motion;
        self.effects.reduced = reduced_motion;
        self.rest();
    }

    /// Resolve dirty layout without painting or advancing motion. A host can
    /// deliver layout events and settle their resulting ops before a frame.
    pub fn measure(&mut self, fonts: &mut Collection) -> bool {
        self.refresh_data();
        let (w, h) = self.size;
        if self.faces != Some(fonts.revision()) {
            self.faces = Some(fonts.revision());
            self.arena.remeasure();
            self.paint = true;
        }
        self.compose_paras();
        let texts = &mut self.texts;
        let mut laid_out = self.arena.layout(w, h, &mut |id, t, run, avail| {
            texts.measure(fonts, id, t, run, avail)
        });
        // Settle paragraphs containing inline `Kind::Box` children whose Taffy
        // box dimensions were just measured (bounded to 2 passes).
        for _ in 0..2 {
            if !laid_out || !self.sync_para_boxes() {
                break;
            }
            self.compose_paras();
            let texts = &mut self.texts;
            self.arena.layout(w, h, &mut |id, t, run, avail| {
                texts.measure(fonts, id, t, run, avail)
            });
            laid_out = true;
        }
        // A parent query can resize a nested query container. Settle all
        // levels before paint, bounded by the number of query containers;
        // cyclic author rules cannot spin forever.
        let mut visited_containers = Vec::new();
        for _ in 0..self.containers.len() {
            if !laid_out || !self.sync_containers(&mut visited_containers) {
                break;
            }
            self.refresh_data();
            self.compose_paras();
            let texts = &mut self.texts;
            self.arena.layout(w, h, &mut |id, t, run, avail| {
                texts.measure(fonts, id, t, run, avail)
            });
            laid_out = true;
        }
        if laid_out {
            self.settle_shrinks(fonts);
            self.clamp_scrolls();
        }
        // A scroll bar's thumb fits its scroller's share shown, and
        // `data-overflow-x/y` may reserve scrollbar gutter padding on the
        // document: settle both before paint.
        let laid_out = if laid_out && (self.fit_thumbs() || self.has_data_dirty()) {
            self.refresh_data();
            self.compose_paras();
            let texts = &mut self.texts;
            self.arena.layout(w, h, &mut |id, t, run, avail| {
                texts.measure(fonts, id, t, run, avail)
            });
            self.clamp_scrolls();
            if self.fit_thumbs() {
                let texts = &mut self.texts;
                self.arena.layout(w, h, &mut |id, t, run, avail| {
                    texts.measure(fonts, id, t, run, avail)
                });
                self.clamp_scrolls();
            }
            true
        } else {
            laid_out
        };
        self.paint |= laid_out;
        laid_out
    }

    /// Settles anchors, flushes any `data-edge-*` / `data-side-*` changes
    /// before paint (zero 1-frame arrow lag), and runs at most one bounded
    /// layout pass when floating constraints (`matchTriggerWidth` /
    /// `availableSize`) or edge-arrow styles resize an anchored node.
    fn settle_and_refresh_anchors(&mut self, fonts: &mut Collection) -> bool {
        self.settle_anchors();
        let mut relaid = false;
        if self.has_data_dirty() {
            self.refresh_data();
            self.paint = true;
        }
        if self.arena.is_dirty() {
            let (w, h) = self.size;
            self.compose_paras();
            let texts = &mut self.texts;
            if self.arena.layout(w, h, &mut |id, t, run, avail| {
                texts.measure(fonts, id, t, run, avail)
            }) {
                self.clamp_scrolls();
                if self.fit_thumbs() || self.has_data_dirty() {
                    self.refresh_data();
                    self.compose_paras();
                    let texts = &mut self.texts;
                    self.arena.layout(w, h, &mut |id, t, run, avail| {
                        texts.measure(fonts, id, t, run, avail)
                    });
                    self.clamp_scrolls();
                    if self.fit_thumbs() {
                        let texts = &mut self.texts;
                        self.arena.layout(w, h, &mut |id, t, run, avail| {
                            texts.measure(fonts, id, t, run, avail)
                        });
                        self.clamp_scrolls();
                    }
                }
                let arena = &self.arena;
                self.motion.relayout(|n| arena.box_of(n));
                self.settle_anchors();
                if self.has_data_dirty() {
                    self.refresh_data();
                }
                self.paint = true;
                relaid = true;
            }
        }
        relaid
    }

    /// Samples motion at the tick's time, lays out what is dirty and paints
    /// again when anything changed or moves (only the transform and
    /// opacity tables, when that is all that moved): whether it laid out,
    /// and whether it painted.
    pub fn present(
        &mut self,
        fonts: &mut Collection,
        atlas: &mut Atlas,
        icons: &IconAtlas,
    ) -> (bool, bool) {
        for e in self.entering.drain(..) {
            self.els[e as usize].entering = None;
        }
        // Input since the last batch may have changed a group's states.
        self.refresh_data();
        let dt = if self.last_tick_time > 0.0 || self.time > 0.0 {
            (self.time - self.last_tick_time).clamp(0.0, 0.1) as f32
        } else {
            0.0
        };
        self.last_tick_time = self.time;
        let reduced = self.motion.reduced();
        let mut trauma_moving = false;
        if reduced {
            if self.ui_trauma > 0.0 {
                self.ui_trauma = 0.0;
                trauma_moving = true;
            }
        } else if self.ui_trauma > 0.0 {
            self.ui_shake_phase += dt.max(1.0 / 60.0);
            self.ui_trauma = (self.ui_trauma - dt * 1.8).max(0.0);
            trauma_moving = true;
        }
        let mut feel_moving = false;
        let damp = if dt > 0.0 {
            1.0 - og_core::math::exp(-dt * 14.0)
        } else {
            0.25
        };
        for (i, per) in self.input.per.iter_mut().enumerate() {
            let target = if reduced || self.els.get(i).is_none_or(|el| el.dead) {
                [0.0, 0.0]
            } else {
                per.hover_offset
            };
            let dx = target[0] - per.feel_offset[0];
            let dy = target[1] - per.feel_offset[1];
            if dx.abs() > 1e-3 || dy.abs() > 1e-3 {
                if reduced {
                    per.feel_offset = [0.0, 0.0];
                } else {
                    per.feel_offset[0] += dx * damp;
                    per.feel_offset[1] += dy * damp;
                    if (target[0] - per.feel_offset[0]).abs() <= 1e-3 {
                        per.feel_offset[0] = target[0];
                    }
                    if (target[1] - per.feel_offset[1]).abs() <= 1e-3 {
                        per.feel_offset[1] = target[1];
                    }
                }
                feel_moving = true;
            } else if per.feel_offset != target {
                per.feel_offset = target;
                feel_moving = true;
            }
        }
        self.feel_moving = feel_moving;
        let moving =
            self.motion.tick_at(self.time) | !self.counts.is_empty() | trauma_moving | feel_moving;
        self.roll();
        self.settle_exits();
        let mut laid_out = self.measure(fonts);
        if !laid_out
            && self.els.iter().any(|el| {
                !el.dead && (el.pending_scroll[0].is_some() || el.pending_scroll[1].is_some())
            })
        {
            self.clamp_scrolls();
        }
        self.keep_row();
        let (w, h) = self.size;
        // A box that moved slides there when it transitions its layout.
        let arena = &self.arena;
        self.motion.relayout(|n| arena.box_of(n));
        if !self.anchored.is_empty() {
            laid_out |= self.settle_and_refresh_anchors(fonts);
        }
        // A spotlight's `data-lit` follows whether its node shows; what
        // its classes and its group's read of it change lays out again.
        if !self.spotlights.is_empty() && self.mark_lit() {
            self.refresh_data();
            let texts = &mut self.texts;
            if self.arena.layout(w, h, &mut |id, t, run, avail| {
                texts.measure(fonts, id, t, run, avail)
            }) {
                self.clamp_scrolls();
                laid_out = true;
            }
            let arena = &self.arena;
            self.motion.relayout(|n| arena.box_of(n));
            if !self.anchored.is_empty() {
                laid_out |= self.settle_and_refresh_anchors(fonts);
            }
            self.paint = true;
        }
        // A focused `<Input>` blinks its caret at 1 Hz (unless reduced motion
        // or IME composition holds it steady): repaint on phase changes.
        if let Some(e) = self.editing() {
            let p = &self.input.per[e as usize];
            let on = self.effects.reduced
                || !p.composing.is_empty()
                || ((self.time - p.caret_at).max(0.0) % 1.0) < 0.53;
            if on != self.caret_blink {
                self.caret_blink = on;
                self.paint = true;
            }
        }
        // Synchronize modal visibility & focus BEFORE repainting so opening/closing
        // a modal triggers at most ONE `repaint()` per frame (never double-repaints).
        if !self.input.modals.is_empty()
            || !self.input.modal_els.is_empty()
            || self.input.focus_lost.is_some()
        {
            self.prepare_modal_visibility();
            self.sync_modals();
            if self.has_data_dirty() {
                self.refresh_data();
            }
        }
        // An `<Effect>` or kinetic `charFx` text paints every frame.
        let direct_moving = self.direct_xf_dirty || self.anchor_xf_dirty;
        self.direct_xf_dirty = false;
        self.anchor_xf_dirty = false;
        let painted = laid_out
            || self.paint
            || moving
            || direct_moving
            || self.effects.live
            || self.has_char_fx;
        if painted {
            // What moved is transforms and opacities alone: their tables
            // change, and what was drawn stays.
            let retabled = !laid_out
                && !self.paint
                && !self.effects.live
                && !self.has_char_fx
                && self.counts.is_empty()
                && !self.motion.restyled()
                && self.retable();
            self.effects.live = false;
            self.paint = false;
            if retabled {
                for &plot in &self.plots {
                    atlas.touch(plot);
                }
            } else {
                self.repaint(fonts, atlas, icons);
            }
            self.paints += 1;
            let drawn = self.drawn_boxes();
            self.sem.set_drawn(drawn);
        } else {
            for &plot in &self.plots {
                atlas.touch(plot);
            }
        }
        (laid_out, painted)
    }

    /// Paints what was presented last again with every glyph its texts wait
    /// for, and when the images' textures changed since (`images`), for a
    /// picture that is kept: a text that begins to scale sharpens over the
    /// frames that follow, and a capture has none. No time passes. False
    /// when nothing waited.
    pub fn settle(
        &mut self,
        images: bool,
        fonts: &mut Collection,
        atlas: &mut Atlas,
        icons: &IconAtlas,
    ) -> bool {
        // Ops since then are the next frame's.
        if !(self.unfinished || images) || self.arena.is_dirty() {
            return false;
        }
        self.texts.whole = true;
        self.paint = false;
        self.repaint(fonts, atlas, icons);
        self.texts.whole = false;
        self.paints += 1;
        true
    }

    /// Computes live visibility for active/declared modal roots directly from layout &
    /// element state before `sync_modals()`, eliminating post-repaint double `repaint()`.
    fn prepare_modal_visibility(&mut self) {
        if self.abs.len() < self.els.len() {
            self.abs.resize(self.els.len(), (0.0, 0.0, false, [0.0; 4]));
        }
        if self.shown.len() < self.els.len() {
            let unseen = Shown {
                alpha: f32::NAN,
                ..self.top()
            };
            self.shown.resize(self.els.len(), unseen);
        }
        let check = |tree: &Tree, mut e: u32| -> (bool, bool) {
            let mut out = false;
            while e != NONE {
                let el = &tree.els[e as usize];
                if el.dead
                    || el.hidden != 0
                    || el.record.hidden
                    || el.record.layout.display() == taffy::Display::None
                {
                    return (false, true);
                }
                let s = tree.motion.skin(el.node, &el.record.skin);
                if s.opacity * el.direct_xf.opacity <= 0.0 {
                    return (false, out);
                }
                if tree.motion.exiting(el.node) || tree.leaving.iter().any(|l| l.0 == e) {
                    out = true;
                }
                let parent = el.parent;
                if parent == NONE && !tree.arena.children(0).contains(&el.node) {
                    return (false, out);
                }
                e = parent;
            }
            (true, out)
        };
        let mut targets: Vec<u32> = self.input.modal_els.clone();
        for &(m, _) in &self.input.modals {
            if !targets.contains(&m) {
                targets.push(m);
            }
        }
        for m in targets {
            let (vis, out) = check(self, m);
            self.abs[m as usize].2 = vis;
            self.shown[m as usize].out = out;
        }
    }

    /// This frame's screen transition cover (`None`: none), drawn over
    /// everything; `reduced` motion draws it as a fade.
    pub fn set_cover(&mut self, cover: Option<crate::cover::Cover>, reduced: bool) {
        let cover = cover.map(|c| (c, reduced));
        if self.cover != cover {
            self.cover = cover;
            self.paint = true;
        }
    }
}

/// A ruby annotation's size, of its base's (CSS Ruby's UA style, 50 %).
pub(crate) const RUBY: f32 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classes::{Classes, Env};
    use og_api::wire::{UiCreateOp, UiHostTag, UiInsertOp, UiListenOp, UiOp, UiPropOp, UiTextOp};

    fn test_tree() -> Tree {
        let mut tree = Tree::new();
        tree.resize(800.0, 600.0);
        let (classes, _) = Classes::new(None).unwrap();
        tree.set_resolver(Box::new(ClassesResolver::new(
            classes,
            Env {
                window: [800.0, 600.0],
                ..Env::default()
            },
        )));
        tree
    }

    fn test_fonts() -> Collection {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../templates/fonts/latin/assets/fonts/latin/NotoSans-Latin.ttf"
        );
        let mut fonts = Collection::new();
        let face = fonts
            .add(std::sync::Arc::new(std::fs::read(path).unwrap()))
            .unwrap();
        let family = format!("\"{}\"", fonts.family_name(face).unwrap());
        fonts.set_generic(og_text::fonts::GenericFamily::SansSerif, &family);
        fonts
    }

    #[test]
    fn engine_primitives_end_to_end_contract() {
        let mut tree = test_tree();
        let mut fonts = test_fonts();
        let mut atlas = Atlas::default();
        let icons = IconAtlas::default();

        // 1. Solid & Border radial wipe + theme-aware mark_tint (`uv` carries border colour).
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 1,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 1,
                text: "w-20 h-20 bg-[#112233] border-2 border-[#f5c542] surface-filigree".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 1,
                name: "wipe".into(),
                value: "0.75".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 1,
                name: "wipeStart".into(),
                value: "0.5".into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 1,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
        let solid = tree
            .drawn
            .quads
            .iter()
            .find(|q| q.kind == og_draw::paint::PaintKind::Solid as u32)
            .expect("solid quad");
        assert!((solid.wipe[0] - 0.25).abs() < 1e-4, "solid radial wipe");
        assert!((solid.wipe[1] - 0.5).abs() < 1e-4, "solid wipe start");
        assert!(
            solid.uv[3] > 0.5,
            "surface-filigree carries border tint in uv"
        );
        let border = tree
            .drawn
            .quads
            .iter()
            .find(|q| q.kind == og_draw::paint::PaintKind::Border as u32)
            .expect("border quad");
        assert!((border.wipe[0] - 0.25).abs() < 1e-4, "border arc wipe");

        // 2. Prop-driven one-shot `cue` + `cueKey`: silent on initial 0, fires on 1.
        tree.apply(&[
            UiOp::SetProp(UiPropOp {
                id: 1,
                name: "cue".into(),
                value: "shake".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 1,
                name: "cueKey".into(),
                value: "0".into(),
            }),
        ])
        .unwrap();
        assert!(!tree.settling(), "cueKey=0 stays silent");
        tree.apply(&[UiOp::SetProp(UiPropOp {
            id: 1,
            name: "cueKey".into(),
            value: "1".into(),
        })])
        .unwrap();
        assert!(tree.settling(), "cueKey=1 fires shake cue");
        tree.set_time(0.0, false);
        tree.present(&mut fonts, &mut atlas, &icons);
        tree.set_time(0.5, false);
        tree.present(&mut fonts, &mut atlas, &icons);
        assert!(!tree.settling(), "one-shot cue settles cleanly");

        // 3. Parley inline `Kind::Box` inside `<Text>` with zero warning.
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 10,
                tag: UiHostTag::Text,
            }),
            UiOp::SetClass(UiTextOp {
                id: 10,
                text: "w-48 text-[#ffffff]".into(),
            }),
            UiOp::CreateText(UiTextOp {
                id: 11,
                text: "Deal ".into(),
            }),
            UiOp::Create(UiCreateOp {
                id: 12,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 12,
                text: "px-2 py-1 bg-[#ff0000]".into(),
            }),
            UiOp::Create(UiCreateOp {
                id: 13,
                tag: UiHostTag::Text,
            }),
            UiOp::CreateText(UiTextOp {
                id: 14,
                text: "25".into(),
            }),
            UiOp::CreateText(UiTextOp {
                id: 15,
                text: ".".into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 13,
                child: 14,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 12,
                child: 13,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 10,
                child: 11,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 10,
                child: 12,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 10,
                child: 15,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 10,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
        assert!(
            tree.take_warnings().is_empty(),
            "inline View inside Text must not warn or break paragraph"
        );
        let p_el = tree.by_js[10];
        let b_el = tree.by_js[12];
        assert!(
            tree.els[p_el as usize].para.is_some(),
            "Text stays a paragraph"
        );
        assert_eq!(
            tree.els[b_el as usize].inline, p_el,
            "View is inline in Text"
        );
        let leaf = tree.els[p_el as usize].leaf.unwrap();
        let rb = tree
            .texts
            .rich_box_size(leaf, b_el)
            .expect("RichBox synced");
        let taffy_b = tree.arena.box_of(tree.els[b_el as usize].node);
        assert!(
            (rb[0] - taffy_b.w).abs() < 0.1 && rb[0] >= 16.0,
            "RichBox width matches Taffy-measured inline pill: {rb:?} vs {:?}",
            [taffy_b.w, taffy_b.h]
        );

        // 4. Compact suffix rolling (`999` -> `1.2K`) rolls smoothly instead of jumping.
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 20,
                tag: UiHostTag::Text,
            }),
            UiOp::SetClass(UiTextOp {
                id: 20,
                text: "transition-count duration-500".into(),
            }),
            UiOp::CreateText(UiTextOp {
                id: 21,
                text: "999".into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 20,
                child: 21,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 20,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.set_time(1.0, false);
        tree.present(&mut fonts, &mut atlas, &icons);
        tree.apply(&[UiOp::SetText(UiTextOp {
            id: 21,
            text: "1.2K".into(),
        })])
        .unwrap();
        assert!(!tree.counts.is_empty(), "999 -> 1.2K must roll, not jump");
        tree.set_time(1.10, false);
        tree.present(&mut fonts, &mut atlas, &icons);
        let mid_text = tree
            .arena
            .text_of(tree.els[tree.by_js[21] as usize].leaf.unwrap())
            .unwrap();
        assert!(
            mid_text == "1.0K" || mid_text == "1.1K",
            "mid-roll compact text: {mid_text}"
        );

        // 5. `dropAccept` filtering + continuous offscreen `edgeRotate`.
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 30,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 30,
                text: "absolute left-0 top-0 w-10 h-10".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 30,
                name: "draggable".into(),
                value: "potion:hp".into(),
            }),
            UiOp::Create(UiCreateOp {
                id: 31,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 31,
                text: "absolute left-20 top-0 w-10 h-10".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 31,
                name: "dropTarget".into(),
                value: "weapon-slot".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 31,
                name: "dropAccept".into(),
                value: "weapon".into(),
            }),
            UiOp::Listen(UiListenOp {
                id: 31,
                event: OpEvent::Drop,
                on: true,
            }),
            UiOp::Create(UiCreateOp {
                id: 32,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 32,
                text: "absolute left-40 top-0 w-10 h-10".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 32,
                name: "dropTarget".into(),
                value: "belt-slot".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 32,
                name: "dropAccept".into(),
                value: "potion".into(),
            }),
            UiOp::Listen(UiListenOp {
                id: 32,
                event: OpEvent::Drop,
                on: true,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 30,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 31,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 32,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
        assert!(!tree.accepts_drop(tree.by_js[31], tree.by_js[30]));
        assert!(tree.accepts_drop(tree.by_js[32], tree.by_js[30]));

        // Edge-clamped anchor computes continuous bearing angle (target due right => +PI/2).
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 40,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 40,
                text: "w-8 h-8".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 40,
                name: "anchor".into(),
                value: "1,0,0".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 40,
                name: "clamp".into(),
                value: "edge".into(),
            }),
            UiOp::Create(UiCreateOp {
                id: 41,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 41,
                text: "w-4 h-4 bg-[#ffffff]".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 41,
                name: "edgeRotate".into(),
                value: "true".into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 40,
                child: 41,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 40,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.place_anchors(|_, _, _| {
            Some(Sighting {
                at: [1200.0, 300.0],
                depth: 10.0,
                behind: false,
                occluded: false,
                ..Default::default()
            })
        });
        tree.present(&mut fonts, &mut atlas, &icons);
        let angle = tree
            .anchor_edge_angle(tree.by_js[41])
            .expect("clamped edge angle");
        assert!(
            (angle - std::f32::consts::FRAC_PI_2).abs() < 0.05,
            "target due right should yield +PI/2 bearing, got {angle}"
        );

        // 6. `text-fit` binary-search auto-shrink fits long text inside narrow box.
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 50,
                tag: UiHostTag::Text,
            }),
            UiOp::SetClass(UiTextOp {
                id: 50,
                text: "w-[72px] text-[24px] whitespace-nowrap text-fit".into(),
            }),
            UiOp::CreateText(UiTextOp {
                id: 51,
                text: "LEGENDARY".into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 50,
                child: 51,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 50,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
        let fit_leaf = tree.els[tree.by_js[51] as usize].leaf.unwrap();
        let leaf = tree.texts.leaf(fit_leaf).expect("fitted leaf");
        assert!(
            leaf.size() < 24.0 && leaf.size() >= 9.0,
            "text-fit must shrink font size between floor and base: {}",
            leaf.size()
        );
        assert!(
            leaf.width() <= 73.0,
            "shrunk text fits within 72px container: width={}",
            leaf.width()
        );
        let fitted_before = leaf.size();
        // Taffy `Avail::Min` probe must not clobber the leaf's fitted scale.
        let (_, run) = tree.arena.text_run(fit_leaf).clone().unwrap();
        let _ = tree.texts.measure(
            &mut fonts,
            fit_leaf,
            "LEGENDARY",
            &run,
            crate::arena::Avail::Min,
        );
        assert_eq!(
            tree.texts.leaf(fit_leaf).unwrap().size(),
            fitted_before,
            "Avail::Min probe must preserve fitted size"
        );

        // 7. `CueFlash` brightens gradient stops and `cueKey` gates re-fires.
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 60,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 60,
                text: "w-20 h-10 bg-linear-to-r from-[#202020] to-[#404040]".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 60,
                name: "cue".into(),
                value: "flash".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 60,
                name: "cueKey".into(),
                value: "1".into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 60,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.motion.tick_at(0.1);
        let node60 = tree.els[tree.by_js[60] as usize].node;
        let base_grad = tree.els[tree.by_js[60] as usize]
            .record
            .skin
            .gradient
            .unwrap();
        let flashed_grad = tree
            .motion
            .skin(node60, &tree.els[tree.by_js[60] as usize].record.skin)
            .gradient
            .unwrap();
        assert!(
            flashed_grad.stops[0].1[0] > base_grad.stops[0].1[0],
            "CueFlash must brighten gradient stop 0"
        );
        // Settle the flash, then change `cue` while keeping `cueKey="1"`: must NOT re-fire.
        tree.motion.tick_at(1.0);
        assert!(!tree.motion.settling());
        tree.apply(&[UiOp::SetProp(UiPropOp {
            id: 60,
            name: "cue".into(),
            value: "shake".into(),
        })])
        .unwrap();
        assert!(
            !tree.motion.settling(),
            "changing cue while cueKey is unchanged must not spuriously re-fire"
        );
    }

    #[test]
    fn phase_b2_mechanisms() {
        use og_api::wire::{
            UiCreateOp, UiInsertOp, UiListenOp, UiOp, UiPointsOp, UiPropOp, UiTextOp,
        };
        use og_draw::paint::{BORDER_WIPE_ROUND, PaintKind};

        let mut tree = test_tree();
        let mut fonts = test_fonts();
        let mut atlas = Atlas::default();
        let icons = IconAtlas::default();

        // 1. Real physical spring presets (`ease-spring`, `ease-snappy`, `ease-bounce`).
        let pack = crate::pack::Pack::new(&[crate::pack::Layer::default_pack()]);
        let mut classes = crate::classes::Classes::from_compiled(&pack.compiled_theme(false));
        let env = Env::default();
        for cls in [
            "transition ease-spring",
            "transition ease-snappy",
            "transition ease-bounce",
        ] {
            let r = classes.record(cls, &env);
            assert!(
                matches!(r.motion.ease, crate::motion::Ease::Spring { .. }),
                "{cls} must resolve to a real physical Spring, got {:?}",
                r.motion.ease
            );
        }

        // 2. `translate-z-*` + `backface-hidden` culling + `wipeRound` + dashed `<Line>`.
        tree.apply(&[
            UiOp::Create(UiCreateOp { id: 1, tag: UiHostTag::View }),
            UiOp::SetClass(UiTextOp {
                id: 1,
                text: "w-16 h-16 rounded-full border-4 border-white".into(),
            }),
            UiOp::SetProp(UiPropOp { id: 1, name: "wipe".into(), value: "0.5".into() }),
            UiOp::SetProp(UiPropOp { id: 1, name: "wipeRound".into(), value: "true".into() }),
            UiOp::Insert(UiInsertOp { parent: 0, child: 1, before: u32::MAX }),
            UiOp::Create(UiCreateOp { id: 2, tag: UiHostTag::View }),
            UiOp::SetClass(UiTextOp {
                id: 2,
                text: "w-20 h-20 bg-red-500 perspective-normal rotate-y-[180deg] translate-z-4 backface-hidden".into(),
            }),
            UiOp::Insert(UiInsertOp { parent: 0, child: 2, before: u32::MAX }),
            UiOp::Create(UiCreateOp { id: 3, tag: UiHostTag::Line }),
            UiOp::SetClass(UiTextOp { id: 3, text: "w-24 h-4 stroke-white stroke-2".into() }),
            UiOp::SetPoints(UiPointsOp {
                id: 3,
                points: vec![og_core::glam::Vec2::new(0.0, 2.0), og_core::glam::Vec2::new(100.0, 2.0)],
            }),
            UiOp::SetStyle(UiTextOp {
                id: 3,
                text: "stroke-dasharray: 10 10".into(),
            }),
            UiOp::Insert(UiInsertOp { parent: 0, child: 3, before: u32::MAX }),
        ])
        .unwrap();

        tree.present(&mut fonts, &mut atlas, &icons);
        assert!(
            tree.drawn
                .quads
                .iter()
                .any(|q| q.kind == PaintKind::Border as u32 && (q.b & BORDER_WIPE_ROUND) != 0),
            "wipeRound border must set BORDER_WIPE_ROUND"
        );
        // Backface-hidden 180° rotated red box must not emit any solid quad.
        assert!(
            !tree
                .drawn
                .quads
                .iter()
                .any(|q| q.kind == PaintKind::Solid as u32 && q.color[0] > 0.5 && q.color[1] < 0.2),
            "backface-hidden rotated 180deg element must be culled"
        );
        assert!(
            tree.els[tree.by_js[2] as usize]
                .record
                .skin
                .transform
                .translate_z
                > 0.0,
            "translate-z-4 must populate skin.transform.translate_z"
        );
        let line_quads = tree
            .drawn
            .quads
            .iter()
            .filter(|q| q.kind == PaintKind::Line as u32)
            .count();
        assert!(
            line_quads >= 4,
            "100px line with 10/10 dasharray must emit multiple dash quads, got {line_quads}"
        );

        // 3. Keyboard hold (`keys_held` without `"confirm"` action) & custom `holdAction`.
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 10,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 10,
                text: "w-24 h-10".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 10,
                name: "hold".into(),
                value: "0.4".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 10,
                name: "holdAction".into(),
                value: "salvage".into(),
            }),
            UiOp::Listen(UiListenOp {
                id: 10,
                event: OpEvent::Press,
                on: true,
            }),
            UiOp::Listen(UiListenOp {
                id: 10,
                event: OpEvent::Hold,
                on: true,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 10,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
        tree.set_time(1.0, false);
        let node10 = tree.els[tree.by_js[10] as usize].node;
        tree.a11y_focus(node10);
        assert!(tree.key("Enter", false, false, false, false));
        tree.set_time(1.2, false);
        tree.input_done_with(&|_| false, Some(&["Enter"]));
        let mid_events = tree.take_events();
        assert!(
            mid_events.iter().any(|ev| ev.event == OpEvent::Hold
                && ev.value.parse::<f32>().unwrap_or(0.0) > 0.4),
            "keyboard Enter hold must advance without confirm action: {mid_events:?}"
        );
        tree.set_time(1.45, false);
        tree.input_done_with(&|_| false, Some(&["Enter"]));
        let done_events = tree.take_events();
        assert!(
            done_events.iter().any(|ev| ev.event == OpEvent::Press),
            "keyboard Enter hold must complete and fire Press: {done_events:?}"
        );
        tree.key_up("Enter");

        // Trigger via custom `holdAction="salvage"`.
        tree.set_time(2.0, false);
        assert!(tree.action_from("salvage", true));
        tree.set_time(2.45, false);
        tree.input_done_with(&|a| a == "salvage", Some(&[]));
        let act_events = tree.take_events();
        assert!(
            act_events.iter().any(|ev| ev.event == OpEvent::Press),
            "custom holdAction must complete and fire Press: {act_events:?}"
        );

        // 4. `text-fit` shrinks wrapped text to fit a definite height box.
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 20,
                tag: UiHostTag::Text,
            }),
            UiOp::SetClass(UiTextOp {
                id: 20,
                text: "w-[120px] h-[28px] text-[20px] leading-[1.2] text-fit".into(),
            }),
            UiOp::CreateText(UiTextOp {
                id: 21,
                text: "A long title that wraps across lines and must shrink to fit 28px tall"
                    .into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 20,
                child: 21,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 20,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
        let leaf20 = tree.els[tree.by_js[21] as usize].leaf.unwrap();
        let l20 = tree.texts.leaf(leaf20).unwrap();
        assert!(
            l20.size() < 20.0,
            "text-fit inside definite 28px height must shrink below 20px, got {}",
            l20.size()
        );
    }
}
