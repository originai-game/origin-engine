//! Built-in UI pack resource loading, compiled theme lookup, class resolver
//! caching, and input binding glyph lookups for the TSX UI core.

use super::*;
use og_ui::resolver::{SizeClass, size_class};

/// Loads the textures, icons, sounds, and haptics of the built-in default UI
/// pack (merged with configured `UiDesc.feedback`) once on first draw, when
/// it changes, and when what was still on its way then has landed.
pub(crate) fn pack_images(engine: u32) {
    let Ok(eng) = crate::engine::engine(engine) else {
        return;
    };
    {
        let st = eng.state.borrow();
        let rs = eng.render.borrow_detached();
        let Some(next) = rs.ui.as_ref().filter(|next| next.draws) else {
            return;
        };
        if next.images_for.as_ref() == Some(&st.ui_desc.feedback) {
            let assets = eng.assets.borrow();
            if next.awaited.is_empty() || next.awaited.iter().any(|id| assets.pending(id)) {
                return;
            }
        }
    }
    let mut awaited = Vec::new();
    let mut on_its_way = |src: &str| {
        let id = og_bundle::runtime::asset_id(src);
        let pending = eng.assets.borrow().pending(id);
        if pending {
            awaited.push(id.to_owned());
        }
        pending
    };
    let given = eng.state.borrow().ui_desc.feedback.clone();
    let default_layer = og_ui::pack::Layer::default_pack();
    let all = Pack::new(&[default_layer]);
    let defaults: std::collections::BTreeSet<&str> =
        all.images().values().map(|n| n.src.as_str()).collect();
    let default_effects: std::collections::BTreeSet<&str> =
        all.effects.values().map(String::as_str).collect();
    let mut slots = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut materials = BTreeMap::new();
    let mut effects = BTreeMap::new();
    let mut left_out = std::collections::BTreeSet::new();
    for src in all.materials.values() {
        if materials.contains_key(src) {
            continue;
        }
        if eng.assets.borrow().lacks(src) {
            left_out.insert(src.clone());
            continue;
        }
        match super::super::ui_draw::load_material(&eng, src) {
            Ok(i) => {
                materials.insert(src.clone(), crate::world::assets::handle(i));
            }
            Err(e) => warnings.push(format!("og.ui: built-in material {src}: {e}")),
        }
    }
    for src in all.effects.values() {
        if effects.contains_key(src) {
            continue;
        }
        if default_effects.contains(src.as_str()) && eng.assets.borrow().lacks(src) {
            left_out.insert(src.clone());
            continue;
        }
        if src.ends_with(".vfx.ts") || src.ends_with(".vfx") {
            match crate::bind::vfx::load(&eng, src) {
                Ok(i) => {
                    effects.insert(src.clone(), crate::bind::vfx::handle(i) as u64);
                }
                Err(vfx_err) => match crate::present::fx::load_emitter(&eng, src) {
                    Ok(i) => {
                        effects.insert(src.clone(), crate::world::assets::handle(i));
                    }
                    Err(_) => warnings.push(format!("og.ui: built-in effect {src}: {vfx_err}")),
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
                        warnings.push(format!("og.ui: built-in effect {src}: {msg}"));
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
            left_out.insert(image.src.clone());
            continue;
        }
        let slot = match crate::world::assets::load_texture(&eng, &image.src) {
            Ok(i) => eng.render.borrow().textures.get(i).map_or(0, |t| t.slot()),
            Err(e) => {
                warnings.push(format!("og.ui: built-in image {}: {e}", image.src));
                0
            }
        };
        slots.insert(image.src.clone(), slot);
    }
    let mut icons = BTreeMap::new();
    for (name, src) in &all.icons {
        if on_its_way(src) {
            continue;
        }
        let slot = *slots.entry(src.clone()).or_insert_with(|| {
            match crate::world::assets::load_texture(&eng, src) {
                Ok(i) => eng.render.borrow().textures.get(i).map_or(0, |t| t.slot()),
                Err(e) => {
                    warnings.push(format!("og.ui: built-in glyph {name} ({src}): {e}"));
                    0
                }
            }
        });
        if slot != 0 {
            icons.insert(name.clone(), slot);
        }
    }
    let mut clips: BTreeMap<String, u64> = BTreeMap::new();
    let mut sounds = og_ui::tree::SoundTable::new();
    for (scope, events) in &all.sounds {
        for (event, s) in events {
            let mut handles = Vec::new();
            for clip in &s.clips {
                if on_its_way(clip) {
                    continue;
                }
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
                            warnings.push(format!("og.ui: built-in sound {clip}: {e}"));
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
    for f in given.iter().filter(|f| !f.sounds.is_empty()) {
        let clips = f
            .sounds
            .iter()
            .filter_map(|id| match crate::world::assets::load_sound(&eng, id) {
                Ok(i) => eng.assets.borrow().sound_handles.get(i).copied(),
                Err(e) => {
                    warnings.push(format!("og.ui: the sound of `{}`: {e}", f.event));
                    None
                }
            })
            .collect();
        let cue = og_ui::tree::Cue {
            clips,
            volume: [1.0, 1.0],
            pitch: [1.0, 1.0],
        };
        sounds
            .entry(scope_of(&f.part))
            .or_default()
            .insert(f.event.clone(), cue);
    }
    let mut under: Option<std::sync::Arc<og_ui::icons::IconAtlas>> = None;
    for src in all.icon_sets.iter().rev() {
        if on_its_way(src) {
            continue;
        }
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
                    _ => {
                        warnings.push(format!("og.ui: built-in icon set {src} is not an icon set"))
                    }
                }
            }
            Err(e) => warnings.push(format!("og.ui: built-in icon set {src}: {e}")),
        }
    }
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
            Err(e) => warnings.push(format!("og.ui: built-in icon sheet {}: {e}", sheet.src)),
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
    for f in &given {
        if let Some(h) = og_ui::pack::parse_haptic(&f.haptic) {
            haptics_table
                .entry(scope_of(&f.part))
                .or_default()
                .insert(f.event.clone(), h);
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
        next.left_out = left_out;
        next.icons = icons;
        next.device = None;
        next.images_for = Some(given);
        next.awaited = awaited;
        next.resolved = None;
        next.held.extend(warnings);
    }
}

/// The table scope of a skin's part; the skin's own for none.
fn scope_of(part: &str) -> String {
    match part {
        "" => og_ui::tree::SKIN_SCOPE.into(),
        part => part.into(),
    }
}

/// A game's theme values (`UiDesc.theme`) as a pack layer's theme: by
/// scale, then name. Scales it gives nothing for are left out.
pub(crate) fn skin(theme: &wire::UiThemeDesc) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    let mut scale = |key: &str, values: serde_json::Value| {
        if values.as_object().is_some_and(|m| !m.is_empty()) {
            out.insert(key.into(), values);
        }
    };
    scale("colors", json!(theme.colors));
    scale("radius", json!(theme.radius));
    scale("shadow", json!(theme.shadow));
    scale("insetShadow", json!(theme.inset_shadow));
    scale("textShadow", json!(theme.text_shadow));
    out
}

/// The pack the UI draws with: the engine's, with the game's theme values
/// over its theme.
pub(crate) fn pack(theme: Option<&wire::UiThemeDesc>) -> Pack {
    match theme.map(skin).filter(|over| !over.is_empty()) {
        Some(over) => Pack::new(&[
            og_ui::pack::Layer::default_pack(),
            og_ui::pack::Layer {
                theme: over,
                ..Default::default()
            },
        ]),
        None => Pack::default_pack(),
    }
}

/// The theme the UI draws with in the requested contrast: the embedded
/// default's tables (zero JSON parsing) unless the game gave values.
pub(crate) fn pack_compiled_theme(
    theme: Option<&wire::UiThemeDesc>,
    high_contrast: bool,
) -> og_ui::pack::CompiledTheme {
    if theme.is_some() {
        return pack(theme).compiled_theme(high_contrast);
    }
    let blob = og_ui::pack::PackBlob::default_cached();
    let mut theme = blob.theme.clone();
    if high_contrast && !blob.contrast.is_empty() {
        theme.merge(&blob.contrast);
    }
    theme
}

/// The design's motion durations (`--motion-duration-*`) by name, in
/// milliseconds: read once.
pub(crate) fn durations() -> Rc<BTreeMap<String, f32>> {
    thread_local! {
        static READ: Rc<BTreeMap<String, f32>> = Rc::new(og_ui::pack::design::durations());
    }
    READ.with(Rc::clone)
}

/// A texture's size in texels (the render scene's), when it has one.
pub(crate) type TextureSize<'a> = dyn Fn(og_render::TextureHandle) -> Option<(u32, u32)> + 'a;

/// What a class resolver was made for: the font roles, high contrast, size class,
/// exact window (if read), RTL direction, touch mode, reduced-motion preference,
/// and the game's theme values.
pub(super) type Resolved = (
    [String; og_ui::resolver::FONT_ROLES.len()],
    bool,
    SizeClass,
    Option<[f32; 2]>,
    bool,
    bool,
    bool,
    Option<wire::UiThemeDesc>,
);

impl Ui {
    /// Gives the tree the class resolver for the current viewport and settings
    /// when any input changed.
    pub(super) fn resolve(&mut self, engine: u32) {
        let Some(tree) = &mut self.tree else { return };
        let v = frame_of(engine).viewport();
        let window = [v.width, v.height];
        let high = v.high_contrast;
        let touch = tree.is_touch();
        let reduce_motion = settings_of(engine).reduced_motion;
        let at = size_class(&self.widths, &self.dynamic_widths.borrow(), window);
        let exact = self.sized.get().then_some(window);
        let rtl = crate::bind::i18n::rtl(engine);
        let roles = crate::present::faces::roles(engine);
        let theme = crate::engine::engine(engine)
            .ok()
            .and_then(|eng| eng.state.borrow().ui_desc.theme.clone());
        if self
            .resolved
            .as_ref()
            .is_some_and(|(r, h, c, w, l, t, rm, th)| {
                *r == roles
                    && *h == high
                    && *c == at
                    && *w == exact
                    && *l == rtl
                    && *t == touch
                    && *rm == reduce_motion
                    && *th == theme
            })
        {
            return;
        }
        use og_ui::classes::deps;
        let reading = self
            .resolved
            .as_ref()
            .and_then(|(r, h, c, w, l, t, rm, th)| {
                (*r == roles && *h == high && *l == rtl && *rm == reduce_motion && *th == theme)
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
            pack: pack(theme.as_ref()),
            font_roles: roles.clone(),
            high_contrast: high,
            touch,
            reduce_motion,
            rtl,
            window,
            slots: &self.images,
            materials,
            effects: self.pack_effects.clone(),
            left_out: &self.left_out,
            missed: self.missed.clone(),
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
            roles,
            high,
            size_class(&widths, &self.dynamic_widths.borrow(), window),
            exact,
            rtl,
            touch,
            reduce_motion,
            theme,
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
