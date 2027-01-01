//! Deterministic simulation input boundary produced by `og-runtime`'s pre-tick
//! `HostInputRouter`.
//!
//! Nothing in `og-input` reads UI layout, viewport pixels, or font metrics.
//! On-screen touch zones are resolved at the host boundary into fixed-point
//! [`NormalizedVirtualAction`] records and bundled with unconsumed world input
//! into [`SimInputDelta`] before `World::step()`.

use crate::Device;
use crate::event::InjectedInput;
use og_core::bytemuck::{Pod, Zeroable};
use og_core::glam::Vec2;

/// Host pointer modality (replaces the old `viewport_of` closure in `og_input::install`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InputSurface {
    #[default]
    Fine = 0,
    Coarse = 1,
}

impl InputSurface {
    #[inline]
    pub const fn is_coarse(self) -> bool {
        matches!(self, InputSurface::Coarse)
    }

    #[inline]
    pub const fn from_coarse(coarse: bool) -> Self {
        if coarse {
            InputSurface::Coarse
        } else {
            InputSurface::Fine
        }
    }
}

/// Bitmask of input channels captured by UI at the host boundary this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InputCaptureMask(pub u8);

impl InputCaptureMask {
    pub const NONE: Self = Self(0);
    pub const KEYBOARD: Self = Self(1 << 0);
    pub const POINTER: Self = Self(1 << 1);
    pub const WHEEL: Self = Self(1 << 2);
    pub const GAMEPAD: Self = Self(1 << 3);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Canonical FNV-1a 64-bit hash of an action name (`0` for an empty name).
#[inline]
pub fn hash_action_name(name: &str) -> u64 {
    if name.is_empty() {
        0
    } else {
        og_core::hash::hash_bytes(name.as_bytes())
    }
}

/// Quantizes a normalized axis value in `[-1.0, 1.0]` to Q15 fixed-point (`i16`).
#[inline]
pub fn quantize_q15(v: f32) -> i16 {
    if !v.is_finite() {
        return 0;
    }
    (v.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Dequantizes a Q15 fixed-point value back to `[-1.0, 1.0]`.
#[inline]
pub fn dequantize_q15(q: i16) -> f32 {
    f32::from(q) / 32767.0
}

/// Quantizes a look-pad pixel delta in `[-127.99, 127.99]` to Q8 fixed-point (`i16`).
#[inline]
pub fn quantize_look_q8(delta: f32) -> i16 {
    if !delta.is_finite() {
        return 0;
    }
    (delta.clamp(-127.996, 127.996) * 256.0).round() as i16
}

/// Dequantizes a Q8 fixed-point look-pad delta back to CSS px.
#[inline]
pub fn dequantize_look_q8(q: i16) -> f32 {
    f32::from(q) / 256.0
}

/// Deterministic, resolution-independent 16-byte fixed-point virtual action
/// emitted by `HostInputRouter` from on-screen touch zones.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
#[bytemuck(crate = "og_core::bytemuck")]
pub struct NormalizedVirtualAction {
    /// FNV-1a 64-bit hash of the target action name.
    pub action_hash: u64,
    /// Target local player slot (`0..8`).
    pub player: u8,
    /// Kind tag: `0 = Stick`, `1 = Pad`, `2 = Button`, `3 = Look`.
    pub kind: u8,
    /// Bit flags: `bit0 = held`, `bit1 = cancelled`, `bit2 = aiming`,
    /// `bit3 = just_pressed`, `bit4 = mouse_device`.
    pub flags: u8,
    pub _pad: u8,
    /// Q15 normalized x in `[-32767..=32767]` (or Q8 look delta for `KIND_LOOK`).
    pub x_q15: i16,
    /// Q15 normalized y in `[-32767..=32767]` (or Q8 look delta for `KIND_LOOK`).
    pub y_q15: i16,
}

const _: () = assert!(core::mem::size_of::<NormalizedVirtualAction>() == 16);

impl NormalizedVirtualAction {
    pub const KIND_STICK: u8 = 0;
    pub const KIND_PAD: u8 = 1;
    pub const KIND_BUTTON: u8 = 2;
    pub const KIND_LOOK: u8 = 3;

    pub const FLAG_HELD: u8 = 1 << 0;
    pub const FLAG_CANCELLED: u8 = 1 << 1;
    pub const FLAG_AIMING: u8 = 1 << 2;
    pub const FLAG_JUST_PRESSED: u8 = 1 << 3;
    pub const FLAG_MOUSE_DEVICE: u8 = 1 << 4;

    #[inline]
    pub const fn held(self) -> bool {
        self.flags & Self::FLAG_HELD != 0
    }

    #[inline]
    pub const fn cancelled(self) -> bool {
        self.flags & Self::FLAG_CANCELLED != 0
    }

    #[inline]
    pub const fn aiming(self) -> bool {
        self.flags & Self::FLAG_AIMING != 0
    }

    #[inline]
    pub const fn just_pressed(self) -> bool {
        self.flags & Self::FLAG_JUST_PRESSED != 0
    }

    #[inline]
    pub const fn device(self) -> Device {
        if self.flags & Self::FLAG_MOUSE_DEVICE != 0 {
            Device::KeyboardMouse
        } else {
            Device::Touch
        }
    }

    /// Decodes the fixed-point reading to a `Vec2` (y up).
    #[inline]
    pub fn value(self) -> Vec2 {
        if self.kind == Self::KIND_LOOK {
            Vec2::new(
                dequantize_look_q8(self.x_q15),
                dequantize_look_q8(self.y_q15),
            )
        } else {
            Vec2::new(dequantize_q15(self.x_q15), dequantize_q15(self.y_q15))
        }
    }
}

/// Deterministic input delta produced by `HostInputRouter` before `World::step()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimInputDelta {
    pub surface: InputSurface,
    pub events: Vec<InjectedInput>,
    pub virtual_actions: Vec<NormalizedVirtualAction>,
    /// What the player used, the presses kept from the world included.
    pub device: Option<crate::Device>,
    pub capture_mask: InputCaptureMask,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_virtual_action_is_16_bytes_and_roundtrips_q15() {
        assert_eq!(core::mem::size_of::<NormalizedVirtualAction>(), 16);
        let q = quantize_q15(0.5);
        assert!((dequantize_q15(q) - 0.5).abs() < 1e-4);
        assert_eq!(quantize_q15(1.0), 32767);
        assert_eq!(quantize_q15(-1.0), -32767);
        let lq = quantize_look_q8(-12.5);
        assert_eq!(dequantize_look_q8(lq), -12.5);
    }
}
