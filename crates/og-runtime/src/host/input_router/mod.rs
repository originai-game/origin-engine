//! Pre-Tick Host Input Router (Seam 2).
//!
//! Sits strictly at the host boundary in `og-runtime`:
//! 1. Reads the previous frame's read-only [`UiInputSnapshot`] from `og-ui`;
//! 2. Traps `<Input>` keys, modal input, and HUD button presses so they never
//!    leak into deterministic gameplay `World` state, while mirroring all
//!    presentation input for `og-ui`;
//! 3. Resolves on-screen [`og_ui_model::UiTouchZone`]s into 16B fixed-point
//!    [`NormalizedVirtualAction`]s for `og-input::ActionMap` before `World::step()`,
//!    and returns visual-only [`UiZoneFeedback`] to `og-ui`.

pub mod focus;
pub mod zones;

pub use focus::{FocusRouter, PointerOwner};
pub use zones::TouchZoneRouter;

use og_ecs::World;
use og_input::frame::InputFrame;
use og_input::{
    A11yAction, ActionFeed, Gamepad, InjectedInput, Input, InputCaptureMask, InputLayer,
    InputSink as OgInputSink, InputSurface, KeyAction, PointerAction, PointerButton, Pointers,
    SimInputDelta, TextInput, quantize_subtick,
};
use og_ui_model::{UiInputSnapshot, UiZoneFeedback};
use std::sync::{Arc, Mutex, MutexGuard};

/// Host-boundary input router shared between `RuntimeInputSink` (on input
/// injection), pre-tick action sampling, and post-paint UI presentation.
#[derive(Debug, Default)]
pub struct HostInputRouter {
    snapshot: UiInputSnapshot,
    focus: FocusRouter,
    zones: TouchZoneRouter,
    surface: InputSurface,
    capture_mask: InputCaptureMask,
    last_feedback: Vec<UiZoneFeedback>,
    /// Presentation-side input mirror so `og-ui` still sees trapped keys,
    /// HUD pointer gestures, and touch-zone pointers that were withheld from
    /// simulation `World` state.
    ui_input: Input,
    ui_pointers: Pointers,
    /// The pointer whose press `ui_input` holds, and whether it came down on
    /// the interface: a press, a drag and a scroll are one pointer's.
    lead: Option<(u32, bool)>,
    /// Pointer events the interface has yet to read.
    ui_later: Vec<(InjectedInput, PointerOwner)>,
    ui_text: Vec<TextInput>,
    ui_a11y: Vec<A11yAction>,
    /// The loading screen covers the game, and what went down under it: its
    /// release is not the game's either.
    covered: bool,
    under: Vec<InjectedInput>,
}

/// Shared handle held by `Engine`, `RuntimeInputSink`, and pre-tick routing.
pub type SharedInputRouter = Arc<Mutex<HostInputRouter>>;

/// Locks a shared router (a panic elsewhere does not poison it permanently).
pub fn lock(shared: &SharedInputRouter) -> MutexGuard<'_, HostInputRouter> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

impl HostInputRouter {
    /// The loading screen went up (`on`) or came off; the keys that went down
    /// under it and are still held, and each gamepad as it is now.
    pub fn cover(&mut self, on: bool) -> Vec<InjectedInput> {
        self.covered = on;
        let mut held = std::mem::take(&mut self.under);
        held.retain(|e| matches!(e, InjectedInput::Key { .. } | InjectedInput::Gamepad(_)));
        held
    }

    /// Whether the game gets `event` under the loading screen: only the release
    /// of what it saw go down.
    fn under_cover(&mut self, event: &InjectedInput) -> bool {
        match event {
            // The host's word on the lock, no press.
            InjectedInput::PointerLock { .. } => return true,
            InjectedInput::Gamepad(pad) => {
                self.under
                    .retain(|e| !matches!(e, InjectedInput::Gamepad(p) if p.pad == pad.pad));
                self.under.push(event.clone());
                return false;
            }
            _ => {}
        }
        let same = |e: &InjectedInput| match (e, event) {
            (InjectedInput::Key { key: a, .. }, InjectedInput::Key { key: b, .. }) => a == b,
            (InjectedInput::Pointer { id: a, .. }, InjectedInput::Pointer { id: b, .. }) => a == b,
            _ => false,
        };
        let (down, up) = match event {
            InjectedInput::Key { action, .. } => {
                (*action == KeyAction::Down, *action == KeyAction::Up)
            }
            InjectedInput::Pointer { action, .. } => {
                (*action == PointerAction::Down, *action == PointerAction::Up)
            }
            _ => (false, false),
        };
        let known = self.under.iter().position(same);
        if down && known.is_none() {
            self.under.push(event.clone());
        } else if up && let Some(i) = known {
            self.under.remove(i);
            return false;
        }
        up
    }

    pub fn set_surface(&mut self, surface: InputSurface) {
        self.surface = surface;
    }

    /// Replaces the routing snapshot after `og-ui` completes paint.
    pub fn update_snapshot(&mut self, snapshot: UiInputSnapshot) {
        self.snapshot = snapshot;
    }

    /// Routes one incoming raw host event against the previous frame's
    /// [`UiInputSnapshot`], mirroring presentation input for `og-ui` and
    /// returning `true` when the event should also enter simulation `World`.
    pub fn route_and_mirror(&mut self, event: &InjectedInput, _subtick_q15: i16) -> bool {
        let decision = self
            .focus
            .route_event(&self.snapshot, event, self.surface.is_coarse());
        self.capture_mask.insert(decision.capture_mask);
        if decision.forward_to_ui {
            self.mirror_ui(event, decision.owner);
        }
        if self.covered {
            return self.under_cover(event);
        }
        decision.forward_to_sim
    }

    fn mirror_ui(&mut self, event: &InjectedInput, owner: PointerOwner) {
        match event {
            InjectedInput::Text { text, composing } => {
                self.ui_text.extend(TextInput::split(text, *composing));
            }
            InjectedInput::A11y {
                action,
                path,
                name,
                value,
            } => {
                if let (Ok(path), Ok(name), Ok(value)) = (
                    og_core::Str256::new(path),
                    og_core::Str256::new(name),
                    og_core::Str256::new(value),
                ) {
                    self.ui_a11y.push(A11yAction {
                        action: action.index(),
                        path,
                        name,
                        value,
                    });
                }
            }
            InjectedInput::Pointer { .. } => {
                let _ = self.ui_pointers.apply(event);
                self.ui_later.push((event.clone(), owner));
                self.lead_ui();
            }
            InjectedInput::Key { .. } | InjectedInput::Wheel { .. } => {
                let _ = self.ui_input.apply(event);
            }
            InjectedInput::Gamepad(_)
            | InjectedInput::PointerLock { .. }
            | InjectedInput::Intent { .. } => {}
        }
    }

    /// Gives `ui_input`, which has one pointer, the events of the finger the
    /// interface follows: the one that came down on it, else the last to come
    /// down where no touch control is. A finger on a touch control presses
    /// nothing else.
    fn lead_ui(&mut self) {
        let mut later = std::mem::take(&mut self.ui_later).into_iter();
        while let Some((mut event, owner)) = later.next() {
            let InjectedInput::Pointer {
                id, action, button, ..
            } = &mut event
            else {
                continue;
            };
            let press = *button != PointerButton::None
                && matches!(action, PointerAction::Down | PointerAction::Click);
            let on_ui = owner == PointerOwner::Ui;
            if press
                && owner != PointerOwner::TouchZone
                && self.lead.is_none_or(|(l, held)| l != *id && !held)
            {
                // A tick says one press or one release: a press that follows
                // a release waits for the next.
                let input = &mut self.ui_input;
                if (input.buttons_released | input.buttons_release_next) & button.bit() != 0 {
                    self.ui_later.push((event, owner));
                    self.ui_later.extend(later);
                    return;
                }
                // The finger it followed lets go unheard.
                if self.lead.is_some() {
                    input.buttons = 0;
                }
                self.lead = Some((*id, on_ui));
            }
            if self.lead.is_some_and(|(l, _)| l == *id) {
                *id = 0;
                let _ = self.ui_input.apply(&event);
                if self.ui_input.buttons & !self.ui_input.buttons_release_next == 0 {
                    self.lead = None;
                }
            } else if self.lead.is_none()
                && *id == 0
                && (owner != PointerOwner::TouchZone || !self.surface.is_coarse())
            {
                // A mouse hovers on, whatever it holds.
                (*action, *button) = (PointerAction::Move, PointerButton::None);
                let _ = self.ui_input.apply(&event);
            }
        }
    }

    /// Pre-tick touch zone resolution: converts active [`UiTouchZone`]s and
    /// current presentation pointers into deterministic 16B fixed-point
    /// [`og_input::NormalizedVirtualAction`]s bundled in [`SimInputDelta`],
    /// and caches visual-only [`UiZoneFeedback`] for `og-ui`.
    pub fn resolve_pre_tick(&mut self) -> SimInputDelta {
        let (virtual_actions, feedback) = self.zones.resolve(
            &self.snapshot.touch_zones,
            &self.ui_pointers,
            self.surface,
            |id, start| {
                self.focus
                    .zone_of(&self.snapshot, id, start, self.surface.is_coarse())
            },
        );
        self.last_feedback = feedback;
        SimInputDelta {
            surface: self.surface,
            events: Vec::new(),
            virtual_actions,
            device: og_input::actions::device_used(&self.ui_input, &self.ui_pointers, self.surface),
            capture_mask: self.capture_mask,
        }
    }

    /// Visual-only touch zone feedback from the latest [`Self::resolve_pre_tick`].
    pub fn zone_feedback(&self) -> &[UiZoneFeedback] {
        &self.last_feedback
    }

    /// Builds an [`InputFrame`] for `og-ui` from the presentation input
    /// mirror (which includes UI-trapped keys/pointers withheld from gameplay).
    pub fn build_ui_frame(
        &self,
        gamepad: Option<&Gamepad>,
        actions: Vec<ActionFeed>,
    ) -> InputFrame {
        InputFrame::read(&self.ui_input)
            .with(gamepad, Some(&self.ui_pointers))
            .with_text(&self.ui_text)
            .with_a11y(&self.ui_a11y)
            .with_actions(actions)
    }

    /// Expires single-tick edges on the presentation input mirror at tick end.
    pub fn end_tick(&mut self) {
        let _ = self.ui_input.end_tick();
        let _ = self.ui_pointers.end_tick();
        self.lead_ui();
        self.ui_text.clear();
        self.ui_a11y.clear();
        self.capture_mask = InputCaptureMask::NONE;
    }
}

/// Concrete [`og_probe::InputSink`] implemented at the `og-runtime` assembly
/// layer, bridging `og-probe` (which has zero dependency on `og-input`) to
/// [`HostInputRouter`] and `og-input::InputLayer`.
pub struct RuntimeInputSink {
    layer: InputLayer,
    router: SharedInputRouter,
    trapped_accepted: u32,
}

impl RuntimeInputSink {
    pub fn new(router: SharedInputRouter) -> Self {
        Self {
            layer: InputLayer::new(),
            router,
            trapped_accepted: 0,
        }
    }
}

impl og_probe::InputSink for RuntimeInputSink {
    fn attach(&mut self, world: &mut World) -> og_core::Result<()> {
        OgInputSink::attach(&mut self.layer, world)
    }

    fn inject(&mut self, world: &mut World, event: &InjectedInput) -> bool {
        self.inject_at(world, event, 0.0)
    }

    fn inject_at(&mut self, world: &mut World, event: &InjectedInput, at: f32) -> bool {
        let q15 = if at != 0.0 && at.is_finite() {
            quantize_subtick(at)
        } else {
            event.subtick_q15()
        };
        let forward_to_sim = lock(&self.router).route_and_mirror(event, q15);
        if forward_to_sim {
            OgInputSink::inject_at(&mut self.layer, world, event, at)
        } else {
            self.trapped_accepted += 1;
            true
        }
    }

    fn end_tick(&mut self, world: &mut World) {
        OgInputSink::end_tick(&mut self.layer, world);
        lock(&self.router).end_tick();
    }

    fn accepted(&self) -> u32 {
        OgInputSink::accepted(&self.layer) + self.trapped_accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_ui_model::{Rect, UiCaptureRegion, UiTouchZone, UiZoneKind, hash_action_name};

    use PointerAction::{Down, Move, Up};

    const STICK: [f32; 2] = [60.0, 300.0];
    const CAMERA: [f32; 2] = [500.0, 200.0];
    const TAKE: [f32; 2] = [620.0, 60.0];
    const LEAVE: [f32; 2] = [720.0, 60.0];
    /// Drawn over the ring of the stick.
    const DRINK: [f32; 2] = [120.0, 300.0];
    const NOTHING: [f32; 2] = [300.0, 40.0];

    fn zone(action: &str, kind: UiZoneKind, rect: Rect) -> UiTouchZone {
        UiTouchZone {
            node_id: hash_action_name(action) as u32,
            action_hash: hash_action_name(action),
            aim_action_hash: 0,
            player: 0,
            action: action.into(),
            aim_action: "".into(),
            kind,
            rect,
            dead_zone: 0.0,
            reach: 0.0,
            value: 1.0,
            floating: false,
            synthetic_input: None,
        }
    }

    fn button(at: [f32; 2], zones_below: usize) -> UiCaptureRegion {
        UiCaptureRegion {
            node_id: 1000,
            rect: [at[0] - 30.0, at[1] - 20.0, 60.0, 40.0],
            clip: [0.0, 0.0, 844.0, 390.0],
            inv_xf: UiCaptureRegion::IDENTITY_INV_XF,
            zones_below,
            ..UiCaptureRegion::default()
        }
    }

    /// A phone: a camera drag over the right half, a stick, and buttons.
    fn phone() -> HostInputRouter {
        let mut router = HostInputRouter::default();
        router.set_surface(InputSurface::Coarse);
        router.update_snapshot(UiInputSnapshot {
            touch_zones: vec![
                zone(
                    "look",
                    UiZoneKind::Look,
                    Rect::new(422.0, 0.0, 422.0, 390.0),
                ),
                zone(
                    "move",
                    UiZoneKind::Stick,
                    Rect::new(10.0, 230.0, 140.0, 140.0),
                ),
            ],
            capture_regions: vec![button(TAKE, 2), button(LEAVE, 2), button(DRINK, 2)],
            ..UiInputSnapshot::default()
        });
        router
    }

    /// What the interface and the game read of one tick: pressed, held and
    /// released at a point, and the actions touch controls give.
    #[derive(Debug, PartialEq)]
    struct Read {
        edges: (bool, bool, bool),
        at: [f32; 2],
        zones: Vec<u64>,
    }

    fn tick(router: &mut HostInputRouter, events: &[(u32, PointerAction, [f32; 2])]) -> Read {
        for &(id, action, [x, y]) in events {
            let button = if action == Move {
                PointerButton::None
            } else {
                PointerButton::Left
            };
            router.route_and_mirror(
                &InjectedInput::Pointer {
                    id,
                    action,
                    x,
                    y,
                    button,
                    movement_x: 0.0,
                    movement_y: 0.0,
                    subtick_q15: 0,
                },
                0,
            );
        }
        let zones = router.resolve_pre_tick().virtual_actions;
        let frame = router.build_ui_frame(None, Vec::new());
        router.end_tick();
        Read {
            edges: (frame.pressed, frame.down, frame.released),
            at: frame.pointer.to_array(),
            zones: zones.iter().map(|a| a.action_hash).collect(),
        }
    }

    const PRESS: (bool, bool, bool) = (true, true, false);
    const HOLD: (bool, bool, bool) = (false, true, false);
    const LIFT: (bool, bool, bool) = (false, false, true);
    const STILL: (bool, bool, bool) = (false, false, false);

    #[test]
    fn while_a_thumb_holds_the_stick_or_the_camera_another_finger_presses_buttons() {
        for (held, action) in [(STICK, "move"), (CAMERA, "look")] {
            for (thumb, finger) in [(0, 1), (1, 0), (2, 4)] {
                let mut router = phone();
                let zones = vec![hash_action_name(action)];
                assert_eq!(tick(&mut router, &[(thumb, Down, held)]).zones, zones);
                let read = tick(&mut router, &[(finger, Down, TAKE)]);
                assert_eq!((read.edges, read.at, &read.zones), (PRESS, TAKE, &zones));
                // The thumb moves on and the press stays where it is.
                let on = [held[0] + 9.0, held[1]];
                let read = tick(&mut router, &[(thumb, Move, on)]);
                assert_eq!((read.edges, read.at, &read.zones), (HOLD, TAKE, &zones));
                let read = tick(&mut router, &[(finger, Move, NOTHING)]);
                assert_eq!((read.edges, read.at), (HOLD, NOTHING));
                let read = tick(&mut router, &[(finger, Up, NOTHING)]);
                assert_eq!((read.edges, read.at, &read.zones), (LIFT, NOTHING, &zones));
            }
        }
    }

    #[test]
    fn a_finger_on_a_stick_presses_nothing_and_one_on_a_button_over_it_moves_nothing() {
        for id in [0, 1] {
            let mut router = phone();
            let read = tick(&mut router, &[(id, Down, STICK)]);
            assert_eq!(read.edges, STILL);
            // Its drag crosses a button, and lets go on it.
            assert_eq!(tick(&mut router, &[(id, Move, DRINK)]).edges, STILL);
            assert_eq!(tick(&mut router, &[(id, Up, DRINK)]).edges, STILL);
            let read = tick(&mut router, &[(id, Down, DRINK)]);
            assert_eq!((read.edges, read.zones), (PRESS, vec![]));
        }
    }

    #[test]
    fn a_menu_that_opens_under_a_held_thumb_is_pressed_by_another_finger() {
        let mut router = phone();
        tick(&mut router, &[(0, Down, STICK)]);
        router.update_snapshot(UiInputSnapshot {
            has_modal: true,
            capture_regions: vec![button(TAKE, 0), button(STICK, 0)],
            ..UiInputSnapshot::default()
        });
        assert_eq!(tick(&mut router, &[(1, Down, TAKE)]).edges, PRESS);
        assert_eq!(tick(&mut router, &[(0, Up, STICK)]).edges, HOLD);
        assert_eq!(tick(&mut router, &[(1, Up, TAKE)]).edges, LIFT);
        // And by the thumb itself, once it comes down anew.
        assert_eq!(tick(&mut router, &[(0, Down, STICK)]).edges, PRESS);
    }

    #[test]
    fn a_finger_on_the_world_gives_way_to_one_on_a_button_and_is_not_heard_lifting() {
        let mut router = phone();
        assert_eq!(tick(&mut router, &[(0, Down, NOTHING)]).edges, PRESS);
        let read = tick(&mut router, &[(1, Down, TAKE)]);
        assert_eq!((read.edges, read.at), (PRESS, TAKE));
        let read = tick(&mut router, &[(0, Up, NOTHING)]);
        assert_eq!((read.edges, read.at), (HOLD, TAKE));
        assert_eq!(tick(&mut router, &[(1, Up, TAKE)]).edges, LIFT);
    }

    /// A HUD with no ground of its own: a slider's track 10 high, 200 wide at
    /// (100, 100), or a button as small, over a camera's drag when `look`.
    fn bare_hud(hears: og_api::wire::UiEventKind, look: bool) -> UiInputSnapshot {
        use og_api::wire::{
            UiCreateOp, UiHostTag, UiInsertOp, UiListenOp, UiOp, UiPropOp, UiTextOp,
        };
        let mut tree = og_ui::tree::Tree::new();
        tree.resize(844.0, 390.0);
        let (classes, _) = og_ui::classes::Classes::new(None).unwrap();
        tree.set_resolver(Box::new(og_ui::classes::ClassesResolver::new(
            classes,
            og_ui::classes::Env {
                window: [844.0, 390.0],
                ..Default::default()
            },
        )));
        let mut ops = Vec::new();
        for (id, class) in [
            (1, "absolute inset-0"),
            (2, "absolute left-[100px] top-[100px] w-[200px] h-[10px]"),
        ] {
            let (tag, text) = (UiHostTag::View, class.into());
            ops.extend([
                UiOp::Create(UiCreateOp { id, tag }),
                UiOp::SetClass(UiTextOp { id, text }),
                UiOp::Insert(UiInsertOp {
                    parent: 0,
                    child: id,
                    before: u32::MAX,
                }),
            ]);
        }
        ops.push(UiOp::Listen(UiListenOp {
            id: 2,
            event: hears,
            on: true,
        }));
        if look {
            ops.push(UiOp::SetProp(UiPropOp {
                id: 1,
                name: "touchLook".into(),
                value: "look".into(),
            }));
        }
        tree.apply(&ops).unwrap();
        tree.present(
            &mut og_text::fonts::Collection::new(),
            &mut og_render::glyphs::Atlas::default(),
            &og_ui::icons::IconAtlas::default(),
        );
        tree.take_zones();
        tree.export_input_snapshot(1.0)
    }

    #[test]
    fn a_finger_that_takes_a_control_from_beside_it_gives_the_game_nothing() {
        use og_api::wire::UiEventKind::{PointerDown, Press};
        for hears in [PointerDown, Press] {
            for look in [false, true] {
                // 17 px past the track are the control's, and no more; a mouse
                // has the track alone.
                for (surface, y, taken) in [
                    (InputSurface::Coarse, 125.0, true),
                    (InputSurface::Coarse, 129.0, false),
                    (InputSurface::Fine, 125.0, false),
                    (InputSurface::Fine, 105.0, true),
                ] {
                    let mut router = HostInputRouter::default();
                    router.set_surface(surface);
                    router.update_snapshot(bare_hud(hears, look));
                    let mut heard = false;
                    for (action, x) in [(Down, 150.0), (Move, 400.0), (Up, 400.0)] {
                        heard |= router.route_and_mirror(
                            &InjectedInput::Pointer {
                                id: 0,
                                action,
                                x,
                                y,
                                button: if action == Move {
                                    PointerButton::None
                                } else {
                                    PointerButton::Left
                                },
                                movement_x: 0.0,
                                movement_y: 0.0,
                                subtick_q15: 0,
                            },
                            0,
                        );
                        if action == Move {
                            let turned = !router.resolve_pre_tick().virtual_actions.is_empty();
                            let case = format!("{hears:?} at {y} on {surface:?}, camera {look}");
                            assert_eq!(turned, look && !taken, "turns the camera: {case}");
                            // What turns the camera is no press for the game.
                            assert_eq!(heard, !look && !taken, "pressed in the game: {case}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_press_as_another_finger_lifts_waits_a_tick_so_both_are_heard() {
        let mut router = phone();
        tick(&mut router, &[(0, Down, TAKE)]);
        let read = tick(&mut router, &[(0, Up, TAKE), (1, Down, LEAVE)]);
        assert_eq!((read.edges, read.at), (LIFT, TAKE));
        let read = tick(&mut router, &[]);
        assert_eq!((read.edges, read.at), (PRESS, LEAVE));
        let read = tick(&mut router, &[(1, Up, LEAVE)]);
        assert_eq!((read.edges, read.at), (LIFT, LEAVE));
    }
}
