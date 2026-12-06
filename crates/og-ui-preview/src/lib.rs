//! High-fidelity UI preview v2 without the game runtime: `og-ui-next`'s retained
//! tree behind the TSX op transport (`UiPatch` / `UiPatchReply`), laid out with
//! `og-text` and painted into `og-draw`'s arena, which `og-ui-paint` draws on a
//! canvas ([`web`]).
//!
//! Supports cooked icon atlases (`IconAtlas` / `IconFace`), nine-slice & image
//! textures, custom UI materials (`UiMaterialShader`), `<Effect>` blobs, IME
//! preedit composition, and zero-JSON `PackBlob::default_cached()` startup.

use og_api::wire::{self, UiPatch, UiPatchReply};
use og_bundle::runtime::Bundle;
use og_draw::glyphs::{FIELD_EM_PX, SharedAtlas};
use og_draw::paint::{Paint, PaintMaterial};
use og_draw::ui::{UI_MATERIAL_PARAMS, UiMaterialHandle};
use og_i18n::{BundleStrings, Localization};
use og_render_data::ui::UiMaterialShader;
use og_text::fonts::{Collection, FaceId, GenericFamily};
use og_ui_model::Viewport;
use og_ui_next::icons::{Cell as IconCellData, IconAtlas, IconFace, Tones};
use og_ui_next::layout::Layout;
use og_ui_next::pack::{Layer, Pack, PackBlob};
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
    /// The player's text size, 1 by default.
    pub text_scale: f32,
    pub rtl: bool,
    /// The locale texts are laid out in (BCP 47).
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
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
type Resolved = (
    u64,
    u64,
    Settings,
    bool,
    SizeClass,
    Option<[f32; 2]>,
    bool,
    bool,
);

type TextureSlotMap = Rc<RefCell<BTreeMap<u64, (u32, [f32; 2])>>>;

pub struct Preview {
    tree: Tree,
    fonts: Collection,
    faces: Vec<FaceId>,
    atlas: SharedAtlas,
    icons: IconAtlas,
    icon_sets_loaded: u32,
    /// The surface in CSS px, as the page reports it.
    css: Viewport,
    settings: Settings,
    /// The cooked pack over the default one, and how many were set.
    pack: Option<Layer>,
    packs: u64,
    /// Monotonic revision bumped whenever textures, materials, or effects change.
    assets_rev: u64,
    /// Uploaded preview textures by JS handle -> (1-based slot, [width, height]).
    textures: TextureSlotMap,
    /// Pack image `src` name -> 1-based texture slot (for `nine-*` and `bg-image`).
    texture_slots: BTreeMap<String, u32>,
    next_texture_slot: u32,
    /// Registered custom UI materials by name, by index (for `UiMaterialBinding`), and shader list.
    materials_by_name: BTreeMap<String, PaintMaterial>,
    materials_by_id: Rc<RefCell<Vec<PaintMaterial>>>,
    material_shaders: Vec<UiMaterialShader>,
    /// Registered `<Effect>` blobs by name and handle.
    effects: BTreeMap<String, u64>,
    effect_blobs: BTreeMap<u64, Vec<u8>>,
    next_effect_handle: u64,
    /// Active IME composition preedit text, if any.
    composition: Option<String>,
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
        let textures: TextureSlotMap = Rc::default();
        let materials_by_id: Rc<RefCell<Vec<PaintMaterial>>> = Rc::default();

        let mut tree = Tree::new();
        tree.set_container_thresholds(container_widths.clone());
        let tex_map = textures.clone();
        tree.set_textures(Box::new(move |handle: f64| {
            let key = handle as u64;
            tex_map
                .borrow()
                .get(&key)
                .copied()
                .unwrap_or((0, [0.0, 0.0]))
        }));
        let mat_list = materials_by_id.clone();
        tree.set_materials(Box::new(move |binding: &wire::UiMaterialBinding| {
            let idx = binding.shader as usize;
            mat_list
                .borrow()
                .get(idx)
                .copied()
                .ok_or_else(|| format!("preview material handle {} not loaded", binding.shader))
        }));

        Preview {
            tree,
            fonts: Collection::new(),
            faces: Vec::new(),
            atlas: SharedAtlas::default(),
            icons: IconAtlas::default(),
            icon_sets_loaded: 0,
            css: Viewport::new(1280.0, 720.0),
            settings: Settings::default(),
            pack: None,
            packs: 0,
            assets_rev: 0,
            textures,
            texture_slots: BTreeMap::new(),
            next_texture_slot: 1,
            materials_by_name: BTreeMap::new(),
            materials_by_id,
            material_shaders: Vec::new(),
            effects: BTreeMap::new(),
            effect_blobs: BTreeMap::new(),
            next_effect_handle: 1,
            composition: None,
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

    /// The surface, CSS px: its size, density, safe area and the page's media answers.
    pub fn set_viewport(&mut self, css: Viewport) {
        self.css = css;
    }

    pub fn set_settings(&mut self, settings: Settings) {
        if settings.language != self.settings.language {
            self.l.catalog.request(&[&settings.language]);
        }
        self.settings = settings;
    }

    /// The manifest of the bundle the string tables and cooked icons come from (`cooked/bundle.ogb`).
    pub fn set_bundle(&mut self, manifest: &[u8]) -> Result<(), String> {
        self.bundle = Some(Bundle::from_manifest(manifest).map_err(|e| e.to_string())?);
        Ok(())
    }

    /// The cooked string table `id`.
    pub fn add_strings(&mut self, id: &str, bytes: &[u8]) -> Result<(), String> {
        let bundle = self
            .bundle
            .as_ref()
            .ok_or("no bundle: give its manifest before its string tables")?;
        let table = bundle.strings(id, bytes).map_err(|e| e.to_string())?;
        self.l.component_table(id, table)?;
        Ok(())
    }

    /// `og_i18n_t`: `key` translated with OGWire `args`.
    pub fn t(&self, key: String, args: Option<&[u8]>) -> String {
        let args = og_ui_next::wire::t_args(args);
        self.l.t(&key, &args).unwrap_or_else(|| self.l.shown(key))
    }

    /// The localization `t` and the formatters read.
    pub fn localization(&self) -> &Localization {
        &self.l
    }

    /// A cooked pack's data over the default pack; `None` leaves the default alone.
    pub fn set_pack(&mut self, bytes: Option<&[u8]>) -> Result<(), String> {
        self.pack = bytes.map(Layer::from_bytes).transpose()?;
        self.packs += 1;
        self.set_generics();
        Ok(())
    }

    /// A font file: texts draw from the faces in the order they came.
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

    /// Loads a cooked icon atlas from cooked font bytes and optional glyph cell metadata.
    ///
    /// When a bundle manifest is mounted, decodes `font_bytes` via `bundle.font` into a
    /// distance-field [`IconFace`]. Also accepts raw newline-separated icon names in `cells_bin`
    /// paired with a grid texture slot (`font_bytes` empty) or cooked `CookedFont` bytes.
    pub fn set_icon_atlas(&mut self, font_bytes: &[u8], cells_bin: &[u8]) -> Result<(), String> {
        if let (Some(bundle), false) = (self.bundle.as_ref(), font_bytes.is_empty()) {
            let id_hint = std::str::from_utf8(cells_bin).unwrap_or("icons").trim();
            if let Ok(cooked) = bundle.font(id_hint, font_bytes)
                && !cooked.names.is_empty()
                && let Some(page) = cooked.pages.first()
            {
                let k = FIELD_EM_PX / cooked.meta.em_px.max(1.0);
                let cells: Vec<IconCellData> = cooked
                    .glyphs
                    .iter()
                    .map(|g| {
                        let w = ((g.atlas_w as f32) * k).round().max(1.0) as u32;
                        let h = ((g.atlas_h as f32) * k).round().max(1.0) as u32;
                        IconCellData {
                            left: (g.plane_left * FIELD_EM_PX).round() as i16,
                            top: (g.plane_top * FIELD_EM_PX).round() as i16,
                            width: w,
                            height: h,
                            range: cooked.meta.px_range * k,
                            pixels: resample_rgba(
                                &page.rgba,
                                page.width,
                                (g.atlas_x, g.atlas_y, g.atlas_w, g.atlas_h),
                                (w, h),
                            )
                            .into(),
                        }
                    })
                    .collect();
                let face = Arc::new(IconFace {
                    id: u32::MAX - self.icon_sets_loaded,
                    cells: cells.into(),
                    tones: Tones::parse(&cooked.tones),
                });
                self.icon_sets_loaded += 1;
                let prev = std::mem::take(&mut self.icons);
                self.icons = IconAtlas {
                    names: cooked.names,
                    face: Some(face),
                    under: prev.is_drawn().then(|| Arc::new(prev)),
                    ..IconAtlas::default()
                };
                return Ok(());
            }
        }

        // Direct fallback: treat `cells_bin` as UTF-8 newline-delimited icon names
        // paired with a loaded font file (if `font_bytes` non-empty).
        if !font_bytes.is_empty() {
            self.add_font(font_bytes.to_vec())?;
        }
        let names: Vec<String> = std::str::from_utf8(cells_bin)
            .map_err(|e| format!("invalid icon cells metadata: {e}"))?
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        if !names.is_empty() {
            self.icons.names = names;
        }
        Ok(())
    }

    /// Registers a texture for `<Image src={handle}>` and pack `nine-*` nine-slice images.
    /// Returns the assigned 1-based texture slot for GPU binding.
    pub fn add_texture(&mut self, name: String, handle: u64, width: u32, height: u32) -> u32 {
        let slot = self.texture_slots.get(&name).copied().unwrap_or_else(|| {
            let s = self.next_texture_slot;
            self.next_texture_slot += 1;
            s
        });
        let dims = [width.max(1) as f32, height.max(1) as f32];
        self.textures.borrow_mut().insert(handle, (slot, dims));
        if !name.is_empty() {
            self.texture_slots.insert(name, slot);
        }
        self.assets_rev += 1;
        self.tree.repaint_images();
        slot
    }

    /// Registers a custom UI material shader (`material-*` / `<View material={...}>`).
    pub fn add_material(
        &mut self,
        name: String,
        wgsl: String,
        params_bin: &[u8],
    ) -> Result<u32, String> {
        let idx = self.material_shaders.len() as u32;
        self.material_shaders.push(UiMaterialShader {
            name: name.clone(),
            code: wgsl,
            params: Vec::new(),
        });
        let mut params = [[0.0f32; 4]; UI_MATERIAL_PARAMS];
        for (slot, chunk) in params_bin
            .as_chunks::<16>()
            .0
            .iter()
            .take(UI_MATERIAL_PARAMS)
            .enumerate()
        {
            for k in 0..4 {
                params[slot][k] = f32::from_le_bytes([
                    chunk[k * 4],
                    chunk[k * 4 + 1],
                    chunk[k * 4 + 2],
                    chunk[k * 4 + 3],
                ]);
            }
        }
        let pm = PaintMaterial {
            shader: UiMaterialHandle(idx),
            params,
        };
        self.materials_by_id.borrow_mut().push(pm);
        self.materials_by_name.insert(name, pm);
        self.assets_rev += 1;
        let _ = self.tree.refresh_materials();
        Ok(idx)
    }

    /// Registered custom UI material shaders for `og-ui-paint` `GroupCx::materials`.
    pub fn material_shaders(&self) -> &[UiMaterialShader] {
        &self.material_shaders
    }

    /// Registers a cooked VFX blob for `<Effect>` preview stepping.
    pub fn add_effect(&mut self, name: String, vfx_bytes: Vec<u8>) -> Result<u64, String> {
        let handle = self.next_effect_handle;
        self.next_effect_handle += 1;
        self.effect_blobs.insert(handle, vfx_bytes);
        if !name.is_empty() {
            self.effects.insert(name, handle);
        }
        self.assets_rev += 1;
        Ok(handle)
    }

    /// Sets or clears active Web IME preedit composition text.
    pub fn set_composition(&mut self, preedit: Option<String>) {
        self.composition = preedit.filter(|s| !s.is_empty());
    }

    /// The generic families as the pack's roles list them, read directly from
    /// `PackBlob::default_cached()` with zero JSON parsing.
    fn set_generics(&mut self) {
        let default_families = &PackBlob::default_cached().theme.font_family;
        let base = default_families.get("sans").cloned().unwrap_or_default();
        let family = |key: &str| {
            let own = self.pack.as_ref().and_then(|l| l.font_family(key));
            own.or_else(|| default_families.get(key).cloned())
                .map_or_else(|| base.clone(), |list| format!("{list}, {base}"))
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

    fn unit(&self) -> f32 {
        og_ui_model::surface_unit(0.0, &self.css)
    }

    fn viewport(&self) -> Viewport {
        self.css.zoomed(self.unit())
    }

    fn max_aspect(&self) -> f32 {
        self.layout
            .hud
            .max_aspect
            .unwrap_or(og_ui_model::HUD_MAX_ASPECT)
    }

    pub fn viewport_wire(&self) -> Vec<u8> {
        wire::encode_value(&og_ui_next::wire::viewport(
            &self.viewport(),
            self.max_aspect(),
        ))
    }

    pub fn layout_wire(&self) -> Vec<u8> {
        let v = self.viewport();
        let ultrawide = og_ui_next::classes::is_ultrawide(v.width, v.height);
        wire::encode_value(&og_ui_next::wire::layout(&self.layout.resolve(
            String::new(),
            v.breakpoint(),
            ultrawide,
        )))
    }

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

    fn resolve(&mut self) {
        let v = self.viewport();
        let window = [v.width, v.height];
        let touch = self.tree.is_touch();
        let at = resolver::size_class(&self.widths, &self.dynamic_widths.borrow(), window);
        let exact = self.sized.get().then_some(window);
        let key = (
            self.packs,
            self.assets_rev,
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
        let pack = match &self.pack {
            Some(overlay) => Pack::new(&[PackBlob::default_cached().to_layer(), overlay.clone()]),
            None => Pack::from_blob(PackBlob::default_cached()),
        };
        let sized = Rc::new(Cell::new(false));
        let (resolve, widths) = resolver::resolver(ResolverDesc {
            pack,
            layout_variants: self.layout.variants.clone(),
            font_roles: Default::default(),
            high_contrast: v.high_contrast,
            touch,
            reduce_motion: v.reduced_motion,
            rtl: self.settings.rtl,
            window,
            slots: &self.texture_slots,
            materials: self.materials_by_name.clone(),
            effects: self.effects.clone(),
            sized: sized.clone(),
            dynamic_widths: self.dynamic_widths.clone(),
            container_widths: self.container_widths.clone(),
        });
        self.tree.set_resolver(resolve);
        self.sized = sized;
        let at = resolver::size_class(&widths, &self.dynamic_widths.borrow(), window);
        self.widths = widths;
        self.resolved = Some((key.0, key.1, key.2, key.3, at, exact, key.6, key.7));
    }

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

    pub fn key(&mut self, code: String, shift: bool, ctrl: bool, alt: bool, meta: bool) {
        self.input.keys.push((code, [shift, ctrl, alt, meta]));
    }

    pub fn text(&mut self, text: &str) {
        self.input.text.push_str(text);
    }

    pub fn frame(&mut self, seconds: f64) -> bool {
        self.resolve();
        self.settle();
        let reduced = self.css.reduced_motion;
        let tree = &mut self.tree;
        tree.set_time(seconds, reduced);
        tree.set_device(self.css.coarse_pointer, false);
        let i = &mut self.input;
        let (px, py) = if i.inside || i.pressed || i.released {
            (i.x, i.y)
        } else {
            (f32::MIN, f32::MIN)
        };
        tree.pointer(px, py, i.pressed, i.released);
        if tree.has_ops() {
            tree.wheel(i.x, i.y, i.wheel[0], i.wheel[1]);
            tree.text_frame(&i.text, self.composition.as_deref());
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
        atlas.advance();
        if painted {
            self.generation += 1;
            std::mem::swap(&mut self.paint, &mut tree.drawn);
            self.paint.generation = self.generation;
        }
        painted
    }

    pub fn paint(&self) -> &Paint {
        &self.paint
    }

    pub fn paint_mut(&mut self) -> &mut Paint {
        &mut self.paint
    }

    pub fn atlas(&self) -> SharedAtlas {
        self.atlas.clone()
    }

    pub fn len(&self) -> usize {
        self.tree.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tree.is_empty()
    }
}

/// Bilinear RGBA8 resampler matching `og-runtime/src/world/assets.rs` for cooked icon cells.
fn resample_rgba(
    page: &[u8],
    stride: u32,
    (sx, sy, sw, sh): (u32, u32, u32, u32),
    (dw, dh): (u32, u32),
) -> Vec<u8> {
    if dw == 0 || dh == 0 || sw == 0 || sh == 0 || stride == 0 {
        return Vec::new();
    }
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        let fy = ((y as f32 + 0.5) * sh as f32 / dh as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = fy.floor() as u32;
        let y1 = (y0 + 1).min(sh - 1);
        let ty = fy - y0 as f32;
        for x in 0..dw {
            let fx = ((x as f32 + 0.5) * sw as f32 / dw as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = fx.floor() as u32;
            let x1 = (x0 + 1).min(sw - 1);
            let tx = fx - x0 as f32;
            let px = |rx: u32, ry: u32, c: usize| -> f32 {
                let idx = (((sy + ry) * stride + (sx + rx)) * 4) as usize + c;
                f32::from(page.get(idx).copied().unwrap_or(0))
            };
            let dst = ((y * dw + x) * 4) as usize;
            for c in 0..4 {
                let a = px(x0, y0, c) + (px(x1, y0, c) - px(x0, y0, c)) * tx;
                let b = px(x0, y1, c) + (px(x1, y1, c) - px(x0, y1, c)) * tx;
                out[dst + c] = (a + (b - a) * ty).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_v2_registers_textures_materials_effects_icons_and_ime() {
        let mut p = Preview::new();
        let slot = p.add_texture("panel-nine".into(), 101, 64, 64);
        assert_eq!(slot, 1);
        let mat_idx = p
            .add_material("foil".into(), "fn shade() {}".into(), &[])
            .expect("add material");
        assert_eq!(mat_idx, 0);
        assert_eq!(p.material_shaders().len(), 1);
        let fx_handle = p
            .add_effect("spark".into(), vec![1, 2, 3, 4])
            .expect("add effect");
        assert_eq!(fx_handle, 1);
        p.set_icon_atlas(&[], b"sword\nshield\n")
            .expect("icon names");
        assert_eq!(p.icons.names, vec!["sword", "shield"]);
        p.set_composition(Some("にほん".into()));
        assert_eq!(p.composition.as_deref(), Some("にほん"));
        p.set_composition(None);
        assert!(p.composition.is_none());
        let _ = p.frame(0.016);
    }
}
