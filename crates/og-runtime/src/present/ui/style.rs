//! Style pack loading, theme/seed resolution, class resolver caching,
//! and input binding glyph lookups for the TSX UI core.

use super::*;
use og_ui::resolver::{SizeClass, size_class};

/// The id of the style `og.ui.configure` set, none for the default.
pub(crate) fn style_id(engine: u32) -> Option<String> {
    let eng = crate::engine::engine(engine).ok()?;
    let handle = eng.state.borrow().ui_desc.style?;
    let i = crate::world::assets::index_of(handle as f64)?;
    Some(eng.assets.borrow().styles.get(i)?.id.clone())
}

/// The id of the layout `og.ui.configure` set, none for engine/pack defaults.
pub(crate) fn layout_id(engine: u32) -> Option<String> {
    let eng = crate::engine::engine(engine).ok()?;
    let handle = eng.state.borrow().ui_desc.layout?;
    let i = crate::world::assets::index_of(handle as f64)?;
    Some(eng.assets.borrow().layouts.get(i)?.id.clone())
}

/// Composes the active declarative UI layout: engine defaults → active style
/// pack's layout + density → explicitly configured `UiDesc.layout`.
pub(crate) fn active_layout(engine: u32) -> (String, og_ui::layout::Layout) {
    let mut layout = og_ui::layout::Layout::builtin_default();
    let mut id = String::new();
    let Ok(eng) = crate::engine::engine(engine) else {
        return (id, layout);
    };
    let (style_handle, layout_handle) = {
        let st = eng.state.borrow();
        (st.ui_desc.style, st.ui_desc.layout)
    };
    let assets = eng.assets.borrow();
    if let Some(handle) = style_handle
        && let Some(i) = crate::world::assets::index_of(handle as f64)
        && let Some(style) = assets.styles.get(i)
    {
        if let Some(pack_layout) = &style.layout {
            layout = layout.overlay(pack_layout);
        }
        if let Some(density) = style.density {
            layout.density = Some(density);
        }
    }
    if let Some(handle) = layout_handle
        && let Some(i) = crate::world::assets::index_of(handle as f64)
        && let Some(loaded) = assets.layouts.get(i)
    {
        id = loaded.id.clone();
        layout = layout.overlay(&loaded.layout);
    }
    (id, layout)
}

/// Loads the textures of the active pack's nine-slice images (both
/// schemes', over the default pack's) when the pack changed, so the
/// class resolver draws them from the first frame they are named in.
/// Called before the render state is borrowed for the UI (`load_texture`
/// takes it): before an op batch, the tick's end and the warm build.
pub(crate) fn pack_images(engine: u32) {
    let Ok(eng) = crate::engine::engine(engine) else {
        return;
    };
    let pack = style_id(engine);
    {
        let st = eng.state.borrow();
        let given = &st.ui_desc.sounds;
        match &eng.render.borrow().ui {
            Some(next)
                if next.draws
                    && next
                        .images_for
                        .as_ref()
                        .is_none_or(|(p, s)| *p != pack || s != given) => {}
            _ => return,
        }
    }
    let given = eng.state.borrow().ui_desc.sounds.clone();
    let mut layers = vec![og_ui::pack::Layer::default_pack()];
    layers.extend(pack.as_deref().and_then(|id| pack_layer(engine, id)));
    let all = Pack::new(&layers);
    // The cook bundles only the default pack's images the code names
    // (`nine-<name>`); the rest are left out on purpose.
    let defaults: std::collections::BTreeSet<&str> =
        layers[0].images.values().map(|n| n.src.as_str()).collect();
    let default_effects: std::collections::BTreeSet<&str> =
        layers[0].effects.values().map(String::as_str).collect();
    let mut slots = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut materials = BTreeMap::new();
    let mut effects = BTreeMap::new();
    for src in all.materials.values() {
        if materials.contains_key(src) {
            continue;
        }
        match super::super::ui_draw::load_material(&eng, src) {
            Ok(i) => {
                materials.insert(src.clone(), crate::world::assets::handle(i));
            }
            Err(e) => warnings.push(format!("og.ui: the pack's material {src}: {e}")),
        }
    }
    for src in all.effects.values() {
        if effects.contains_key(src) {
            continue;
        }
        if default_effects.contains(src.as_str()) && eng.assets.borrow().lacks(src) {
            continue;
        }
        // An emitter (`file.particles`), or a composed effect (`file.vfx`).
        if src.ends_with(".vfx.ts") || src.ends_with(".vfx") {
            match crate::bind::vfx::load(&eng, src) {
                Ok(i) => {
                    effects.insert(src.clone(), crate::bind::vfx::handle(i) as u64);
                }
                Err(vfx_err) => match crate::present::fx::load_emitter(&eng, src) {
                    Ok(i) => {
                        effects.insert(src.clone(), crate::world::assets::handle(i));
                    }
                    Err(_) => warnings.push(format!("og.ui: the pack's effect {src}: {vfx_err}")),
                },
            }
        } else {
            match crate::present::fx::load_emitter(&eng, src) {
                Ok(i) => {
                    effects.insert(src.clone(), crate::world::assets::handle(i));
                }
                Err(e) => match crate::bind::vfx::load(&eng, src) {
                    Ok(i) => {
                        effects.insert(src.clone(), crate::bind::vfx::handle(i) as u64);
                    }
                    Err(vfx_err) => {
                        let msg = if e.contains("is a og.Vfx") {
                            vfx_err
                        } else {
                            e
                        };
                        warnings.push(format!("og.ui: the pack's effect {src}: {msg}"));
                    }
                },
            }
        }
    }
    for image in all.images().values() {
        if slots.contains_key(&image.src) {
            continue;
        }
        if defaults.contains(image.src.as_str()) && eng.assets.borrow().lacks(&image.src) {
            slots.insert(image.src.clone(), 0);
            continue;
        }
        let slot = match crate::world::assets::load_texture(&eng, &image.src) {
            Ok(i) => eng.render.borrow().textures.get(i).map_or(0, |t| t.slot()),
            Err(e) => {
                warnings.push(format!("og.ui: the pack's image {}: {e}", image.src));
                0
            }
        };
        slots.insert(image.src.clone(), slot);
    }
    // Its glyph art: the input prompts' icons, by glyph name.
    let mut icons = BTreeMap::new();
    for (name, src) in &all.icons {
        let slot = *slots.entry(src.clone()).or_insert_with(|| {
            match crate::world::assets::load_texture(&eng, src) {
                Ok(i) => eng.render.borrow().textures.get(i).map_or(0, |t| t.slot()),
                Err(e) => {
                    warnings.push(format!("og.ui: the pack's icon {name} ({src}): {e}"));
                    0
                }
            }
        });
        if slot != 0 {
            icons.insert(name.clone(), slot);
        }
    }
    // Its sounds' clips, each loaded once, as sound handles.
    let mut clips: BTreeMap<String, u64> = BTreeMap::new();
    let mut sounds = og_ui::tree::SoundTable::new();
    for (scope, events) in &all.sounds {
        for (event, s) in events {
            let mut handles = Vec::new();
            for clip in &s.clips {
                let h = *clips.entry(clip.clone()).or_insert_with(|| {
                    match crate::world::assets::load_sound(&eng, clip) {
                        Ok(i) => eng
                            .assets
                            .borrow()
                            .sound_handles
                            .get(i)
                            .copied()
                            .unwrap_or(0),
                        Err(e) => {
                            warnings.push(format!("og.ui: the pack's sound {clip}: {e}"));
                            0
                        }
                    }
                });
                if h != 0 {
                    handles.push(h);
                }
            }
            let cue = og_ui::tree::Cue {
                clips: handles,
                volume: s.volume,
                pitch: s.pitch,
            };
            sounds
                .entry(scope.clone())
                .or_default()
                .insert(event.clone(), cue);
        }
    }
    // og.ui.configure's sounds win over the pack's own for their events.
    let configured = given.clone().unwrap_or_default();
    // A configured hover without a focus sounds the focus moves too.
    if configured.hover.is_some_and(|h| h != 0)
        && !configured.focus.is_some_and(|h| h != 0)
        && let Some(wide) = sounds.get_mut("")
    {
        wide.remove("focus");
    }
    for (event, handle) in [
        ("hover", configured.hover),
        ("focus", configured.focus),
        ("press", configured.press),
        ("open", configured.open),
        ("close", configured.close),
        ("success", configured.success),
        ("error", configured.error),
    ] {
        if let Some(h) = handle.filter(|&h| h != 0) {
            let cue = og_ui::tree::Cue {
                clips: vec![h],
                volume: [1.0, 1.0],
                pitch: [1.0, 1.0],
            };
            sounds
                .entry(String::new())
                .or_default()
                .insert(event.into(), cue);
        }
    }
    // Its icon sets, each loaded once as a font: under the game's own
    // icons, the top layer's first.
    let mut under: Option<std::sync::Arc<og_ui::icons::IconAtlas>> = None;
    for src in all.icon_sets.iter().rev() {
        match crate::world::assets::load_font(&eng, src) {
            Ok(i) => {
                let assets = eng.assets.borrow();
                let font = assets.fonts.get(i);
                match font.and_then(|f| Some((f.face.clone()?, f.icons.clone()))) {
                    Some((face, names)) if !names.is_empty() => {
                        under = Some(std::sync::Arc::new(og_ui::icons::IconAtlas {
                            face: Some(face),
                            names,
                            under,
                            ..Default::default()
                        }));
                    }
                    _ => warnings.push(format!(
                        "og.ui: the pack's icon set {src} is not an icon set"
                    )),
                }
            }
            Err(e) => warnings.push(format!("og.ui: the pack's icon set {src}: {e}")),
        }
    }
    // Raster icon sheets layer over the icon sets so named raster glyphs win while
    // unlisted names fall through to the underlying icon set and default vectors.
    for sheet in all.icon_sheets.iter().rev() {
        match crate::world::assets::load_texture(&eng, &sheet.src) {
            Ok(i) => {
                if let Some(texture) = eng.render.borrow().textures.get(i).copied() {
                    under = Some(std::sync::Arc::new(og_ui::icons::IconAtlas {
                        texture: Some(texture),
                        columns: sheet.columns.max(1),
                        rows: sheet.rows.max(1),
                        names: sheet.names.clone(),
                        pictures: sheet.pictures,
                        under,
                        ..Default::default()
                    }));
                }
            }
            Err(e) => warnings.push(format!("og.ui: the pack's icon sheet {}: {e}", sheet.src)),
        }
    }
    eng.render.borrow_mut().ui_icons.under = under;
    let sounds = Rc::new(sounds);
    let mut haptics_table = og_ui::tree::HapticTable::new();
    for (scope, events) in &all.haptics {
        let entry = haptics_table.entry(scope.clone()).or_default();
        for (event, preset) in events {
            if let Some(h) = og_ui::pack::parse_haptic(preset) {
                entry.insert(event.clone(), h);
            }
        }
    }
    let haptics_table = Rc::new(haptics_table);
    let (_, keyframes) = all.keyframe_tables();
    if let Some(next) = &mut eng.render.borrow_mut().ui {
        if let Some(tree) = &mut next.tree {
            tree.set_sounds(sounds.clone());
            tree.set_haptics(haptics_table.clone());
            tree.set_keyframes(keyframes.clone());
        }
        next.sounds = sounds;
        next.haptics_table = haptics_table;
        next.keyframes = keyframes;
        next.images = slots;
        next.pack_materials = materials;
        next.pack_effects = effects;
        next.icons = icons;
        // The glyphs draw the new pack's art.
        next.device = None;
        next.images_for = Some((pack, given));
        next.resolved = None;
        next.held.extend(warnings);
    }
}

/// The native pack at the exact canonical style ID.
pub(crate) fn pack_layer(engine: u32, id: &str) -> Option<og_ui::pack::Layer> {
    let eng = crate::engine::engine(engine).ok()?;
    let assets = eng.assets.borrow();
    let (bytes, bundle) = assets.blob(id).ok()?;
    let data = bundle.pack_data(id, bytes.bytes()).ok()?;
    og_ui::pack::Layer::from_bytes(&data).ok()
}

/// The style pack's typed compiled theme (default pack + game pack + seeds)
/// in the requested contrast, with zero runtime JSON serialization or parsing.
pub(crate) fn pack_compiled_theme(engine: u32, high_contrast: bool) -> og_ui::pack::CompiledTheme {
    let style = style_id(engine);
    let seeds = configured_seeds(engine);
    if style.is_none() && seeds.is_empty() {
        let blob = og_ui::pack::PackBlob::default_cached();
        let mut theme = blob.theme.clone();
        if high_contrast && !blob.contrast.is_empty() {
            theme.merge(&blob.contrast);
        }
        return theme;
    }
    Pack::new(&layers(engine, style.as_deref())).compiled_theme(high_contrast)
}

/// The design's motion durations (`--motion-duration-*`) by name, in
/// milliseconds: read once.
pub(crate) fn durations() -> Rc<BTreeMap<String, f32>> {
    thread_local! {
        static READ: Rc<BTreeMap<String, f32>> = Rc::new(og_ui::pack::design::durations());
    }
    READ.with(Rc::clone)
}

/// The pack layers the UI styles with: the default pack, style `id`'s
/// pack over it, and the seeds og.ui.configure was given (a look's, a
/// faction's) over both, so the palette derives from them.
fn layers(engine: u32, id: Option<&str>) -> Vec<og_ui::pack::Layer> {
    let mut layers = vec![og_ui::pack::Layer::default_pack()];
    layers.extend(id.and_then(|id| pack_layer(engine, id)));
    let seeds = configured_seeds(engine);
    if !seeds.is_empty()
        && let Ok(input) = serde_json::from_str::<og_ui::pack::input::PackInput>(&seeds)
        && let Ok(layer) = og_ui::pack::Layer::from_input(input, Clone::clone)
    {
        layers.push(layer);
    }
    layers
}

/// og.ui.configure's seeds as a pack layer (`{ "seeds": { … } }`, each
/// seed `#rrggbb`); empty when it gave none.
pub(crate) fn configured_seeds(engine: u32) -> String {
    let Ok(eng) = crate::engine::engine(engine) else {
        return String::new();
    };
    let st = eng.state.borrow();
    let Some(given) = &st.ui_desc.seeds else {
        return String::new();
    };
    let seeds: Map<String, Value> = [
        ("primary", &given.primary),
        ("accent", &given.accent),
        ("neutral", &given.neutral),
        ("danger", &given.danger),
        ("warn", &given.warn),
        ("success", &given.success),
        ("info", &given.info),
        ("team", &given.team),
    ]
    .into_iter()
    .filter_map(|(name, c)| {
        let c = c.as_ref()?;
        let rgb = [c.r, c.g, c.b].map(crate::bind::modules::srgb8);
        Some((
            name.to_string(),
            json!(og_core::color::hex_string([rgb[0], rgb[1], rgb[2], 255])),
        ))
    })
    .collect();
    if seeds.is_empty() {
        return String::new();
    }
    json!({ "seeds": seeds }).to_string()
}

/// A texture's size in texels (the render scene's), when it has one.
pub(crate) type TextureSize<'a> = dyn Fn(og_render::TextureHandle) -> Option<(u32, u32)> + 'a;

/// What a class resolver was made for: the pack, the active layout, the
/// font roles, the seeds, high contrast, the size class, the
/// window when a class it resolved reads the window's exact size, the locale's
/// direction, touch device mode, and reduced-motion preference.
pub(super) type Resolved = (
    Option<String>,
    Option<String>,
    [String; 4],
    String,
    bool,
    SizeClass,
    Option<[f32; 2]>,
    bool,
    bool,
    bool,
);

impl Ui {
    /// Gives the tree the class resolver of the pack, the active layout and
    /// the box's size class, when any input changed: every op node
    /// restyles, or when only the pointer or the box's size moved, the ones
    /// whose classes read them.
    pub(super) fn resolve(&mut self, engine: u32) {
        let Some(tree) = &mut self.tree else { return };
        let v = frame_of(engine).viewport();
        let window = [v.width, v.height];
        // The page's `prefers-contrast: more`, as the host reports it.
        let high = v.high_contrast;
        let touch = tree.is_touch();
        let reduce_motion = settings_of(engine).reduced_motion;
        let at = size_class(&self.widths, &self.dynamic_widths.borrow(), window);
        let exact = self.sized.get().then_some(window);
        let seeds = configured_seeds(engine);
        let rtl = crate::bind::i18n::rtl(engine);
        let roles = crate::present::faces::roles(engine);
        let layout_key = layout_id(engine);
        if self
            .resolved
            .as_ref()
            .is_some_and(|(p, lk, r, s, h, c, w, l, t, rm)| {
                *p == self.pack
                    && *lk == layout_key
                    && *r == roles
                    && *s == seeds
                    && *h == high
                    && *c == at
                    && *w == exact
                    && *l == rtl
                    && *t == touch
                    && *rm == reduce_motion
            })
        {
            return;
        }
        // Only the pointer or the box's size moved: the classes that read
        // them resolve again, and no other ([`Tree::set_resolver_reading`]).
        use og_ui::classes::deps;
        let reading = self
            .resolved
            .as_ref()
            .and_then(|(p, lk, r, s, h, c, w, l, t, rm)| {
                (*p == self.pack
                    && *lk == layout_key
                    && *r == roles
                    && *s == seeds
                    && *h == high
                    && *l == rtl
                    && *rm == reduce_motion)
                    .then(|| {
                        let mut moved = 0;
                        if *t != touch {
                            moved |= deps::DEVICE;
                        }
                        if *c != at {
                            moved |= deps::WIDTH | deps::HEIGHT | deps::SIZE;
                        }
                        if *w != exact {
                            moved |= deps::SIZE;
                        }
                        moved
                    })
            });
        let (_, composed_layout) = active_layout(engine);
        let layout_variants = composed_layout.variants.clone();
        self.layout = composed_layout;
        // The classes kept from the last resolver still read what they did.
        let sized = Rc::new(std::cell::Cell::new(reading.is_some() && self.sized.get()));
        let mut materials = BTreeMap::new();
        for (src, handle) in &self.pack_materials {
            let binding = wire::UiMaterialBinding {
                shader: *handle,
                params: None,
            };
            match super::super::ui_draw::resolve_material(&self.materials.borrow(), &binding) {
                Ok(material) => {
                    materials.insert(src.clone(), material);
                }
                Err(e) => self.held.push(e),
            }
        }
        let (resolve, widths) = og_ui::resolver::resolver(og_ui::resolver::ResolverDesc {
            pack: Pack::new(&layers(engine, self.pack.as_deref())),
            layout_variants,
            font_roles: roles.clone(),
            high_contrast: high,
            touch,
            reduce_motion,
            rtl,
            window,
            slots: &self.images,
            materials,
            effects: self.pack_effects.clone(),
            sized: sized.clone(),
            dynamic_widths: self.dynamic_widths.clone(),
            container_widths: self.container_widths.clone(),
        });
        match reading {
            Some(moved) => tree.set_resolver_reading(resolve, moved),
            None => tree.set_resolver(resolve),
        }
        self.sized = sized;
        self.resolved = Some((
            self.pack.clone(),
            layout_key,
            roles,
            seeds,
            high,
            size_class(&widths, &self.dynamic_widths.borrow(), window),
            exact,
            rtl,
            touch,
            reduce_motion,
        ));
        self.widths = widths;
    }
}

/// Action `name`'s glyph on `device`: its first binding there; on touch,
/// where it has none, its label under the `touch.<name>` icon.
pub(crate) fn glyph_of(
    map: &og_input::ActionMap,
    name: &str,
    device: og_input::Device,
) -> Option<og_input::Glyph> {
    let parts = map.glyphs(name, Some(device)).unwrap_or_default();
    og_input::combined_glyph(&parts, device).or_else(|| {
        let label = map
            .infos()
            .into_iter()
            .find(|a| a.desc.name == name)?
            .desc
            .label;
        (device == og_input::Device::Touch).then(|| og_input::Glyph {
            icon: format!("touch.{name}"),
            text: label,
        })
    })
}
