//! The UI without the game runtime: og-ui-next's retained tree behind the
//! TSX renderer's op transport (`UiPatch` in, `UiPatchReply` out, the
//! engine's wire), laid out with og-text and painted into og-draw's arena,
//! which og-ui-paint's paint pass draws on a canvas ([`web`]).
//!
//! [`Preview`] is the host: it answers the surface, the resolved layout and
//! the localization as the engine does (`og_ui_viewport`, `og_ui_layout`,
//! `og_i18n_locale`, `t` and the formatters, over the cooked string tables
//! its page gives it), takes pointer, wheel, key and text input, and
//! presents a frame at a time its page gives. It has no world: no stores,
//! anchors, emitters, sounds or textures. Its classes resolve through the engine's resolver
//! ([`og_ui_next::resolver`]) over the default pack and a cooked one.

use og_api::wire::{self, UiPatch, UiPatchReply};
use og_bundle::runtime::Bundle;
use og_i18n::{BundleStrings, Localization};
use og_draw::glyphs::SharedAtlas;
use og_draw::paint::Paint;
use og_text::fonts::{Collection, FaceId, GenericFamily};
use og_ui_model::Viewport;
use og_ui_next::icons::IconAtlas;
use og_ui_next::layout::Layout;
use og_ui_next::pack::{Layer, Pack};
use og_ui_next::resolver::{self, ResolverDesc, SizeClass};
use og_ui_next::tree::Tree;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

#[cfg(target_arch = "wasm32")]
pub mod web;

/// What the page set that the engine reads of a game's `UiDesc`, its
/// locale and its player's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub dark: bool,
    /// The player's text size, 1 by default.
    pub text_scale: f32,
    pub rtl: bool,
    /// The locale texts are laid out in (BCP 47).
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            dark: true,
            text_scale: 1.0,
            rtl: false,
            language: "en".into(),
        }
    }
}

/// The pointer as it is, and what happened since the last frame.
#[derive(Default)]
struct Input {
    x: f32,
    y: f32,
    inside: bool,
    pressed: bool,
    released: bool,
    wheel: [f32; 2],
    /// Keys pressed, each with shift, ctrl, alt and meta.
    keys: Vec<(String, [bool; 4])>,
    text: String,
}

/// What the class resolver was made for.
type Resolved = (u64, Settings, bool, SizeClass, Option<[f32; 2]>, bool, bool);

pub struct Preview {
    tree: Tree,
    fonts: Collection,
    faces: Vec<FaceId>,
    atlas: SharedAtlas,
    icons: IconAtlas,
    /// The surface in CSS px, as the page reports it.
    css: Viewport,
    settings: Settings,
    /// The cooked pack over the default one, and how many were set.
    pack: Option<Layer>,
    packs: u64,
    layout: Layout,
    resolved: Option<Resolved>,
    sized: Rc<Cell<bool>>,
    widths: Vec<f32>,
    dynamic_widths: Rc<RefCell<Vec<f32>>>,
    container_widths: Rc<RefCell<Vec<f32>>>,
    input: Input,
    /// What the tree last painted, and its generation.
    paint: Paint,
    generation: u64,
    /// The string tables given and the locale the page set.
    l: Localization,
    /// The manifest the tables are checked against.
    bundle: Option<Bundle>,
}

impl Default for Preview {
    fn default() -> Self {
        Self::new()
    }
}

impl Preview {
    pub fn new() -> Preview {
        let container_widths: Rc<RefCell<Vec<f32>>> = Rc::default();
        let mut tree = Tree::new();
        tree.set_container_thresholds(container_widths.clone());
        Preview {
            tree,
            fonts: Collection::new(),
            faces: Vec::new(),
            atlas: SharedAtlas::default(),
            icons: IconAtlas::default(),
            css: Viewport::new(1280.0, 720.0),
            settings: Settings::default(),
            pack: None,
            packs: 0,
            layout: Layout::builtin_default(),
            resolved: None,
            sized: Rc::default(),
            widths: Vec::new(),
            dynamic_widths: Rc::default(),
            container_widths,
            input: Input::default(),
            paint: Paint::default(),
            generation: 0,
            l: Localization::default(),
            bundle: None,
        }
    }

    /// The surface as last set.
    pub fn css(&self) -> Viewport {
        self.css
    }

    /// The surface, CSS px: its size, density, safe area and the page's
    /// media answers.
    pub fn set_viewport(&mut self, css: Viewport) {
        self.css = css;
    }

    pub fn set_settings(&mut self, settings: Settings) {
        if settings.language != self.settings.language {
            self.l.catalog.request(&[&settings.language]);
        }
        self.settings = settings;
    }

    /// The manifest of the bundle the string tables come from
    /// (`cooked/bundle.ogb`).
    pub fn set_bundle(&mut self, manifest: &[u8]) -> Result<(), String> {
        self.bundle = Some(Bundle::from_manifest(manifest).map_err(|e| e.to_string())?);
        Ok(())
    }

    /// The cooked string table `id` (a component's, `@ui/...` for the
    /// engine's own): `t` reads it as the engine reads a component's.
    pub fn add_strings(&mut self, id: &str, bytes: &[u8]) -> Result<(), String> {
        let bundle = self
            .bundle
            .as_ref()
            .ok_or("no bundle: give its manifest before its string tables")?;
        let table = bundle.strings(id, bytes).map_err(|e| e.to_string())?;
        self.l.component_table(id, table)?;
        Ok(())
    }

    /// `og_i18n_t`: `key` translated with OGWire `args`; the key itself
    /// where no table has it.
    pub fn t(&self, key: String, args: Option<&[u8]>) -> String {
        let args = og_ui_next::wire::t_args(args);
        self.l.t(&key, &args).unwrap_or_else(|| self.l.shown(key))
    }

    /// The localization `t` and the formatters read.
    pub fn localization(&self) -> &Localization {
        &self.l
    }

    /// A cooked pack's data ([`Layer::to_bytes`]) over the default pack;
    /// `None` leaves the default alone.
    pub fn set_pack(&mut self, bytes: Option<&[u8]>) -> Result<(), String> {
        self.pack = bytes.map(Layer::from_bytes).transpose()?;
        self.packs += 1;
        Ok(())
    }

    /// A font file: texts draw from the faces in the order they came, and
    /// the text roles name the pack's families among them.
    pub fn add_font(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        let id = self.fonts.add(Arc::new(bytes))?;
        if !self.faces.contains(&id) {
            self.faces.push(id);
        }
        self.fonts.set_fallback(None, &self.faces);
        self.fonts
            .set_fallback(Some(&self.settings.language), &self.faces);
        self.set_generics();
        Ok(())
    }

    /// The generic families as the pack's roles list them, the default
    /// pack's sans ending each.
    fn set_generics(&mut self) {
        let default = Layer::default_pack();
        let family = |key: &str| {
            let own = self.pack.as_ref().and_then(|l| l.font_family(key));
            let base = default.font_family("sans").unwrap_or_default();
            own.or_else(|| default.font_family(key))
                .map_or(base.clone(), |list| format!("{list}, {base}"))
        };
        let (sans, mono, rounded, serif) = (
            family("sans"),
            family("mono"),
            family("rounded"),
            family("serif"),
        );
        self.fonts.set_generic(GenericFamily::SansSerif, &sans);
        self.fonts.set_generic(GenericFamily::Monospace, &mono);
        self.fonts.set_generic(GenericFamily::UiRounded, &rounded);
        self.fonts.set_generic(GenericFamily::Serif, &serif);
    }

    /// The og-ui unit the tree lays out in, CSS px of the surface.
    fn unit(&self) -> f32 {
        og_ui_model::surface_unit(0.0, &self.css)
    }

    /// The surface in units, as the tree lays out on it.
    fn viewport(&self) -> Viewport {
        self.css.zoomed(self.unit())
    }

    fn max_aspect(&self) -> f32 {
        self.layout
            .hud
            .max_aspect
            .unwrap_or(og_ui_model::HUD_MAX_ASPECT)
    }

    /// `og_ui_viewport`'s answer: OGWire `Viewport`.
    pub fn viewport_wire(&self) -> Vec<u8> {
        wire::encode_value(&og_ui_next::wire::viewport(
            &self.viewport(),
            self.max_aspect(),
        ))
    }

    /// `og_ui_layout`'s answer: OGWire `UiLayout`, the built-in layout
    /// resolved at the surface's breakpoint.
    pub fn layout_wire(&self) -> Vec<u8> {
        let v = self.viewport();
        let ultrawide = og_ui_next::classes::is_ultrawide(v.width, v.height);
        wire::encode_value(&og_ui_next::wire::layout(&self.layout.resolve(
            String::new(),
            v.breakpoint(),
            ultrawide,
        )))
    }

    /// `og_i18n_locale`'s answer: OGWire `LocaleInfo`. The page's writing
    /// direction stands while no table of its locale is active.
    pub fn locale_wire(&self) -> Vec<u8> {
        let mut info = og_ui_next::wire::locale_info(&self.l, Vec::new());
        if info.requested.is_empty() {
            info.requested = self.settings.language.clone();
        }
        if info.active.is_empty() {
            info.direction = if self.settings.rtl { "rtl" } else { "ltr" }.into();
        }
        wire::encode_value(&info)
    }

    /// Gives the tree the class resolver of the pack, the scheme and the
    /// surface's size class, when any of them changed.
    fn resolve(&mut self) {
        let v = self.viewport();
        let window = [v.width, v.height];
        let touch = self.tree.is_touch();
        let at = resolver::size_class(&self.widths, &self.dynamic_widths.borrow(), window);
        let exact = self.sized.get().then_some(window);
        let key = (
            self.packs,
            self.settings.clone(),
            v.high_contrast,
            at,
            exact,
            touch,
            v.reduced_motion,
        );
        if self.resolved.as_ref() == Some(&key) {
            return;
        }
        let mut layers = vec![Layer::default_pack()];
        layers.extend(self.pack.clone());
        let sized = Rc::new(Cell::new(false));
        let (resolve, widths) = resolver::resolver(ResolverDesc {
            pack: Pack::new(&layers),
            layout_variants: self.layout.variants.clone(),
            font_roles: Default::default(),
            dark: self.settings.dark,
            high_contrast: v.high_contrast,
            touch,
            reduce_motion: v.reduced_motion,
            rtl: self.settings.rtl,
            window,
            slots: &BTreeMap::new(),
            materials: BTreeMap::new(),
            emitters: BTreeMap::new(),
            sized: sized.clone(),
            dynamic_widths: self.dynamic_widths.clone(),
            container_widths: self.container_widths.clone(),
        });
        self.tree.set_resolver(resolve);
        self.sized = sized;
        let at = resolver::size_class(&widths, &self.dynamic_widths.borrow(), window);
        self.widths = widths;
        self.resolved = Some((key.0, key.1, key.2, at, exact, key.5, key.6));
    }

    /// The layout's inputs: an op batch's measurement and a frame use the
    /// same ones.
    fn settle(&mut self) {
        let v = self.viewport();
        self.tree.resize(v.width, v.height);
        let safe = v.env_insets();
        let hud = v.hud_insets(self.max_aspect());
        self.tree.set_insets(
            [safe.top, safe.right, safe.bottom, safe.left],
            [hud.top, hud.right, hud.bottom, hud.left],
        );
        self.tree
            .set_density(self.layout.density.and_then(|d| d.as_token()));
        let dpr = if self.css.dpr > 0.0 {
            self.css.dpr
        } else {
            1.0
        };
        self.tree.set_scale(dpr * self.unit());
        self.tree.set_text_scale(self.settings.text_scale);
        let direction = if self.settings.rtl {
            og_i18n::Direction::Rtl
        } else {
            og_i18n::Direction::Ltr
        };
        self.tree.set_writing(direction, &self.settings.language);
    }

    /// An op batch of the TSX renderer (OGWire `UiPatch`), applied now; a
    /// batch with layout subscribers is measured, so their events come back
    /// in its reply (OGWire `UiPatchReply`) and the renderer's flush loop
    /// settles them before a frame. A store exchange has nothing to keep.
    pub fn patch(&mut self, bytes: &[u8]) -> Vec<u8> {
        let refused = |refusal: String| {
            wire::encode_value(&UiPatchReply {
                refusal,
                ..Default::default()
            })
        };
        let patch = match wire::decode::<UiPatch>(Some(bytes), "UI patch") {
            Ok(patch) => patch,
            Err(refusal) => return refused(refusal),
        };
        if patch.stores {
            return wire::encode_value(&UiPatchReply::default());
        }
        self.resolve();
        if let Err(refusal) = self.tree.apply(&patch.ops) {
            return refused(refusal);
        }
        if self.tree.has_layout_listeners() {
            self.settle();
            self.tree.measure(&mut self.fonts);
        }
        wire::encode_value(&UiPatchReply {
            events: self.tree.take_events(),
            ..Default::default()
        })
    }

    /// The pointer on the surface, CSS px; `inside` false once it left.
    pub fn pointer(&mut self, x: f32, y: f32, inside: bool, pressed: bool, released: bool) {
        let k = 1.0 / self.unit();
        self.input.x = x * k;
        self.input.y = y * k;
        self.input.inside = inside;
        self.input.pressed |= pressed;
        self.input.released |= released;
    }

    pub fn wheel(&mut self, dx: f32, dy: f32) {
        let k = 1.0 / self.unit();
        self.input.wheel[0] += dx * k;
        self.input.wheel[1] += dy * k;
    }

    /// A key pressed, by its `KeyboardEvent.code`.
    pub fn key(&mut self, code: String, shift: bool, ctrl: bool, alt: bool, meta: bool) {
        self.input.keys.push((code, [shift, ctrl, alt, meta]));
    }

    /// Text typed into the focused `Input`.
    pub fn text(&mut self, text: &str) {
        self.input.text.push_str(text);
    }

    /// One frame at `seconds` of the page's UI clock: the input since the
    /// last one, layout and paint. Whether it painted anew.
    pub fn frame(&mut self, seconds: f64) -> bool {
        self.resolve();
        self.settle();
        let reduced = self.css.reduced_motion;
        let tree = &mut self.tree;
        tree.set_time(seconds, reduced);
        tree.set_device(self.css.coarse_pointer, false);
        let i = &mut self.input;
        // A pointer not over the surface hovers nothing.
        let (px, py) = if i.inside || i.pressed || i.released {
            (i.x, i.y)
        } else {
            (f32::MIN, f32::MIN)
        };
        tree.pointer(px, py, i.pressed, i.released);
        if tree.has_ops() {
            tree.wheel(i.x, i.y, i.wheel[0], i.wheel[1]);
            tree.text_frame(&i.text, None);
            for (code, [shift, ctrl, alt, meta]) in i.keys.drain(..) {
                tree.key(&code, shift, ctrl, alt, meta);
            }
            tree.input_done(false);
        }
        (i.pressed, i.released, i.wheel) = (false, false, [0.0; 2]);
        i.keys.clear();
        i.text.clear();
        let mut atlas = self.atlas.lock().unwrap_or_else(|e| e.into_inner());
        let (_, painted) = tree.present(&mut self.fonts, &mut atlas, &self.icons);
        // The atlas's frame: a plot no text read for long enough empties.
        atlas.advance();
        if painted {
            self.generation += 1;
            std::mem::swap(&mut self.paint, &mut tree.drawn);
            self.paint.generation = self.generation;
        }
        painted
    }

    /// What the last frame painted.
    pub fn paint(&self) -> &Paint {
        &self.paint
    }

    /// What the last frame painted, for whoever draws it.
    pub fn paint_mut(&mut self) -> &mut Paint {
        &mut self.paint
    }

    /// The glyph atlas the paint's rasters read.
    pub fn atlas(&self) -> SharedAtlas {
        self.atlas.clone()
    }

    /// The tree's elements, live ones and those leaving.
    pub fn len(&self) -> usize {
        self.tree.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tree.is_empty()
    }
}
