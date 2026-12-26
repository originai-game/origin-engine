//! Origin Engine input (IDL `input` in `crates/og-api/api/input.rs`).
//!
//! | module | what it owns |
//! |---|---|
//! | [`resource`] | [`Input`] (`og.Input`), the resource systems poll; the events [`KeyDown`], [`KeyUp`], [`PointerDown`], [`PointerUp`], [`PointerMove`], [`Wheel`], [`TextInput`] (typed and composed text), [`A11yAction`] (a screen reader's request on a UI control); [`PointerLock`] (mouse-look's lock: the game's `wanted`, the host's `locked`); [`Input::apply`] and [`Input::end_tick`], the edge rules |
//! | [`event`] | [`InjectedInput`], [`KeyAction`], [`PointerAction`], [`PointerButton`], [`Modifiers`] |
//! | [`keys`] | [`KEY_CODES`] (`KeyboardEvent.code`, the key-set bit order), [`key_index`], [`key_for_char`] |
//! | [`sink`] | [`InputSink`] (the probe's seam) and [`InputLayer`], the engine's sink |
//! | [`ring`] | the web shell's SharedArrayBuffer input ring: layout, decoder, writer |
//! | [`control`] | [`Control`]: the physical inputs a binding names (`KeyW`, `mouse.left`, `pad.leftXY`, `touch`), how each reads, dead zones |
//! | [`padmap`] | [`RawPad`] (a pad as its host reads it) and the mappings, in SDL_GameControllerDB's syntax, that turn it into the standard layout |
//! | [`actions`] | [`ActionMap`]: gameplay actions over bindings, contexts, rebinding with conflicts, capture, saved bindings, glyphs, rumble; [`ActionsBlock`] (its state block) and [`install`] |
//! | [`glyph`] | [`Device`] (keyboard and mouse, Xbox, PlayStation, Switch, generic pads, touch) and the glyph tables og-ui's UI actions share; the keyboard layout's printed keys ([`set_key_labels`]) |
//!
//! Injected input is world state: [`InputLayer`] writes the `og.Input`
//! resource and the input event queues, so it is in snapshots and the world
//! hash, and a replay sees it. Edges last exactly one tick. Nothing here
//! reads a clock.

pub mod actions;
pub mod control;
pub mod event;
pub mod frame;
pub mod glyph;
pub mod hands;
pub mod keys;
pub mod padmap;
pub mod resource;
pub mod ring;
pub mod router;
pub mod sink;

pub use actions::{
    ACTIONS_BLOCK, ACTIONS_SYSTEM, ActionDesc, ActionFeed, ActionInfo, ActionKind, ActionMap,
    ActionState, ActionsBlock, Binding, CaptureAccept, CaptureDesc, CaptureState, Conflict,
    ConflictPolicy, ModifierControl, OGIA_MAGIC, RebindAnswer, RebindDesc, Rumble, Sensitivity,
    SharedActions, TriggerMode, UI_CONTEXT, binding_glyphs, combined_glyph, install, overlaps,
    parse_chord, split_chord, ui_actions,
};
pub use control::{Control, DeviceMask, MAX_ACTION_PLAYERS, PadDeadzone, PlayerSlot};
pub use event::{
    A11yAct, GAMEPAD_BUTTONS, GamepadState, InjectedInput, KeyAction, MAX_GAMEPADS, MAX_POINTERS,
    Modifiers, PointerAction, PointerButton, dequantize_subtick, gamepad_button, quantize_subtick,
};
pub use glyph::{Device, Glyph, key_glyph, key_labels, pad_glyph, set_key_labels};
pub use hands::Hands;
pub use keys::{KEY_CODES, KEY_SET_BITS, key_for_char, key_index};
pub use padmap::{PadLayout, RawPad};
pub use resource::{
    A11yAction, Gamepad, GamepadAxis, Input, InputEvent, KeyDown, KeySet, KeyUp, PauseIntent,
    PointerDown, PointerLock, PointerMove, PointerUp, Pointers, TextInput, Wheel, register,
};
pub use router::{
    InputCaptureMask, InputSurface, NormalizedVirtualAction, SimInputDelta, dequantize_look_q8,
    dequantize_q15, hash_action_name, quantize_look_q8, quantize_q15,
};
pub use sink::{InputLayer, InputSink, RingReport, WorldInput};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ogia_binary_roundtrip_multiplayer_chords_and_tap_vs_hold() {
        let mut map = ActionMap::new();
        map.assign_player_device(PlayerSlot(0), DeviceMask::KeyboardAndPad(0));
        map.assign_player_device(PlayerSlot(1), DeviceMask::Pad(1));

        // Chord action: Shift+KeyE and pad.leftBumper+pad.a
        map.define(ActionDesc {
            name: "special".into(),
            bindings: vec![
                Binding::control("Shift+KeyE"),
                Binding::control("pad.leftBumper+pad.a"),
            ],
            ..ActionDesc::default()
        })
        .unwrap();

        // Same key Space bound to mutually-exclusive Tap (<=3 ticks) and Hold (>=4 ticks).
        map.define_with_trigger(
            ActionDesc {
                name: "dodge".into(),
                bindings: vec![Binding::control("Space")],
                ..ActionDesc::default()
            },
            TriggerMode::Tap { max_ticks: 3 },
        )
        .unwrap();
        map.define_with_trigger(
            ActionDesc {
                name: "sprint".into(),
                bindings: vec![Binding::control("Space")],
                ..ActionDesc::default()
            },
            TriggerMode::Hold { min_ticks: 4 },
        )
        .unwrap();

        let mut input = Input::default();
        let pointers = Pointers::default();
        let mut pads = Gamepad::default();
        let dt = 1.0 / 60.0;

        // Tick 1: KeyE alone must NOT trigger Shift+KeyE chord; Pad 1 LB+A triggers player 1 only!
        input.apply(&InjectedInput::Key {
            key: "KeyE".into(),
            action: KeyAction::Down,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        });
        pads.apply(&GamepadState {
            pad: 1,
            connected: true,
            buttons: (1 << 4) | (1 << 0), // leftBumper (4) + a (0)
            axes: [0.0; 4],
            triggers: [0.0; 2],
            device: Device::Xbox,
        });
        map.sample(&input, &pointers, &pads, &[], 1, dt);
        assert!(!map.state_for(PlayerSlot(0), "special").unwrap().down);
        assert!(map.state_for(PlayerSlot(1), "special").unwrap().pressed);

        // Tick 2: Add ShiftLeft -> now player 0 chord fires!
        input.end_tick();
        input.apply(&InjectedInput::Key {
            key: "ShiftLeft".into(),
            action: KeyAction::Down,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        });
        map.sample(&input, &pointers, &pads, &[], 2, dt);
        assert!(map.state_for(PlayerSlot(0), "special").unwrap().pressed);

        // Tap test: press Space on tick 3, hold tick 4, release tick 5 (2 ticks <= 3 -> Tap fires, Hold does NOT).
        input.end_tick();
        input.apply(&InjectedInput::Key {
            key: "Space".into(),
            action: KeyAction::Down,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        });
        map.sample(&input, &pointers, &pads, &[], 3, dt);
        assert!(!map.state("dodge").unwrap().pressed);
        assert!(!map.state("sprint").unwrap().down);
        input.end_tick();
        map.sample(&input, &pointers, &pads, &[], 4, dt);
        input.end_tick();
        input.apply(&InjectedInput::Key {
            key: "Space".into(),
            action: KeyAction::Up,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        });
        map.sample(&input, &pointers, &pads, &[], 5, dt);
        assert!(map.state("dodge").unwrap().pressed);
        assert!(!map.state("sprint").unwrap().pressed);

        // Hold test: press Space on ticks 6..=9 (4 ticks -> Hold fires on tick 9, release tick 10 does NOT fire Tap).
        input.end_tick();
        input.apply(&InjectedInput::Key {
            key: "Space".into(),
            action: KeyAction::Down,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        });
        for t in 6..=9 {
            map.sample(&input, &pointers, &pads, &[], t, dt);
            input.end_tick();
        }
        assert!(map.state("sprint").unwrap().pressed);
        assert!(map.state("sprint").unwrap().held);
        assert!(!map.state("dodge").unwrap().pressed);
        input.apply(&InjectedInput::Key {
            key: "Space".into(),
            action: KeyAction::Up,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        });
        map.sample(&input, &pointers, &pads, &[], 10, dt);
        assert!(map.state("sprint").unwrap().released);
        assert!(!map.state("dodge").unwrap().pressed);

        // Binary OGIA round-trip verification!
        let bytes = map.save_state();
        assert_eq!(&bytes[..4], &OGIA_MAGIC);
        let restored = map.restore_state(&bytes).expect("OGIA restore");
        assert_eq!(restored.save_state(), bytes);
        assert_eq!(restored.player_device(PlayerSlot(1)), DeviceMask::Pad(1));
    }
}
