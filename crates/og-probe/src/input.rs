//! Input as the probe injects it: L1 `og_api::input`'s protocol vocabulary
//! and the host-implemented [`InputSink`] (`InputInjector`) trait.
//!
//! `og-probe` does not depend on `og-input`: the assembly layer (`og-runtime`)
//! supplies a concrete [`InputSink`] implementation (bridging `HostInputRouter`
//! and `og-input::InputLayer`).

pub use og_api::input::{
    A11yAct, GAMEPAD_BUTTONS, InjectedInput, KEY_CODES, KeyAction, MAX_GAMEPADS, MAX_POINTERS,
    Modifiers, PadLayout, PointerAction, PointerButton, RawPad, gamepad_button, key_for_char,
    key_index,
};

use og_ecs::World;

/// Host-implemented input injection seam for `og-probe`.
pub trait InputSink {
    /// Called once when the probe attaches to a world: register what the sink writes.
    fn attach(&mut self, world: &mut World) -> og_core::Result<()>;
    /// Deliver one event between ticks. `false` is a refusal.
    fn inject(&mut self, world: &mut World, event: &InjectedInput) -> bool;
    /// Deliver one event stamped `at` ticks after the start of the tick (`-1..=1`).
    fn inject_at(&mut self, world: &mut World, event: &InjectedInput, at: f32) -> bool {
        let _ = at;
        self.inject(world, event)
    }
    /// Called after every tick: expire single-tick edges.
    fn end_tick(&mut self, world: &mut World);
    /// Number of events accepted since load.
    fn accepted(&self) -> u32;
}
