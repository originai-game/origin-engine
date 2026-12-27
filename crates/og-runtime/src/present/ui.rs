//! og-ui's new core behind the runtime's UI entry points: the TSX
//! renderer's op batches build its tree (`og.ui` ops), and the game's
//! presentation sources stay in TypeScript; this host retains only their
//! opaque OGWire checkpoint. At the end of the UI's tick the tree takes the frame's
//! input, lays out and paints into its arena, which the render scene's
//! paint pass draws at the UI's layer (`widgets::emit`).

use crate::host::wire;
use og_ui::pack::Pack;
use og_ui::tree::Tree;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What the probe reads of the last frames (`og.ui.next.*` spans).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Spans {
    /// Making the tree, at the first op batch.
    pub build: f64,
    pub build_allocations: usize,
    /// The last frame: all of it, its commit and its layout and paint.
    pub frame: f64,
    pub commit: f64,
    pub layout: f64,
    pub allocations: usize,
    pub elements: usize,
    pub ops_applied: u32,
}

pub(crate) struct Ui {
    tree: Option<Tree>,
    /// Presented between ticks (`modules::still_ui`).
    pub(crate) still: bool,
    /// What the tree's class resolver was made for ([`Ui::sized`]): the
    /// font roles, high contrast, the UI box's size class and its exact size
    /// when a class reads it.
    resolved: Option<Resolved>,
    /// Whether a class the resolver resolved reads the window's exact size
    /// (`w-screen`, `h-[16vh]`): then every resize resolves again.
    sized: Rc<std::cell::Cell<bool>>,
    /// The widths the resolver's theme breaks at (CSS px).
    widths: Vec<f32>,
    /// Dynamic arbitrary viewport width thresholds (`min-[...]:`, `max-[...]:`)
    /// discovered while resolving classes.
    dynamic_widths: Rc<RefCell<Vec<f32>>>,
    /// Dynamic `@container` query width thresholds shared with the tree.
    container_widths: Rc<RefCell<Vec<f32>>>,
    /// The default pack images' texture slots by `src`, and the configured
    /// feedback (UiDesc.feedback) they and the sound and haptic tables were loaded for ([`pack_images`]).
    images: BTreeMap<String, u32>,
    images_for: Option<Vec<wire::UiFeedback>>,
    /// The pack's assets still on their way when [`pack_images`] last ran
    /// (the web reads its icons and sounds after the boot): it runs again
    /// once they landed.
    awaited: Vec<String>,
    /// The pack's glyph art (its `icons`), texture slots by og-input's
    /// glyph name (`xbox.a`, `key.keye`), loaded with its images.
    icons: BTreeMap<String, u32>,
    /// A TSX op batch or a document mount reached the core: it draws, so
    /// [`pack_images`] loads the pack's images. A core that only keeps the
    /// game's stores draws nothing and loads none (a game without a UI
    /// cooks no pack images).
    pub(crate) draws: bool,
    /// The screen transition cover a timeline set this tick, taken at its
    /// end ([`cover`]).
    cover: Option<og_ui::cover::Cover>,
    /// The virtual cursor og.ui.setVirtualCursor declared this tick,
    /// taken at its end.
    vcursor: Option<og_ui::tree::VirtualCursorDesc>,
    /// The pack's sounds with their clips loaded, by scope and event,
    /// loaded with its images ([`pack_images`]).
    sounds: Rc<og_ui::tree::SoundTable>,
    /// The pack's haptics by scope and event, loaded with its images.
    haptics_table: Rc<og_ui::tree::HapticTable>,
    /// Pack-authored custom `@keyframes` tracks loaded from the active style pack.
    keyframes: Vec<Vec<og_ui::motion::KeyframeStop>>,
    /// Warnings of a build an op batch made, for the tick's end.
    held: Vec<String>,
    /// Opaque OGWire presentation checkpoint; values and graph live in TS.
    pub(crate) store: Vec<u8>,
    pub(crate) store_restored: bool,
    /// What the tree last painted (og-draw's arena), swapped into the
    /// render scene when it is newer (`widgets::emit`); its generation is
    /// counted here, across trees.
    pub paint: og_render::paint::Paint,
    /// The last paint's generation: each paint's is newer than any the
    /// scene holds.
    generation: u64,
    pub spans: Spans,
    /// Whether the body font draws (has a handle in the scene).
    font: bool,
    /// The accessibility tree the host's mirror was last sent.
    a11y: og_ui::a11y::Tree,
    /// The render state's textures by Texture handle index, as of this
    /// frame: what the tree's images resolve their sources against (the
    /// tree paints while the render state is borrowed).
    textures: Rc<RefCell<Slots<SizedTexture>>>,
    materials: Rc<RefCell<super::ui_draw::MaterialAssets>>,
    /// Pack resources by canonical ID; scheme and state selection lives in classes.
    pack_materials: BTreeMap<String, u64>,
    pack_effects: BTreeMap<String, u64>,
    /// The pack's images, materials and effects the bundle does not hold,
    /// by canonical ID, and why the classes that name one draw nothing.
    left_out: std::collections::BTreeSet<String>,
    missed: Rc<RefCell<Vec<String>>>,
    /// Unscaled UI clock, also advanced when the retained paint is unchanged.
    pub(crate) time: f32,
    /// Monotonic revision bumped whenever `textures` or any texture dimension changes.
    texture_sizes_rev: u64,
    /// Monotonic revision bumped when `UiInputSnapshot::touch_zones` changes.
    control_zones_rev: u32,
    last_zones_hash: u64,
    /// Monotonic revision bumped on `restore_checkpoint` (published to `FrameHeader`).
    store_restored_rev: u32,
    /// The og-ui unit the tree lays out in (`UiFrame::unit`): its CSS px
    /// are that many of the surface's, as og-ui's are, so `unitScale`
    /// and a large surface enlarge it. What leaves the tree for the
    /// surface (zones, the probe's and the mirror's boxes) is scaled by it.
    unit: f32,
    /// The device whose bindings the `<Glyph>` nodes show, and the
    /// bindings' revision they show ([`og_input::ActionMap::bindings_rev`]).
    device: Option<(og_input::Device, u64)>,
    /// UI actions the probe fired between ticks (`ui:action`): the tree
    /// takes them at the next tick's end.
    pub(crate) fired: Vec<String>,
    /// The left stick's held direction and when it moves the focus again.
    stick: Option<(og_ui_model::UiNav, f64)>,
    /// The d-pad's held direction and when it repeats focus navigation.
    dpad: Option<(og_ui_model::UiNav, f64)>,
    /// Held arrow key (outside text inputs) and when it repeats menu navigation.
    key_nav: Option<(&'static str, f64)>,
    /// og.ui.feedback's plays and haptic patterns since they were taken,
    /// its picks' generator, and the player's haptic strength
    /// (og.ui.setHaptics, 0 to 1).
    plays: Vec<og_ui::tree::Play>,
    haptics: Vec<og_ui_model::Haptic>,
    feedback_rng: u64,
    pub(crate) haptic_strength: f32,
    pub(crate) pending_ops: u32,
}

mod checkpoint;
mod probe;
mod style;
use crate::world::assets::Slots;
pub(crate) use checkpoint::{
    cover, cursor, node_rect, set_virtual_cursor, sighting, virtual_cursor,
};
pub use probe::CheckPaint;
use style::{Resolved, TextureSize};

/// A texture and its size in texels (0 unknown): `object-*` fits an image's
/// source by it.
type SizedTexture = (og_render::TextureHandle, [f32; 2]);
pub(crate) use style::{durations, glyph_of, pack_compiled_theme, pack_images, skin};

/// Engine `engine`'s UI frame, as og.ui.begin recorded it last; the
/// default without the engine.
fn frame_of(engine: u32) -> crate::bind::modules::UiFrame {
    crate::engine::engine(engine).map_or_else(
        |_| Default::default(),
        |eng| eng.state.borrow().ui_frame.clone(),
    )
}

/// Op-batch measurement and the painted frame use the same layout inputs.
fn layout_settings(
    tree: &mut Tree,
    engine: u32,
    frame: &crate::bind::modules::UiFrame,
    text_scale: f32,
) {
    let v = frame.viewport();
    tree.resize(v.width, v.height);
    let safe = v.env_insets();
    let hud = v.hud_insets(og_ui_model::HUD_MAX_ASPECT);
    tree.set_insets(
        [safe.top, safe.right, safe.bottom, safe.left],
        [hud.top, hud.right, hud.bottom, hud.left],
    );
    tree.set_density(None);
    let dpr = if frame.css.dpr > 0.0 {
        frame.css.dpr
    } else {
        1.0
    };
    tree.set_scale(dpr * frame.unit.max(1.0));
    tree.set_text_scale(text_scale);
    tree.set_writing(
        crate::bind::i18n::direction(engine),
        &crate::bind::i18n::language(engine),
    );
}

/// Engine `engine`'s UI settings under the frame's viewport; the default
/// desc's when the engine is gone.
fn settings_of(engine: u32) -> crate::bind::modules::UiSettings {
    match crate::engine::engine(engine) {
        Ok(eng) => {
            let f = eng.state.borrow().ui_frame.clone();
            crate::bind::modules::settings(&eng, &f.css, f.unit)
        }
        Err(_) => crate::bind::modules::UiSettings::of(&wire::UiDesc::default(), (false, false)),
    }
}

fn allocations() -> usize {
    og_core::alloc::thread_allocations()
}

impl Ui {
    /// Whether what the tree last painted is behind the pack's pictures:
    /// some landed since ([`pack_images`]).
    pub(crate) fn outdated(&self) -> bool {
        self.tree.is_some() && self.resolved.is_none()
    }

    pub(crate) fn invalidate_resolver(&mut self) {
        self.resolved = None;
        self.images_for = None;
    }

    pub(crate) fn new() -> Ui {
        Ui {
            tree: None,
            resolved: None,
            sized: Rc::default(),
            widths: Vec::new(),
            dynamic_widths: Rc::default(),
            container_widths: Rc::default(),
            images: BTreeMap::new(),
            images_for: None,
            awaited: Vec::new(),
            icons: BTreeMap::new(),
            draws: false,
            cover: None,
            vcursor: None,
            sounds: Rc::default(),
            haptics_table: Rc::default(),
            keyframes: Vec::new(),
            held: Vec::new(),
            store: Vec::new(),
            store_restored: false,
            paint: og_render::paint::Paint::default(),
            spans: Spans::default(),
            font: false,
            device: None,
            still: false,
            stick: None,
            dpad: None,
            key_nav: None,
            fired: Vec::new(),
            plays: Vec::new(),
            haptics: Vec::new(),
            feedback_rng: 0,
            haptic_strength: 1.0,
            pending_ops: 0,
            a11y: og_ui::a11y::Tree::new(),
            textures: Rc::default(),
            materials: Rc::default(),
            pack_materials: BTreeMap::new(),
            pack_effects: BTreeMap::new(),
            left_out: Default::default(),
            missed: Rc::default(),
            time: 0.0,
            texture_sizes_rev: 0,
            control_zones_rev: 0,
            last_zones_hash: 0,
            store_restored_rev: 0,
            generation: 0,
            unit: 1.0,
        }
    }

    /// Makes the tree when there is none: its documents' mounts
    /// instantiated, ready for op batches. Its time and allocations are
    /// the build's.
    fn build(&mut self, engine: u32, now: &dyn Fn() -> f64) {
        if self.tree.is_some() {
            return;
        }
        let a0 = allocations();
        let t0 = now();
        let mut tree = Tree::new();
        tree.set_sounds(self.sounds.clone());
        tree.set_haptics(self.haptics_table.clone());
        tree.set_keyframes(self.keyframes.clone());
        tree.set_container_thresholds(self.container_widths.clone());
        // An image's source is a Texture handle (`og.load.texture`, a
        // video player's texture).
        let textures = self.textures.clone();
        tree.set_textures(Box::new(move |handle| {
            crate::world::assets::index_of(handle)
                .and_then(|i| textures.borrow().get(i).map(|(t, size)| (t.slot(), *size)))
                .unwrap_or_default()
        }));
        let materials = self.materials.clone();
        tree.set_materials(Box::new(move |text| {
            super::ui_draw::resolve_material(&materials.borrow(), text)
        }));
        self.tree = Some(tree);
        self.resolved = None;
        self.resolve(engine);
        // A new arena: the mirror is sent its whole tree again.
        self.a11y.reset();
        self.spans.build = now() - t0;
        self.spans.build_allocations = allocations() - a0;
    }

    /// An op batch of the TS renderer, applied to
    /// the tree now: the first one makes the tree, so a mount pays for its
    /// build while the game loads. Layout subscribers measure here so their
    /// resulting ops settle in the TS flush loop before painting. The reply
    /// is the events since the last batch, or the refusal of an op.
    pub(crate) fn ops(
        &mut self,
        engine: u32,
        ops: &[og_api::wire::UiOp],
        faces: &mut super::faces::Faces,
    ) -> og_api::wire::UiPatchReply {
        let settings = settings_of(engine);
        self.build(engine, &crate::author::probe::now_ms);
        self.resolve(engine);
        let tree = self.tree.as_mut().expect("built above");
        match tree.apply(ops) {
            Ok(()) => {
                self.pending_ops = self.pending_ops.saturating_add(ops.len() as u32);
                if tree.has_layout_listeners() {
                    layout_settings(tree, engine, &frame_of(engine), settings.text_scale);
                    tree.measure(&mut faces.collection);
                }
                og_api::wire::UiPatchReply {
                    events: tree.take_events(),
                    ..Default::default()
                }
            }
            Err(refusal) => og_api::wire::UiPatchReply {
                refusal,
                ..Default::default()
            },
        }
    }

    /// The characters the tree's texts drew that no face has, so an
    /// installed font pack that covers them loads.
    pub(crate) fn take_missing(&mut self) -> Vec<char> {
        self.tree
            .as_mut()
            .map(Tree::take_missing)
            .unwrap_or_default()
    }

    /// Refreshes active touch zones on the tree and exports a read-only
    /// [`og_ui_model::UiInputSnapshot`] in surface CSS pixels for `HostInputRouter`.
    pub(crate) fn export_input_snapshot(&mut self) -> og_ui_model::UiInputSnapshot {
        match &mut self.tree {
            Some(tree) => {
                let _ = tree.take_zones();
                tree.export_input_snapshot(self.unit)
            }
            None => og_ui_model::UiInputSnapshot {
                unit: self.unit,
                ..og_ui_model::UiInputSnapshot::default()
            },
        }
    }

    /// Applies visual-only touch zone feedback returned from `HostInputRouter`.
    pub(crate) fn apply_zone_feedback(&mut self, states: &[og_ui_model::UiZoneFeedback]) {
        if let Some(tree) = &mut self.tree {
            tree.apply_zone_feedback(states, self.unit);
        }
    }

    /// The traumas the trees' `<Effect>`s' shakes added this tick.
    pub(crate) fn take_shakes(&mut self) -> Vec<f32> {
        self.tree
            .as_mut()
            .map(|t| t.take_shakes())
            .unwrap_or_default()
    }

    /// Whether any UI modal is currently active (drives non-clobbering audio ducking).
    pub(crate) fn has_modal(&self) -> bool {
        self.tree.as_ref().is_some_and(|t| t.has_modal())
    }

    /// The sounds the tree's controls, effects and og.ui.feedback played
    /// this frame (the pack's and the effects').
    pub(crate) fn take_sounds(&mut self) -> Vec<og_ui::tree::Play> {
        let mut out = std::mem::take(&mut self.plays);
        if let Some(t) = self.tree.as_mut() {
            out.extend(t.take_sounds());
        }
        out
    }

    /// og.ui.feedback: UI event `event`'s pack sound (falling back along
    /// [`og_ui::pack::sound_fallback`]), its pitch at `rise` of its
    /// range when given, and its haptic pattern at the player's strength.
    pub(crate) fn feedback(&mut self, event: &str, rise: Option<f32>) {
        if event == "trauma" {
            if let Some(t) = self.tree.as_mut() {
                t.add_ui_trauma(rise.unwrap_or(0.5));
            }
            return;
        }
        let cue = og_ui::tree::heard(&self.sounds, &[og_ui::tree::SKIN_SCOPE, ""], event);
        if let Some(play) = cue.and_then(|c| c.pick(&mut self.feedback_rng, rise)) {
            self.plays.push(play);
        }
        let mut h = og_ui::tree::felt(&self.haptics_table, &[og_ui::tree::SKIN_SCOPE, ""], event)
            .unwrap_or_else(|| {
                if matches!(event, "hover" | "focus" | "tick") {
                    og_ui_model::Haptic::NONE
                } else {
                    std::iter::successors(Some(event), |ev| og_ui::pack::sound_fallback(ev))
                        .map(og_ui_model::event_haptic)
                        .find(|h| h.count > 0)
                        .unwrap_or(og_ui_model::Haptic::NONE)
                }
            });
        let k = self.haptic_strength;
        if h.count > 0 && k > 0.0 && self.haptics.len() < 16 {
            for p in &mut h.pulses {
                p.low *= k;
                p.high *= k;
            }
            self.haptics.push(h);
        }
    }

    /// The haptic patterns og.ui.feedback and the tree's controls played
    /// since the last take, scaled by the player's haptic strength.
    pub(crate) fn take_haptics(&mut self) -> Vec<og_ui_model::Haptic> {
        let mut out = std::mem::take(&mut self.haptics);
        if let Some(t) = self.tree.as_mut() {
            let tree_haptics = t.take_haptics();
            let k = self.haptic_strength;
            if k > 0.0 {
                for mut h in tree_haptics {
                    if out.len() >= 16 {
                        break;
                    }
                    if h.count > 0 {
                        for p in &mut h.pulses {
                            p.low *= k;
                            p.high *= k;
                        }
                        out.push(h);
                    }
                }
            }
        }
        out
    }

    /// The string tables the batches since the last call named, for the
    /// caller to register once it no longer holds the render state.
    pub(crate) fn take_strings(&mut self) -> Vec<String> {
        self.tree
            .as_mut()
            .map(Tree::take_strings)
            .unwrap_or_default()
    }

    /// The UI's tick is ending: the tree takes the frame's input, lays
    /// out and paints. `time` is the UI tick's end in seconds, unscaled,
    /// which motion samples at, and `tick` its number, which `<Effect>`
    /// step to; `emitters` answers what a handle the game holds plays (a
    /// loaded emitter, or a composed effect's emitters); `now` times the spans only.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn end(
        &mut self,
        engine: u32,
        (faces, atlas, icons): (
            &mut super::faces::Faces,
            &mut og_render::glyphs::Atlas,
            &og_ui::icons::IconAtlas,
        ),
        view: Option<og_ui::view::WorldView>,
        (textures, size_of): (&Slots<og_render::TextureHandle>, &TextureSize<'_>),
        (time, tick): (f64, u64),
        tps: u32,
        effects: &dyn Fn(f64) -> Option<og_ui::tree::EffectSource>,
        now: &dyn Fn() -> f64,
        world: Option<&dyn Fn(u64) -> Option<og_core::glam::Vec3>>,
        occluded: &mut dyn FnMut(og_core::glam::Vec3, og_core::glam::Vec3, Option<u64>) -> bool,
    ) -> Vec<String> {
        self.time = time as f32;
        let mut warnings = std::mem::take(&mut self.held);
        let settings = settings_of(engine);
        // A timeline's transition covers the frame with no UI mounted too:
        // an empty tree draws it.
        let cover = self.cover.take();
        if cover.is_none() && self.tree.is_none() {
            // The atlas's frame passes without a UI too: world and overlay
            // text's plots age by it.
            atlas.advance();
            return warnings;
        }
        self.build(engine, now);
        self.resolve(engine);
        warnings.append(&mut self.held);
        let a0 = allocations();
        let t0 = now();
        // The viewport and the input are in og-ui units already (the UI
        // frame's): the tree lays out in them.
        let frame = frame_of(engine);
        self.unit = frame.unit.max(1.0);
        self.take_textures(textures, size_of);
        let Some(tree) = &mut self.tree else {
            atlas.advance();
            return warnings;
        };
        let v = frame.viewport();
        layout_settings(tree, engine, &frame, settings.text_scale);
        tree.set_time(time, settings.reduced_motion);
        // The `<Effect>` nodes step to the tick's number, and one that
        // waits for what it plays reads it from the loaded ones.
        tree.set_tick(tick, tps);
        if tree.wants_effects() {
            for line in tree.resolve_effects(effects) {
                warnings.push(format!(
                    "og.ui: an <Effect>'s `{line}` does not draw in the UI: its emitters (shape, emission, motion and look over life), flipbooks, glows, sounds, shakes and events do"
                ));
            }
        }
        tree.set_cover(cover, settings.reduced_motion);
        // Anchored nodes where the tick's camera sees their entity or point,
        // and whether drawn geometry stands in
        // front of the ones that ask; none without a camera or a world.
        let (w, h) = (v.width, v.height);
        tree.set_world_view(view);
        tree.place_anchors(|target, lift, ask| {
            let (view, world) = (view.as_ref()?, world?);
            let (p, skip) = match target {
                og_ui::tree::AnchorTarget::Entity(bits) => (world(bits)?, Some(bits)),
                og_ui::tree::AnchorTarget::Point(p) => (p.into(), None),
                // The tree places a node anchored to a UI node itself.
                og_ui::tree::AnchorTarget::Node(_) => return None,
            };
            let world_point = p.to_array();
            let p = p + og_core::glam::Vec3::from(lift);
            let mut seen = sighting(view, p, w, h);
            seen.world = world_point;
            if ask && !seen.behind {
                // From the eye, or along the view axis for an orthographic one.
                let from = if view.orthographic {
                    p - view.forward * seen.depth
                } else {
                    view.eye
                };
                seen.occluded = occluded(from, p, skip);
            }
            Some(seen)
        });
        // The pointer, in the units og-ui's input is in, on the tree's
        // surface: a press and a release over one element click it.
        let input = &frame.input;
        // og-input's actions this tick: the UI's built-in ones (`ui`
        // context) and the game's, the device used last and the bindings'
        // revision.
        let map = crate::engine::engine(engine)
            .ok()
            .and_then(|eng| eng.state.borrow().actions.clone());
        let map = map.as_ref().map(og_input::actions::lock);
        let device = map
            .as_ref()
            .map_or(og_input::Device::KeyboardMouse, |m| m.device());
        let rev = map.as_ref().map_or(0, |m| m.bindings_rev());
        // Between ticks its actions still hold the last tick's edges.
        let still = self.still;
        let state = |name: &str| {
            map.as_ref()
                .filter(|_| !still)
                .and_then(|m| m.state(name))
                .unwrap_or_default()
        };
        let mut fired: Vec<String> = std::mem::take(&mut self.fired);
        for a in og_input::ui_actions() {
            if state(&a.name).pressed && !fired.contains(&a.name) {
                fired.push(a.name);
            }
        }
        // A finger pans what scrolls and long-presses.
        tree.set_device(device == og_input::Device::Touch, device.is_pad());
        // A pad's virtual cursor turns pad 0 into this pointer while it
        // shows (its A the button, its right stick the wheel).
        let g = &input.gamepad;
        let a = og_input::frame::GamepadFrame::A;
        let mut pad = og_ui::tree::CursorPad {
            stick: [g.stick.x, g.stick.y],
            stick_r: [g.stick_r.x, g.stick_r.y],
            a_pressed: g.pressed & a != 0,
            a_held: g.held & a != 0,
        };
        let mut ptr = og_ui::tree::CursorPointer {
            x: input.pointer.x,
            y: input.pointer.y,
            inside: input.pointer_inside,
            pressed: input.pressed,
            released: input.released,
            wheel: [input.wheel.x, input.wheel.y],
        };
        let a_was = pad.a_pressed || pad.a_held;
        tree.virtual_cursor(self.vcursor.take(), &mut pad, &mut ptr, tps);
        // A press the cursor took confirms nothing at the focus.
        let a_taken = a_was && !(pad.a_pressed || pad.a_held);
        // A pointer not over the surface (never come, or gone out) hovers
        // nothing, as a page's after pointerleave: not what lies at its
        // last place, or at the origin before it first moves.
        let (px, py) = if ptr.inside || ptr.pressed || ptr.released {
            (ptr.x, ptr.y)
        } else {
            (f32::MIN, f32::MIN)
        };
        tree.pointer(px, py, ptr.pressed, ptr.released);
        // A right click asks the node under it for its context menu.
        if input.secondary_pressed {
            tree.context_menu(ptr.x, ptr.y);
        }
        // Every finger: pinches, turns and swipes on the elements they
        // went down on.
        if tree.has_ops() {
            let p = &input.pointers;
            let ui_pointers = og_ui_model::UiPointers {
                pressed: p.pressed,
                held: p.held,
                released: p.released,
                positions: [
                    p.position0.to_array(),
                    p.position1.to_array(),
                    p.position2.to_array(),
                    p.position3.to_array(),
                    p.position4.to_array(),
                ],
            };
            tree.touches(&ui_pointers);
        }
        // Op nodes take the wheel, the keys, the UI's input actions and an
        // assistive technology's requests; the `<Glyph>` nodes follow the
        // device.
        if tree.has_ops() {
            tree.wheel(ptr.x, ptr.y, ptr.wheel[0], ptr.wheel[1]);
            // An assistive technology's (or an agent's) requests come
            // first, so text typed in the same frame goes where it focused.
            for ask in &input.a11y {
                let Some(node) = og_ui::a11y::target(&ask.path) else {
                    continue;
                };
                match ask.act {
                    og_input::A11yAct::Focus => tree.a11y_focus(node),
                    // A reader's activation lands where its cursor is: the
                    // focus moves there, as a press on it moves it.
                    og_input::A11yAct::Activate => {
                        tree.a11y_focus(node);
                        _ = tree.a11y_act(node, None);
                    }
                    og_input::A11yAct::Increment => _ = tree.a11y_act(node, Some(true)),
                    og_input::A11yAct::Decrement => _ = tree.a11y_act(node, Some(false)),
                    og_input::A11yAct::Agent => _ = tree.agent(node, &ask.name, &ask.value),
                    og_input::A11yAct::Release => _ = tree.a11y_release(node),
                }
            }
            // Typed text and IME preedit go into the focused `Input` before
            // its keys edit it.
            tree.text_frame(&input.text, input.composition.as_deref());
            // A control a live gameplay map binds ahead of the UI's (arrows
            // that steer, Space that fires, the stick or d-pad that flies) is
            // that map's: it neither moves the UI's focus nor presses the
            // focused control, unless an `Input` is taking text.
            let claimed = |c: &str| map.as_ref().is_some_and(|m| m.claims(c));
            for code in &input.keys_pressed {
                if tree.text_target().is_none() && claimed(code) {
                    continue;
                }
                tree.key(code, input.shift, input.ctrl, input.alt, input.meta);
            }
            for name in &fired {
                if !(a_taken && name == "confirm") {
                    tree.action_from(name, device.is_pad());
                }
            }
            let d = durations();
            let ms = |name: &str, or: f32| d.get(name).copied().unwrap_or(or);
            let (fast, slow) = (ms("fast", 180.0), ms("slow", 400.0));
            let (fast_s, slow_s) = (f64::from(fast) / 1000.0, f64::from(slow) / 1000.0);
            // Menu arrow key hold-repeat (outside `<Input>` text editing).
            if tree.text_target().is_some() {
                self.key_nav = None;
            } else {
                const NAV_KEYS: [&str; 4] = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"];
                let pressed_nav = NAV_KEYS
                    .iter()
                    .copied()
                    .find(|&code| input.keys_pressed.contains(&code) && !claimed(code));
                if let Some(code) = pressed_nav {
                    self.key_nav = Some((code, time + slow_s));
                } else if let Some((code, next)) = self.key_nav {
                    if input.keys_held.contains(&code) && !claimed(code) {
                        if time >= next {
                            tree.key(code, input.shift, input.ctrl, input.alt, input.meta);
                            self.key_nav = Some((code, next + fast_s));
                        }
                    } else {
                        self.key_nav = None;
                    }
                }
            }
            // The d-pad moves the focus on each press and repeats while held
            // after `slow` every `fast`; the left stick past half-way on its
            // dominant axis follows the same cadence.
            let g = &input.gamepad;
            use og_input::frame::GamepadFrame as Pad;
            use og_ui_model::UiNav as Nav;
            let dpad_dirs = [
                (Pad::UP, Nav::Up, "pad.up"),
                (Pad::DOWN, Nav::Down, "pad.down"),
                (Pad::LEFT, Nav::Left, "pad.left"),
                (Pad::RIGHT, Nav::Right, "pad.right"),
            ];
            let mut dpad_pressed: Option<Nav> = None;
            for (bit, nav, control) in dpad_dirs {
                if g.pressed & bit != 0 && !claimed(control) {
                    tree.nav(nav);
                    dpad_pressed = Some(nav);
                }
            }
            if let Some(nav) = dpad_pressed {
                self.dpad = Some((nav, time + slow_s));
            } else if let Some((held_nav, next)) = self.dpad {
                let still_held = dpad_dirs.iter().any(|&(bit, nav, control)| {
                    nav == held_nav && g.held & bit != 0 && !claimed(control)
                });
                if still_held {
                    if time >= next {
                        tree.nav(held_nav);
                        self.dpad = Some((held_nav, next + fast_s));
                    }
                } else {
                    self.dpad = None;
                }
            } else {
                let held_nav = dpad_dirs.iter().find_map(|&(bit, nav, control)| {
                    (g.held & bit != 0 && !claimed(control)).then_some(nav)
                });
                if let Some(nav) = held_nav {
                    self.dpad = Some((nav, time + slow_s));
                }
            }
            let [sx, sy] = pad.stick;
            let dir = if sx.abs().max(sy.abs()) < 0.5 || claimed("pad.leftXY") {
                None
            } else if sx.abs() > sy.abs() {
                Some(if sx > 0.0 { Nav::Right } else { Nav::Left })
            } else {
                Some(if sy > 0.0 { Nav::Down } else { Nav::Up })
            };
            tree.repeat_text_keys(
                &input.keys_held,
                &input.keys_pressed,
                input.shift,
                input.ctrl,
                input.alt,
                input.meta,
                slow_s,
                fast_s,
            );
            self.stick = match (dir, self.stick) {
                (None, _) => None,
                (Some(dir), Some((held, next))) if held == dir => {
                    if time >= next {
                        tree.nav(dir);
                        Some((dir, next + fast_s))
                    } else {
                        Some((dir, next))
                    }
                }
                (Some(dir), _) => {
                    tree.nav(dir);
                    Some((dir, time + slow_s))
                }
            };
            // Right-stick scrolling when no virtual cursor is active: scrolls
            // the focused element's enclosing scroller or the top modal's main scroller.
            if !tree.virtual_cursor_at().is_some_and(|(_, shown)| shown) && !claimed("pad.rightXY")
            {
                let [rx, ry] = pad.stick_r;
                let mag = (rx * rx + ry * ry).sqrt();
                if mag > 0.25 {
                    let amount = ((mag - 0.25) / 0.75).min(1.0);
                    let speed = 720.0 * amount * amount / (tps.max(1) as f32);
                    tree.scroll_focused_or_top((rx / mag) * speed, (ry / mag) * speed);
                }
            }
            tree.input_done_with(
                &|a| state(a).down && !(a_taken && a == "confirm"),
                Some(&input.keys_held),
            );
            // A rebind shows on the next frame, as a device change does:
            // og-input's bindings revision moves with every rebind.
            let shown = (device, rev);
            if tree.glyphs_wanted() || self.device != Some(shown) {
                self.device = Some(shown);
                let icons = &self.icons;
                tree.set_glyphs(&|action| {
                    let g = map.as_ref().and_then(|m| glyph_of(m, action, device))?;
                    // On touch it is the action's label, which may be a string's id.
                    let text = if device == og_input::Device::Touch {
                        crate::bind::i18n::label(engine, &g.text)
                    } else {
                        g.text
                    };
                    Some((text, icons.get(&g.icon).copied().unwrap_or(0)))
                });
            }
        }
        let t1 = now();
        self.font = faces.any();
        let (_, painted) = tree.present(&mut faces.collection, atlas, icons);
        warnings.extend(
            tree.take_warnings()
                .into_iter()
                .map(|w| format!("og.ui: {w}")),
        );
        warnings.append(&mut self.missed.borrow_mut());
        // The atlas's frame: a plot no text read for long enough empties.
        atlas.advance();
        let t2 = now();
        if painted {
            self.take_paint();
        }
        let allocated = allocations() - a0;
        self.spans.frame = t2 - t0;
        self.spans.commit = t1 - t0;
        self.spans.layout = t2 - t1;
        self.spans.allocations = allocated;
        self.spans.elements = self.tree.as_ref().map_or(0, Tree::len);
        self.spans.ops_applied = std::mem::take(&mut self.pending_ops);
        warnings
    }

    /// The overlay takes the tree's paint, a copy of the one it keeps, and
    /// the tree reuses the old one's capacity.
    fn take_paint(&mut self) {
        let Some(tree) = &mut self.tree else { return };
        // Numbered here: after `widgets::emit` swaps, `self.paint` is
        // the scene's older arena, whose generation is behind.
        self.generation += 1;
        std::mem::swap(&mut self.paint, &mut tree.drawn);
        self.paint.generation = self.generation;
    }

    /// The renderer's textures as they are now, for the tree to fit its
    /// images to; whether one came, went or changed its size. A steady frame
    /// allocates nothing here and paints nothing again.
    fn take_textures(
        &mut self,
        textures: &Slots<og_render::TextureHandle>,
        size_of: &TextureSize<'_>,
    ) -> bool {
        let sized = |&h: &og_render::TextureHandle| -> SizedTexture {
            let size = size_of(h).map_or([0.0; 2], |(w, h)| [w as f32, h as f32]);
            (h, size)
        };
        let now = textures.iter().map(|(i, h)| (i, sized(h)));
        if now.eq(self.textures.borrow().iter().map(|(i, t)| (i, *t))) {
            return false;
        }
        *self.textures.borrow_mut() = textures.map(sized);
        self.texture_sizes_rev = self.texture_sizes_rev.wrapping_add(1);
        if let Some(tree) = &mut self.tree {
            tree.repaint_images();
        }
        true
    }

    /// The presentation barrier's: the UI is painted with the glyphs its
    /// texts wait for, and its images fitted to the textures that came since
    /// it was presented ([`Tree::settle`]).
    pub(crate) fn settle(
        &mut self,
        faces: &mut super::faces::Faces,
        atlas: &mut og_render::glyphs::Atlas,
        icons: &og_ui::icons::IconAtlas,
        (textures, size_of): (&Slots<og_render::TextureHandle>, &TextureSize<'_>),
    ) {
        let images = self.take_textures(textures, size_of);
        let drew = self
            .tree
            .as_mut()
            .is_some_and(|t| t.settle(images, &mut faces.collection, atlas, icons));
        if drew {
            self.take_paint();
        }
    }

    /// The UI events every control has a sound for (`hover`, `press`…).
    pub(crate) fn pack_sound_events(&self) -> Vec<String> {
        let mut events: Vec<String> = [og_ui::tree::SKIN_SCOPE, ""]
            .iter()
            .filter_map(|scope| self.sounds.get(*scope))
            .flat_map(|events| events.keys().cloned())
            .collect();
        events.sort_unstable();
        events.dedup();
        events
    }

    /// The surface the tree lays out on, CSS px: what its anchors project
    /// onto.
    pub(crate) fn surface(&self) -> Option<(f32, f32)> {
        self.tree.as_ref().map(|t| t.size())
    }
}

/// The binary, host-neutral retained UI protocol.
pub fn og_engine_ui_patch(world: u32, bytes: &[u8]) -> Vec<u8> {
    let patch = match og_api::wire::decode::<og_api::wire::UiPatch>(Some(bytes), "UI patch") {
        Ok(patch) => patch,
        Err(refusal) => {
            return og_api::wire::encode_value(&og_api::wire::UiPatchReply {
                refusal,
                ..Default::default()
            });
        }
    };
    match crate::engine::engine(world) {
        // A world: the TS renderer's ops and the game's stores.
        Ok(eng) => {
            // Drain any queued TickCommandBuffer ops first so synchronous UI patches
            // never overtake buffered CMD_UI_PATCH_SLICE ops in FIFO order.
            if let Err(err) = crate::data_plane::command_buffer::flush_commands_inner(world) {
                return og_api::wire::encode_value(&og_api::wire::UiPatchReply {
                    refusal: err.to_string(),
                    ..Default::default()
                });
            }
            // Before the first tick og.ui.begin has recorded no frame: a
            // mount's batches resolve and measure on the surface as it is
            // now, in its unit, never on an empty frame.
            if eng.state.borrow().ui_frame.tick == 0 {
                let css = crate::bind::modules::viewport_of(world);
                let unit = crate::bind::modules::unit_of(&eng, &css);
                let frame = &mut eng.state.borrow_mut().ui_frame;
                (frame.css, frame.unit) = (css, unit);
            }
            if !patch.stores {
                eng.render
                    .borrow_mut_detached()
                    .ui
                    .get_or_insert_with(|| Box::new(Ui::new()))
                    .draws = true;
                pack_images(world);
            }
            let (reply, tables) = {
                let mut rs = eng.render.try_borrow_inputs().expect("render state");
                let (next, ui_faces) = patch_inputs(&mut rs);
                if patch.stores {
                    let checkpoint = if next.store_restored {
                        next.store_restored = false;
                        Some(next.store.clone())
                    } else {
                        if let Some(checkpoint) = patch.checkpoint {
                            next.store = checkpoint;
                        }
                        None
                    };
                    (
                        og_api::wire::UiPatchReply {
                            checkpoint,
                            ..Default::default()
                        },
                        Vec::new(),
                    )
                } else {
                    let reply = next.ops(world, &patch.ops, ui_faces);
                    crate::data_plane::frame_header::update(|h| {
                        h.ui_events_pending = 0;
                    });
                    (reply, next.take_strings())
                }
            };
            // Its components' string tables, registered once the render
            // state is free (a table's locale may load its fonts).
            crate::bind::i18n::component_tables(&eng, tables);
            og_api::wire::encode_value(&reply)
        }
        Err(refusal) => og_api::wire::encode_value(&og_api::wire::UiPatchReply {
            refusal,
            ..Default::default()
        }),
    }
}

/// Patches mutate the tick's UI tree and only read the submitted material
/// definitions. Painting into the glyph atlas still needs a joined scene.
fn patch_inputs(rs: &mut super::extract::RenderState) -> (&mut Ui, &mut super::faces::Faces) {
    let super::extract::RenderState {
        ui,
        ui_draw,
        ui_faces,
        scene,
        backend,
        pending_frame,
        ..
    } = rs;
    let inputs = if pending_frame.is_some() {
        backend
            .as_ref()
            .and_then(|b| b.submitted_frame())
            .expect("frame inputs")
            .scene
    } else {
        &*scene
    };
    let next = ui.get_or_insert_with(|| Box::new(Ui::new()));
    next.sync_materials(ui_draw, inputs);
    (next, ui_faces)
}

impl Ui {
    pub(crate) fn sync_materials(
        &mut self,
        draw: &super::ui_draw::UiDrawState,
        scene: &og_render::RenderScene,
    ) {
        let changed = draw.sync_materials(scene, &mut self.materials.borrow_mut());
        if changed {
            // Class-selected shaders also pick up tuning and hot reload.
            self.resolved = None;
        }
        if changed
            && let Some(tree) = &mut self.tree
            && let Err(error) = tree.refresh_materials()
        {
            self.held.push(error);
        }
    }

    /// Publishes Seam 2 UI flags (`0xA0`), `control_zones_rev` (`0xA4`),
    /// `ui_events_pending` (`0x0C`), and `store_restored_rev` (`0x10`) into
    /// the shared 256-byte `FrameHeader`.
    pub(crate) fn publish_frame_header(
        &mut self,
        engine_id: u32,
        snapshot: &og_ui_model::UiInputSnapshot,
    ) {
        let settings = settings_of(engine_id);
        // Hash touch zone layout to bump `control_zones_rev` only on change.
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for z in &snapshot.touch_zones {
            for b in [
                z.action_hash as u32,
                (z.action_hash >> 32) as u32,
                z.rect.x.to_bits(),
                z.rect.y.to_bits(),
                z.rect.width.to_bits(),
                z.rect.height.to_bits(),
            ] {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        if hash != self.last_zones_hash {
            self.last_zones_hash = hash;
            self.control_zones_rev = self.control_zones_rev.wrapping_add(1).max(1);
        }
        let mounted = self.tree.as_ref().is_some_and(|t| t.has_ops());
        let events_pending = self
            .tree
            .as_mut()
            .map_or(0, |t| t.pending_event_count() as u32);
        let coarse_pointer = self
            .device
            .is_some_and(|(d, _)| d == og_input::Device::Touch);
        let pointer_captured = !snapshot.capture_regions.is_empty();
        crate::data_plane::frame_header::publish_ui_flags(
            mounted,
            snapshot.text_input_focused,
            snapshot.has_modal,
            settings.high_contrast,
            settings.reduced_motion,
            coarse_pointer,
            pointer_captured,
            self.control_zones_rev,
        );
        let store_restored_rev = self.store_restored_rev;
        crate::data_plane::frame_header::update(|h| {
            h.ui_events_pending = events_pending;
            h.store_restored_rev = store_restored_rev;
        });
    }
}

/// Applies a binary `CMD_UI_PATCH_SLICE (0x000B)` payload from `TickCommandBuffer`.
/// Payload layout matches `ui-sync.ts::pushUiPatchSlice`:
/// `[byte_len: u32 (LE)][PatchOp bytes; byte_len]`.
pub(crate) fn apply_command_slice(
    eng: &crate::engine::Engine,
    payload: &[u8],
) -> og_core::Result<()> {
    if payload.len() < 4 {
        return Err(og_core::Error::with_code(
            og_core::ErrorCode::InvalidArgument,
            "CMD_UI_PATCH_SLICE payload shorter than 4-byte length header",
        ));
    }
    let slice_len = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
    let slice = payload.get(4..4 + slice_len).ok_or_else(|| {
        og_core::Error::with_code(
            og_core::ErrorCode::InvalidArgument,
            format!(
                "CMD_UI_PATCH_SLICE length {slice_len} exceeds payload {}",
                payload.len() - 4
            ),
        )
    })?;
    let world = eng.id;
    if eng.state.borrow().ui_frame.tick == 0 {
        let css = crate::bind::modules::viewport_of(world);
        let unit = crate::bind::modules::unit_of(eng, &css);
        let frame = &mut eng.state.borrow_mut().ui_frame;
        (frame.css, frame.unit) = (css, unit);
    }
    {
        eng.render
            .borrow_mut_detached()
            .ui
            .get_or_insert_with(|| Box::new(Ui::new()))
            .draws = true;
    }
    pack_images(world);
    let tables = {
        let mut rs = eng.render.try_borrow_inputs().expect("render state");
        let (next, _) = patch_inputs(&mut rs);
        next.build(world, &crate::author::probe::now_ms);
        next.resolve(world);
        let tree = next.tree.as_mut().expect("built above");
        tree.apply_patch_bytes(slice)
            .map_err(|msg| og_core::Error::with_code(og_core::ErrorCode::InvalidArgument, msg))?;
        if let Some(hdr) = slice.get(..4) {
            let count = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
            next.pending_ops = next.pending_ops.saturating_add(count);
        }
        next.take_strings()
    };
    if !tables.is_empty() {
        crate::bind::i18n::component_tables(eng, tables);
    }
    Ok(())
}
