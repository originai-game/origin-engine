//! [`Hands`]: action values as the device input that gives them, so what
//! plays a game for a test reaches it as a player's input does.

use crate::control::{Axis, Axis2, Half};
use crate::{
    ActionKind, ActionMap, Binding, Control, GamepadAxis, InjectedInput, KEY_CODES, KeyAction,
    Modifiers, PointerAction, PointerButton, RawPad,
};
use og_core::glam::Vec2;
use std::collections::BTreeSet;

/// Where a value presses a key or a button.
const PRESS: f32 = 0.3;
/// The pad they hold.
const PAD: u32 = 0;
/// The d-pad's buttons in `GAMEPAD_BUTTONS`: up, down, left, right.
const DPAD: [u32; 4] = [12, 13, 14, 15];

/// The keys, mouse buttons and pad held for some actions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hands {
    held: Held,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Held {
    keys: BTreeSet<u16>,
    mouse: Vec<PointerButton>,
    /// Whether the pad was ever touched: it then stays connected.
    pad: bool,
    buttons: u32,
    sticks: [f32; 4],
    triggers: [f32; 2],
}

impl Hands {
    /// The input that gives each action its value (an axis's in x) and lets
    /// go of what was held before: each action's first pad binding, which
    /// carries a part of a value, else its keys or mouse buttons. An action
    /// that reads nothing now (its context is not live) is let go.
    pub fn hold(
        &mut self,
        actions: &ActionMap,
        values: &[(String, Vec2)],
    ) -> Result<Vec<InjectedInput>, String> {
        let mut want = Held {
            pad: self.held.pad,
            ..Held::default()
        };
        for (name, value) in values {
            let infos = actions.infos();
            let Some(info) = infos.iter().find(|i| i.desc.name == *name) else {
                let known: Vec<&str> = infos.iter().map(|i| i.desc.name.as_str()).collect();
                return Err(format!(
                    "no action '{name}'; the game's actions are {}",
                    known.join(", ")
                ));
            };
            if !value.is_finite() {
                return Err(format!(
                    "the value of action '{name}' is not a finite number"
                ));
            }
            // A control held as the action's context comes on gives nothing
            // until it is let go, so it is held from when the action reads it.
            if !actions.is_live(name) {
                continue;
            }
            let kind = info.desc.kind;
            let value = match kind {
                ActionKind::Axis2 => undo_deadzone2(*value, info.desc.deadzone),
                _ => Vec2::new(undo_deadzone(value.x, info.desc.deadzone), 0.0),
            };
            let given = [true, false].into_iter().any(|pad| {
                info.bindings
                    .iter()
                    .any(|b| want.give(actions, b, value, pad))
            });
            if !given {
                return Err(format!(
                    "action '{name}' has no key, mouse button or gamepad binding that gives it"
                ));
            }
        }
        Ok(self.change(want))
    }

    /// Lets go of everything held.
    pub fn release(&mut self) -> Vec<InjectedInput> {
        let pad = self.held.pad;
        self.change(Held {
            pad,
            ..Held::default()
        })
    }

    fn change(&mut self, want: Held) -> Vec<InjectedInput> {
        let was = std::mem::replace(&mut self.held, want);
        let now = &self.held;
        let key = |i: &u16, action| InjectedInput::Key {
            key: KEY_CODES[usize::from(*i)].to_owned(),
            action,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        };
        let mut out: Vec<InjectedInput> = (was.keys.difference(&now.keys))
            .map(|i| key(i, KeyAction::Up))
            .collect();
        out.extend((now.keys.difference(&was.keys)).map(|i| key(i, KeyAction::Down)));
        let button = |b: &PointerButton, action| InjectedInput::Pointer {
            action,
            x: 0.0,
            y: 0.0,
            button: *b,
            id: 0,
            movement_x: 0.0,
            movement_y: 0.0,
            subtick_q15: 0,
        };
        let up = was.mouse.iter().filter(|b| !now.mouse.contains(b));
        out.extend(up.map(|b| button(b, PointerAction::Up)));
        let down = now.mouse.iter().filter(|b| !was.mouse.contains(b));
        out.extend(down.map(|b| button(b, PointerAction::Down)));
        let pad = |h: &Held| (h.pad, h.buttons, h.sticks, h.triggers);
        if pad(&was) != pad(now) {
            out.push(InjectedInput::Gamepad(RawPad::standard(
                PAD,
                now.buttons,
                now.sticks,
                now.triggers,
            )));
        }
        out
    }
}

impl Held {
    /// Holds what gives `value` through `binding`: only a pad's controls
    /// (`pad`), or only the others. Whether the binding can.
    fn give(&mut self, actions: &ActionMap, binding: &Binding, value: Vec2, pad: bool) -> bool {
        let value = if binding.scale == 0.0 {
            return false;
        } else {
            let v = value / binding.scale;
            Vec2::new(v.x, if binding.invert_y { -v.y } else { v.y })
        };
        let controls = binding.chord_controls();
        let usable = !controls.is_empty()
            && controls.iter().all(|(_, modifiers, control)| {
                modifiers.is_empty()
                    && match control {
                        Control::Key(_) | Control::Mouse(_) => !pad,
                        Control::PadButton(_) => pad,
                        Control::Axis(Axis::Pad(_), _) => pad,
                        Control::Axis2(Axis2::Mouse) | Control::Axis(..) | Control::Touch => false,
                        Control::Axis2(_) => pad,
                    }
            });
        if !usable {
            return false;
        }
        self.pad |= pad;
        let zones = actions.deadzone(PAD as usize);
        let zone = |of: f32| {
            if binding.deadzone > 0.0 {
                binding.deadzone
            } else {
                of
            }
        };
        for (part, _, control) in controls {
            let amount = match part {
                Some("negative" | "left") => -value.x,
                Some("up") => value.y,
                Some("down") => -value.y,
                _ => value.x,
            };
            match control {
                Control::Key(i) if amount >= PRESS => {
                    self.keys.insert(i);
                }
                Control::Mouse(b) if amount >= PRESS && !self.mouse.contains(&b) => {
                    self.mouse.push(b);
                }
                Control::PadButton(i) if amount >= PRESS => self.buttons |= 1 << i,
                Control::Axis(Axis::Pad(axis), half) => {
                    let amount = match half {
                        Half::Full => amount,
                        Half::Positive => amount.max(0.0),
                        Half::Negative => -amount.max(0.0),
                    };
                    self.axis(axis, amount, zone(zones.stick), zone(zones.trigger));
                }
                Control::Axis2(Axis2::Dpad) => {
                    let sides = [value.y, -value.y, -value.x, value.x];
                    for (bit, side) in DPAD.into_iter().zip(sides) {
                        if side >= PRESS {
                            self.buttons |= 1 << bit;
                        }
                    }
                }
                Control::Axis2(stick) => {
                    let raw = undo_deadzone2(value, zone(zones.stick));
                    let at = if stick == Axis2::PadLeft { 0 } else { 2 };
                    self.sticks[at] = raw.x;
                    self.sticks[at + 1] = -raw.y;
                }
                _ => {}
            }
        }
        true
    }

    fn axis(&mut self, axis: GamepadAxis, amount: f32, stick: f32, trigger: f32) {
        // Two halves of one axis each say their own: the one at rest leaves the other's.
        if amount == 0.0 {
            return;
        }
        match axis {
            GamepadAxis::LeftX => self.sticks[0] = undo_deadzone(amount, stick),
            GamepadAxis::LeftY => self.sticks[1] = -undo_deadzone(amount, stick),
            GamepadAxis::RightX => self.sticks[2] = undo_deadzone(amount, stick),
            GamepadAxis::RightY => self.sticks[3] = -undo_deadzone(amount, stick),
            GamepadAxis::LeftTrigger => {
                self.triggers[0] = undo_deadzone(amount.max(0.0), trigger);
            }
            GamepadAxis::RightTrigger => {
                self.triggers[1] = undo_deadzone(amount.max(0.0), trigger);
            }
        }
    }
}

/// The reading [`crate::control::deadzone`] turns into `v`.
fn undo_deadzone(v: f32, d: f32) -> f32 {
    if v == 0.0 {
        0.0
    } else {
        v.signum() * (d + v.abs().min(1.0) * (1.0 - d))
    }
}

/// The reading [`crate::control::deadzone2`] turns into `v`.
fn undo_deadzone2(v: Vec2, d: f32) -> Vec2 {
    let len = v.length();
    if len == 0.0 {
        v
    } else {
        v / len * (d + len.min(1.0) * (1.0 - d))
    }
}
