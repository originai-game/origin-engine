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

pub use focus::FocusRouter;
pub use zones::TouchZoneRouter;

use og_ecs::World;
use og_input::frame::InputFrame;
use og_input::{
    A11yAction, ActionFeed, Gamepad, InjectedInput, Input, InputCaptureMask, InputLayer,
    InputSink as OgInputSink, InputSurface, Pointers, SimInputDelta, TextInput, quantize_subtick,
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
    ui_text: Vec<TextInput>,
    ui_a11y: Vec<A11yAction>,
}

/// Shared handle held by `Engine`, `RuntimeInputSink`, and pre-tick routing.
pub type SharedInputRouter = Arc<Mutex<HostInputRouter>>;

/// Locks a shared router (a panic elsewhere does not poison it permanently).
pub fn lock(shared: &SharedInputRouter) -> MutexGuard<'_, HostInputRouter> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

impl HostInputRouter {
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
        let decision = self.focus.route_event(&self.snapshot, event);
        self.capture_mask.insert(decision.capture_mask);
        if decision.forward_to_ui {
            self.mirror_ui(event);
        }
        decision.forward_to_sim
    }

    fn mirror_ui(&mut self, event: &InjectedInput) {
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
            InjectedInput::Pointer { id, .. } => {
                let _ = self.ui_pointers.apply(event);
                if *id == 0 {
                    let _ = self.ui_input.apply(event);
                }
            }
            InjectedInput::Key { .. } | InjectedInput::Wheel { .. } => {
                let _ = self.ui_input.apply(event);
            }
            InjectedInput::Gamepad(_)
            | InjectedInput::PointerLock { .. }
            | InjectedInput::Intent { .. } => {}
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
            |x, y| focus::hit_capture_region(&self.snapshot, x, y).is_some(),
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
