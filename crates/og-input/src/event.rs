//! Input event vocabulary re-exported from L1 `og_api::input` plus `GamepadState`
//! carrying `og_input::Device`.

pub use og_api::input::{
    A11yAct, GAMEPAD_BUTTONS, InjectedInput, KeyAction, MAX_GAMEPADS, MAX_POINTERS, Modifiers,
    PointerAction, PointerButton, dequantize_subtick, gamepad_button, quantize_subtick,
};

/// One pad's whole state in the standard layout: what og.Gamepad takes,
/// mapped from the host's raw pad ([`crate::padmap::map`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamepadState {
    /// Which pad (0 to [`MAX_GAMEPADS`] - 1).
    pub pad: u32,
    pub connected: bool,
    /// Held buttons: bit `i` is [`GAMEPAD_BUTTONS`]`[i]`.
    pub buttons: u32,
    /// Left stick x, y, right stick x, y; each -1..1, y down (the Gamepad API's).
    pub axes: [f32; 4],
    /// The analog left and right triggers, 0..1.
    pub triggers: [f32; 2],
    /// The pad's family (Xbox, PlayStation, Switch, or a generic pad):
    /// glyphs follow it ([`crate::Gamepad::device`]).
    pub device: crate::Device,
}
