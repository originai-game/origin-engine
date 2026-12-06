//! The input layer's own path: [`InputSink`], which the probe's `input`
//! member, the command channel and the host's input ring deliver through, and
//! [`InputLayer`], the engine's sink over the `og.Input` resource.

use crate::event::InjectedInput;
use crate::resource::{Gamepad, Input, InputEvent, PointerLock, Pointers, register};
use crate::ring;
use og_ecs::World;

/// The input layer's own path. The same shape as og-probe's interim
/// `InputSink`, so the probe can take an [`InputLayer`] once it re-exports
/// this trait.
pub trait InputSink {
    /// Called once when the probe (or host) is created: register what the
    /// sink writes.
    fn attach(&mut self, world: &mut World) -> og_core::Result<()>;
    /// Deliver one event between ticks. `false` is a refusal: the layer
    /// cannot take this event (an unknown key code, a missing resource).
    fn inject(&mut self, world: &mut World, event: &InjectedInput) -> bool;
    /// Deliver one event that happened `at` ticks after the start of the
    /// tick that reads it (-1 to 1, from the host's event timestamp or the
    /// command's time): the sink may stamp what it raises with it. The
    /// default ignores the stamp.
    fn inject_at(&mut self, world: &mut World, event: &InjectedInput, at: f32) -> bool {
        let _ = at;
        self.inject(world, event)
    }
    /// Called after every tick: expire edges.
    fn end_tick(&mut self, world: &mut World);
    /// Events the input layer accepted since load.
    fn accepted(&self) -> u32;
}

/// The engine's [`InputSink`]: writes the world's [`Input`] resource and
/// sends `og.KeyDown`, `og.KeyUp`, `og.PointerDown`, `og.PointerUp`,
/// `og.PointerMove` and `og.Wheel` (see [`Input::apply`] for the rules).
/// Everything it does is world state (the resource and the event queues), so
/// injected input is in snapshots and the world hash and replays exactly.
///
/// Order: events reach the world in the order they are injected, and the
/// events a tick's end raises follow in key-code order, then buttons. The
/// host drains its ring once per frame before the frame's ticks, oldest
/// first; probe and command input is injected where its call runs.
#[derive(Debug, Default)]
pub struct InputLayer {
    accepted: u32,
}

/// The name og-probe's interim default sink has; the same type.
pub type WorldInput = InputLayer;

/// What [`InputLayer::drain_ring`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RingReport {
    /// Events taken from the ring and accepted.
    pub accepted: u32,
    /// Events the input layer refused (an unknown key code).
    pub refused: u32,
    /// Slots that did not decode, with the reason.
    pub skipped: Vec<String>,
    /// The new read index: store it in the ring's header word 1.
    pub read: u32,
}

impl InputLayer {
    pub fn new() -> InputLayer {
        InputLayer::default()
    }

    /// Validate recorded bytes before delivering anything to the world.
    pub fn inject_intent(
        &mut self,
        world: &mut World,
        name: &str,
        layout_hash: u64,
        payload: &[u8],
    ) -> og_core::Result<()> {
        let id = world.id_by_name(name)?;
        let schema = world.schema(id)?;
        Self::validate_intent(schema, layout_hash, payload)?;
        world.send_bytes(id, payload)?;
        // The intent's type is input from now on: a restart check leaves its queue out.
        world.note_input_event(id);
        self.accepted += 1;
        Ok(())
    }

    pub fn validate_intent(
        schema: &og_core::Schema,
        layout_hash: u64,
        payload: &[u8],
    ) -> og_core::Result<()> {
        if schema.layout_hash() != layout_hash {
            return Err(og_core::Error::new(
                og_core::ErrorKind::Invalid,
                format!(
                    "intent '{}' layout hash {layout_hash} differs from registered {}",
                    schema.name,
                    schema.layout_hash()
                ),
            ));
        }
        schema.check_packed(payload)?;
        if schema.name == "og.PauseIntent" {
            let intent = og_core::reflect::from_bytes::<crate::PauseIntent>(payload)?;
            if !intent.scale.is_finite()
                || !(0.0..=og_core::time::MAX_TIME_SCALE).contains(&intent.scale)
            {
                return Err(og_core::Error::new(
                    og_core::ErrorKind::Invalid,
                    "PauseIntent.scale is outside 0..=10",
                ));
            }
        }
        Ok(())
    }

    /// Injects every event a ring holds (see [`ring::drain`]), oldest first.
    /// The caller stores [`RingReport::read`] back into the ring.
    pub fn drain_ring(&mut self, world: &mut World, ring: &[u8]) -> RingReport {
        let drained = ring::drain(ring);
        let mut report = RingReport {
            skipped: drained.skipped,
            read: drained.read,
            ..RingReport::default()
        };
        for event in &drained.events {
            if self.inject(world, event) {
                report.accepted += 1;
            } else {
                report.refused += 1;
            }
        }
        report
    }
}

impl InputSink for InputLayer {
    fn attach(&mut self, world: &mut World) -> og_core::Result<()> {
        register(world)?;
        if !world.has_resource::<Input>() {
            world.insert_resource(Input::default())?;
        }
        if !world.has_resource::<Pointers>() {
            world.insert_resource(Pointers::default())?;
        }
        if !world.has_resource::<Gamepad>() {
            world.insert_resource(Gamepad::default())?;
        }
        if !world.has_resource::<PointerLock>() {
            world.insert_resource(PointerLock::default())?;
        }
        Ok(())
    }

    fn inject(&mut self, world: &mut World, event: &InjectedInput) -> bool {
        self.inject_at(world, event, 0.0)
    }

    /// The events it raises (KeyDown, KeyUp, PointerDown, PointerUp) carry
    /// a quantized Q15 sub-tick offset (`[-1.0..=1.0]` ticks) for deterministic
    /// replay.
    fn inject_at(&mut self, world: &mut World, event: &InjectedInput, at: f32) -> bool {
        let q15 = if at != 0.0 && at.is_finite() {
            crate::event::quantize_subtick(at)
        } else {
            event.subtick_q15()
        };
        let at = crate::event::dequantize_subtick(q15);
        let mut events = Vec::new();
        match event {
            InjectedInput::Intent {
                name,
                layout_hash,
                payload,
            } => {
                return self
                    .inject_intent(world, name, *layout_hash, payload)
                    .is_ok();
            }
            InjectedInput::Text { text, composing } => {
                for e in crate::resource::TextInput::split(text, *composing) {
                    if world.send(e).is_err() {
                        return false;
                    }
                }
            }
            InjectedInput::A11y {
                action,
                path,
                name,
                value,
            } => {
                // A path past an event's 255 bytes names no control; a name
                // or a value past 255 is refused the same way.
                let (Ok(path), Ok(name), Ok(value)) = (
                    og_core::Str256::new(path),
                    og_core::Str256::new(name),
                    og_core::Str256::new(value),
                ) else {
                    return false;
                };
                let e = crate::resource::A11yAction {
                    action: action.index(),
                    path,
                    name,
                    value,
                };
                if world.send(e).is_err() {
                    return false;
                }
            }
            InjectedInput::PointerLock { locked } => {
                let Ok(lock) = world.resource_mut::<PointerLock>() else {
                    return false;
                };
                lock.locked = *locked;
            }
            InjectedInput::Gamepad(raw) => {
                let Ok(pad) = world.resource_mut::<Gamepad>() else {
                    return false;
                };
                if !raw.is_valid() || !pad.apply(&crate::padmap::map(raw)) {
                    return false;
                }
            }
            InjectedInput::Pointer { id, .. } => {
                let Ok(pointers) = world.resource_mut::<Pointers>() else {
                    return false;
                };
                // Refused whole (nothing changes) for an id past MAX_POINTERS.
                let Some(raised) = pointers.apply(event) else {
                    return false;
                };
                events.extend(raised);
                if *id == 0 {
                    let Ok(input) = world.resource_mut::<Input>() else {
                        return false;
                    };
                    match input.apply(event) {
                        Some(raised) => events.extend(raised),
                        None => return false,
                    }
                }
            }
            _ => {
                let Ok(input) = world.resource_mut::<Input>() else {
                    return false;
                };
                let Some(raised) = input.apply(event) else {
                    return false;
                };
                events.extend(raised);
            }
        }
        for mut e in events {
            match &mut e {
                InputEvent::KeyDown(k) => k.at = at,
                InputEvent::KeyUp(k) => k.at = at,
                InputEvent::PointerDown(p) => p.at = at,
                InputEvent::PointerUp(p) => p.at = at,
                InputEvent::PointerMove(_) | InputEvent::Wheel(_) => {}
            }
            if e.send(world).is_err() {
                return false;
            }
        }
        self.accepted += 1;
        true
    }

    fn end_tick(&mut self, world: &mut World) {
        if let Ok(pad) = world.resource_mut::<Gamepad>() {
            pad.end_tick();
        }
        let more = match world.resource_mut::<Pointers>() {
            Ok(p) => p.end_tick(),
            Err(_) => Vec::new(),
        };
        let Ok(input) = world.resource_mut::<Input>() else {
            return;
        };
        for e in input.end_tick().into_iter().chain(more) {
            // The event types are registered by attach; a world without them
            // has no input layer attached and nothing to tell.
            let _ = e.send(world);
        }
    }

    fn accepted(&self) -> u32 {
        self.accepted
    }
}
