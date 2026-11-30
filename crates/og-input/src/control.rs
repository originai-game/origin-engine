//! Controls: the physical inputs an action binding names, by one string
//! each, and how each reads from the tick's input resources.
//!
//! | control | reads |
//! |---|---|
//! | `KeyW`, `Space`, … (any [`crate::KEY_CODES`] name) | a key: 0 or 1 |
//! | `mouse.left`, `mouse.middle`, `mouse.right` | a mouse button: 0 or 1 |
//! | `mouse.x`, `mouse.y`, `mouse.xy` | the mouse's movement this tick, CSS px (og.Pointers.movement) |
//! | `wheel.x`, `wheel.y` | the wheel this tick, in notches (100 CSS px) |
//! | `pad.a` … `pad.home` (GamepadButton names but the triggers) | a pad button: 0 or 1, any pad |
//! | `pad.leftX`, `pad.leftY`, `pad.rightX`, `pad.rightY` | a stick axis, -1..1 past its dead zone |
//! | `pad.leftTrigger`, `pad.rightTrigger` | a trigger, 0..1 past its dead zone |
//! | `pad.leftXY`, `pad.rightXY` | a stick, two axes with a radial dead zone |
//! | `pad.dpad` | the d-pad's four buttons as two axes |
//! | `touch` | a touch held anywhere on the surface: 0 or 1 |
//!
//! Touch sticks, d-pads and buttons, and touches in a part of the screen,
//! are on-screen controls the UI lays out ([`ControlZone`]), not bindings.
//!
//! Every y is up-positive (W, the stick pushed up, the mouse moved up,
//! the wheel scrolled up: +1), so 2D actions read as
//! a plane; og.Gamepad's raw sticks stay y down. A one-axis control
//! takes a `+` or `-` suffix for its half (`pad.leftX+`, `wheel.y-`):
//! 0..1, a direction as a button.

use crate::event::{GAMEPAD_BUTTONS, MAX_GAMEPADS, MAX_POINTERS, PointerButton};
use crate::glyph::{Device, Glyph, key_glyph, pad_glyph};
use crate::keys::{KEY_CODES, key_index};
use crate::resource::{Gamepad, GamepadAxis, Input, KeySet, Pointers};
use og_core::glam::Vec2;

/// A one-axis analog source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis {
    MouseX,
    MouseY,
    WheelX,
    WheelY,
    Pad(GamepadAxis),
}

/// Which part of a one-axis source a control reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Half {
    /// The whole axis, signed.
    Full,
    /// Its positive half, 0..1.
    Positive,
    /// Its negative half, 0..1.
    Negative,
}

/// A two-axis source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis2 {
    Mouse,
    PadLeft,
    PadRight,
    Dpad,
}

/// One physical input, as a binding names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Control {
    /// A key: its index in [`KEY_CODES`].
    Key(u16),
    Mouse(PointerButton),
    /// A pad button: its [`GAMEPAD_BUTTONS`] index (never the triggers,
    /// which are [`Axis::Pad`]).
    PadButton(u8),
    /// A touch held on the surface.
    Touch,
    Axis(Axis, Half),
    Axis2(Axis2),
}

/// How many dimensions a control gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 0..1: a key, a button, a touch, a half axis, a trigger.
    Digital,
    /// -1..1 (or unbounded: the mouse, the wheel).
    Signed,
    /// Two axes.
    Plane,
}

const AXIS_NAMES: [(&str, Axis); 10] = [
    ("mouse.x", Axis::MouseX),
    ("mouse.y", Axis::MouseY),
    ("wheel.x", Axis::WheelX),
    ("wheel.y", Axis::WheelY),
    ("pad.leftX", Axis::Pad(GamepadAxis::LeftX)),
    ("pad.leftY", Axis::Pad(GamepadAxis::LeftY)),
    ("pad.rightX", Axis::Pad(GamepadAxis::RightX)),
    ("pad.rightY", Axis::Pad(GamepadAxis::RightY)),
    ("pad.leftTrigger", Axis::Pad(GamepadAxis::LeftTrigger)),
    ("pad.rightTrigger", Axis::Pad(GamepadAxis::RightTrigger)),
];

const AXIS2_NAMES: [(&str, Axis2); 4] = [
    ("mouse.xy", Axis2::Mouse),
    ("pad.leftXY", Axis2::PadLeft),
    ("pad.rightXY", Axis2::PadRight),
    ("pad.dpad", Axis2::Dpad),
];

/// The pad buttons that are read as axes instead (the analog triggers).
const TRIGGER_BUTTONS: [usize; 2] = [6, 7];

impl Control {
    /// The control a name names; `None` for a name that names none.
    pub fn parse(name: &str) -> Option<Control> {
        if let Some(i) = key_index(name) {
            return Some(Control::Key(i as u16));
        }
        if name == "touch" {
            return Some(Control::Touch);
        }
        if let Some((_, a)) = AXIS2_NAMES.iter().find(|(n, _)| *n == name) {
            return Some(Control::Axis2(*a));
        }
        let (base, half) = match name.as_bytes().last() {
            Some(b'+') => (&name[..name.len() - 1], Half::Positive),
            Some(b'-') => (&name[..name.len() - 1], Half::Negative),
            _ => (name, Half::Full),
        };
        if let Some((_, a)) = AXIS_NAMES.iter().find(|(n, _)| *n == base) {
            // A trigger is 0..1 already: it has no negative half.
            if matches!(a, Axis::Pad(t) if t.is_trigger()) && half == Half::Negative {
                return None;
            }
            return Some(Control::Axis(*a, half));
        }
        if half != Half::Full {
            return None;
        }
        if let Some(b) = name.strip_prefix("mouse.") {
            return match PointerButton::from_name(b) {
                Some(PointerButton::None) | None => None,
                Some(b) => Some(Control::Mouse(b)),
            };
        }
        if let Some(b) = name.strip_prefix("pad.") {
            let i = GAMEPAD_BUTTONS.iter().position(|n| *n == b)?;
            return (!TRIGGER_BUTTONS.contains(&i)).then_some(Control::PadButton(i as u8));
        }
        None
    }

    /// Its name, as [`Control::parse`] reads it.
    pub fn name(&self) -> String {
        match *self {
            Control::Key(i) => KEY_CODES[i as usize].to_string(),
            Control::Mouse(b) => format!("mouse.{}", b.name()),
            Control::PadButton(i) => format!("pad.{}", GAMEPAD_BUTTONS[i as usize]),
            Control::Touch => "touch".into(),
            Control::Axis(a, half) => {
                let base = AXIS_NAMES
                    .iter()
                    .find(|(_, x)| *x == a)
                    .map_or("", |(n, _)| *n);
                match half {
                    Half::Full => base.to_string(),
                    Half::Positive => format!("{base}+"),
                    Half::Negative => format!("{base}-"),
                }
            }
            Control::Axis2(a) => AXIS2_NAMES
                .iter()
                .find(|(_, x)| *x == a)
                .map_or(String::new(), |(n, _)| (*n).to_string()),
        }
    }

    /// What it reads: 0..1, signed, or a plane.
    pub fn shape(&self) -> Shape {
        match self {
            Control::Axis2(_) => Shape::Plane,
            Control::Axis(Axis::Pad(a), Half::Full) if a.is_trigger() => Shape::Digital,
            Control::Axis(_, Half::Full) => Shape::Signed,
            _ => Shape::Digital,
        }
    }

    /// The device class it belongs to: keyboard and mouse, a pad
    /// ([`Device::Gamepad`]) or touch.
    pub fn class(&self) -> Device {
        match self {
            Control::Key(_)
            | Control::Mouse(_)
            | Control::Axis(Axis::MouseX | Axis::MouseY | Axis::WheelX | Axis::WheelY, _)
            | Control::Axis2(Axis2::Mouse) => Device::KeyboardMouse,
            Control::Touch => Device::Touch,
            _ => Device::Gamepad,
        }
    }

    /// Its glyph on `device` (a pad family for a pad control; any other
    /// device draws a pad control as an Xbox pad's).
    pub fn glyph(&self, device: Device) -> Glyph {
        let family = if device.is_pad() {
            device
        } else {
            Device::Xbox
        };
        let prefix = match family {
            Device::Xbox => "xbox",
            Device::PlayStation => "ps",
            Device::Switch => "switch",
            _ => "pad",
        };
        let g = |icon: String, text: &str| Glyph {
            icon,
            text: text.to_string(),
        };
        let arrow = |half: Half, vertical: bool| match (half, vertical) {
            (Half::Full, _) => "",
            (Half::Positive, false) => " →",
            (Half::Negative, false) => " ←",
            (Half::Positive, true) => " ↑",
            (Half::Negative, true) => " ↓",
        };
        match *self {
            Control::Key(i) => key_glyph(KEY_CODES[i as usize]),
            Control::Mouse(b) => g(
                format!("mouse.{}", b.name()),
                match b {
                    PointerButton::Left => "LMB",
                    PointerButton::Middle => "MMB",
                    _ => "RMB",
                },
            ),
            Control::PadButton(i) => pad_glyph(family, GAMEPAD_BUTTONS[i as usize]),
            Control::Touch => g("touch.tap".into(), "Tap"),
            Control::Axis(Axis::MouseX, h) => {
                g("mouse.move".into(), &format!("Mouse{}", arrow(h, false)))
            }
            Control::Axis(Axis::MouseY, h) => {
                g("mouse.move".into(), &format!("Mouse{}", arrow(h, true)))
            }
            Control::Axis(Axis::WheelX, h) => {
                g("mouse.wheel".into(), &format!("Wheel{}", arrow(h, false)))
            }
            Control::Axis(Axis::WheelY, h) => {
                g("mouse.wheel".into(), &format!("Wheel{}", arrow(h, true)))
            }
            Control::Axis(Axis::Pad(a), h) => match a {
                GamepadAxis::LeftTrigger => pad_glyph(family, "leftTrigger"),
                GamepadAxis::RightTrigger => pad_glyph(family, "rightTrigger"),
                GamepadAxis::LeftX | GamepadAxis::LeftY => g(
                    format!("{prefix}.stickL"),
                    &format!("L Stick{}", arrow(h, a == GamepadAxis::LeftY)),
                ),
                GamepadAxis::RightX | GamepadAxis::RightY => g(
                    format!("{prefix}.stickR"),
                    &format!("R Stick{}", arrow(h, a == GamepadAxis::RightY)),
                ),
            },
            Control::Axis2(Axis2::Mouse) => g("mouse.move".into(), "Mouse"),
            Control::Axis2(Axis2::PadLeft) => g(format!("{prefix}.stickL"), "L Stick"),
            Control::Axis2(Axis2::PadRight) => g(format!("{prefix}.stickR"), "R Stick"),
            Control::Axis2(Axis2::Dpad) => g(format!("{prefix}.dpad"), "D-pad"),
        }
    }
}

/// A pad's dead zones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadDeadzone {
    /// Sticks: radial for a stick's two axes, per axis for one.
    pub stick: f32,
    /// Triggers.
    pub trigger: f32,
}

impl PadDeadzone {
    pub const DEFAULT: PadDeadzone = PadDeadzone {
        stick: 0.15,
        trigger: 0.05,
    };
}

impl Default for PadDeadzone {
    fn default() -> Self {
        PadDeadzone::DEFAULT
    }
}

/// `v` past a dead zone `d`: 0 inside it, the rest rescaled to 0..1.
pub fn deadzone(v: f32, d: f32) -> f32 {
    let a = v.abs();
    if a <= d || d >= 1.0 {
        0.0
    } else {
        v.signum() * ((a - d) / (1.0 - d)).min(1.0)
    }
}

/// `v` past a radial dead zone `d`.
pub fn deadzone2(v: Vec2, d: f32) -> Vec2 {
    let len = v.length();
    if len <= d || d >= 1.0 || len == 0.0 {
        Vec2::ZERO
    } else {
        v / len * ((len - d) / (1.0 - d)).min(1.0)
    }
}

/// The play surface.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surface {
    /// The surface's pointer is coarse (a touch screen): pointer 0 is a
    /// touch, not the mouse.
    pub coarse: bool,
}

/// The tick's input as controls read it, with the session's settings.
pub struct Reader<'a> {
    pub input: &'a Input,
    pub pointers: &'a Pointers,
    pub pads: &'a Gamepad,
    pub deadzones: &'a [PadDeadzone; MAX_GAMEPADS],
    pub surface: Surface,
}

/// What an on-screen control reads as ([`ControlZone::kind`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ZoneKind {
    /// A stick: the finger's offset from the zone's centre (a floating
    /// stick's: where its finger landed) over its reach
    /// ([`ControlZone::reach`]), y up, past the dead zone.
    #[default]
    Stick,
    /// A d-pad: the nearest of eight directions from the centre, each
    /// part -1, 0 or 1 (a diagonal holds both), nothing inside its dead
    /// zone.
    Pad,
    /// A button: 1 while a press that started on it is held.
    Button,
    /// A look pad: this tick's drag in CSS px, x right and y up.
    /// The action map supplies the previous sampled pointer position.
    Look,
    /// A cancel target: an aimed button ([`ControlZone::aim`]) whose
    /// finger lifts over it releases its action as cancelled
    /// ([`crate::ActionState::cancelled`]) and feeds its aim nothing
    /// while the finger is over it. It reads nothing itself.
    Cancel,
}

/// An on-screen control the UI lays out (a document's `<joystick>`,
/// `<dpad>` or touch `<button>`): an input source of one action, read like
/// a binding from the presses that started on it. Its rect is the UI's,
/// the play surface's CSS px; the UI hands the map its zones each frame
/// ([`crate::ActionMap::set_zones`]), as the host hands it the surface.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlZone {
    pub action: String,
    pub kind: ZoneKind,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// The dead zone as a ratio of its reach ([`ControlZone::reach`]). 0:
    /// a stick's 0.15, past which the value is rescaled to rise from 0; a
    /// d-pad's 0.4, the circle in the built-in pad's hub.
    pub dead_zone: f32,
    /// A stick whose centre is where its finger landed, not the zone's
    /// middle: a floating stick over a part of the screen.
    pub floating: bool,
    /// A button's aim: the two-axis action its drag feeds while it is
    /// held, the finger's offset from its centre over `reach`, y up, past
    /// the dead zone, as a stick's (Honor of Kings' skill buttons). Empty:
    /// none.
    pub aim: String,
    /// How far a drag reaches, CSS px: a stick's ring radius (its zone
    /// may be wider, a floating stick's whole side), an aimed button's
    /// aim radius; 0 is the zone's radius.
    pub reach: f32,
    /// Semantic input held on this zone, sampled like a touch when no
    /// physical pointer holds it. Stick/pad and an aimed button's aim:
    /// normalized deflection before the dead zone; look: CSS px per tick;
    /// any other button holds while it is set. None releases the source.
    pub input: Option<Vec2>,
}

/// What an on-screen control shows this tick: what the UI draws it from
/// ([`crate::ActionMap::zone_states`], in the order of the zones set).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoneState {
    /// The pointer holding it (`None`: it is up).
    pub pointer: Option<u32>,
    /// The stick's centre, surface CSS px: the zone's middle, or where a
    /// floating stick's finger landed.
    pub centre: Vec2,
    /// Where the knob sits from the centre, CSS px, y down: the finger,
    /// held inside the radius.
    pub knob: Vec2,
    /// The reading it gives its action (y up): a stick's value past the
    /// dead zone, a d-pad's direction, a button's 1.
    pub value: Vec2,
    /// An aimed button's aim (y up): the finger's offset over its reach,
    /// past its dead zone, as a stick reads; zero over a cancel target.
    pub aim: Vec2,
    /// An aimed button: its finger is over a cancel target. A cancel
    /// target: an aimed button's finger is over it.
    pub cancel: bool,
    /// A cancel target: an aimed button is held, so it shows.
    pub aiming: bool,
}

impl ControlZone {
    pub(crate) fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.width && p.y < self.y + self.height
    }

    fn centre(&self) -> Vec2 {
        Vec2::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// Half its smaller side, CSS px.
    pub fn radius(&self) -> f32 {
        (self.width.min(self.height) / 2.0).max(1.0)
    }

    /// How far a stick's or an aimed button's drag reaches, CSS px.
    pub fn reach(&self) -> f32 {
        if self.reach > 0.0 {
            self.reach
        } else {
            self.radius()
        }
    }
}

/// One control's reading this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// x for a one-axis control.
    pub value: Vec2,
    /// A digital control went down this tick (the resource's edge).
    pub pressed: bool,
    /// A digital control went up this tick.
    pub released: bool,
    /// What gave it (`None`: it reads nothing).
    pub device: Option<Device>,
}

/// Binding parameters a control's reading depends on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReadOptions {
    /// Overrides the pad's dead zone when above 0.
    pub deadzone: f32,
}

impl Reader<'_> {
    fn pad_family(&self, pad: u32) -> Device {
        self.pads.device(pad).unwrap_or(Device::Xbox)
    }

    fn touch_ids(&self) -> impl Iterator<Item = u32> + '_ {
        let first = if self.surface.coarse { 0 } else { 1 };
        first..MAX_POINTERS as u32
    }

    /// An on-screen control's reading and what it shows: the first held
    /// press that started on it (the mouse's too on a fine pointer, so it
    /// works at a desk). Every pointer is read, so a stick and a button
    /// are held by two fingers at once.
    pub fn read_zone(&self, z: &ControlZone) -> (Reading, ZoneState) {
        let mut r = Reading::default();
        let mut state = ZoneState {
            centre: z.centre(),
            ..ZoneState::default()
        };
        let pointer = (0..MAX_POINTERS as u32)
            .find(|&id| self.pointers.down(id) && z.contains(self.pointers.start(id)));
        if pointer.is_none() && z.input.is_none() || z.kind == ZoneKind::Cancel {
            return (r, state);
        }
        // A stick reads over its ring (its reach); the rest over the zone.
        let radius = if z.kind == ZoneKind::Stick {
            z.reach()
        } else {
            z.radius()
        };
        if let Some(id) = pointer
            && z.floating
            && z.kind == ZoneKind::Stick
        {
            state.centre = self.pointers.start(id);
        }
        let off = pointer.map_or_else(
            || {
                // An aimed button's semantic input is its aim, over its reach.
                let aimed = z.kind == ZoneKind::Button && !z.aim.is_empty();
                let scale = if aimed { z.reach() } else { radius };
                z.input
                    .filter(|_| aimed || matches!(z.kind, ZoneKind::Stick | ZoneKind::Pad))
                    .map_or(Vec2::ZERO, |v| {
                        // Keep huge finite semantic deflections finite before the
                        // radius multiplication; the normal radial clamp still applies.
                        let v = v / v.abs().max_element().max(1.0);
                        Vec2::new(v.x, -v.y) * scale
                    })
            },
            |id| self.pointers.position(id) - state.centre,
        );
        let d = Vec2::new(off.x, -off.y) / radius;
        let dz = |default: f32| {
            if z.dead_zone > 0.0 {
                z.dead_zone.min(0.95)
            } else {
                default
            }
        };
        r.value = match z.kind {
            ZoneKind::Button => Vec2::new(1.0, 0.0),
            ZoneKind::Cancel => Vec2::ZERO,
            ZoneKind::Look => {
                if pointer.is_none() {
                    z.input.unwrap_or_default()
                } else {
                    Vec2::ZERO
                }
            }
            ZoneKind::Stick => {
                let len = d.length();
                let dz = dz(0.15);
                if len <= dz {
                    Vec2::ZERO
                } else {
                    d / len * ((len.min(1.0) - dz) / (1.0 - dz))
                }
            }
            ZoneKind::Pad => {
                if d.length() <= dz(0.4) {
                    Vec2::ZERO
                } else {
                    // An axis counts past tan 22.5° of the other: the
                    // nearest of eight 45° sectors, without trigonometry.
                    const TAN_22_5: f32 = 0.414_213_57;
                    let part = |a: f32, b: f32| {
                        if a.abs() > TAN_22_5 * b.abs() {
                            a.signum()
                        } else {
                            0.0
                        }
                    };
                    Vec2::new(part(d.x, d.y), part(d.y, d.x))
                }
            }
        };
        r.pressed = pointer.is_some_and(|id| self.pointers.is_pressed(id));
        r.device = Some(if pointer == Some(0) && !self.surface.coarse {
            Device::KeyboardMouse
        } else {
            Device::Touch
        });
        state.pointer = pointer;
        // An aimed button's knob is its aim, out to its reach.
        let room = if z.kind == ZoneKind::Button {
            z.reach()
        } else {
            radius
        };
        state.knob = if off.length() > room {
            off.normalize() * room
        } else {
            off
        };
        if z.kind == ZoneKind::Button && !z.aim.is_empty() {
            let a = Vec2::new(off.x, -off.y) / z.reach();
            let (len, dz) = (a.length(), dz(0.15));
            state.aim = if len <= dz {
                Vec2::ZERO
            } else {
                a / len * ((len.min(1.0) - dz) / (1.0 - dz))
            };
        }
        state.value = r.value;
        (r, state)
    }

    /// The analog value of a pad axis on `pad`, past its dead zone, y up.
    fn pad_axis(&self, a: GamepadAxis, pad: u32, o: &ReadOptions) -> f32 {
        let raw = self.pads.axis(a, pad);
        let dz = self.deadzones[pad as usize];
        let d = if o.deadzone > 0.0 {
            o.deadzone
        } else if a.is_trigger() {
            dz.trigger
        } else {
            dz.stick
        };
        let v = deadzone(raw, d);
        if matches!(a, GamepadAxis::LeftY | GamepadAxis::RightY) {
            -v
        } else {
            v
        }
    }

    /// One control's reading. Over several pads, the one that reads most.
    pub fn read(&self, control: Control, o: &ReadOptions) -> Reading {
        let mut r = Reading::default();
        match control {
            Control::Key(i) => {
                let i = i as usize;
                let on = self.input.contains(KeySet::Down, i);
                r.value.x = f32::from(u8::from(on));
                r.pressed = self.input.contains(KeySet::Pressed, i);
                r.released = self.input.contains(KeySet::Released, i);
                if on || r.pressed {
                    r.device = Some(Device::KeyboardMouse);
                }
            }
            Control::Mouse(b) => {
                let bit = b.bit();
                let on = self.input.buttons & bit != 0;
                r.value.x = f32::from(u8::from(on));
                r.pressed = self.input.buttons_pressed & bit != 0;
                r.released = self.input.buttons_released & bit != 0;
                if on || r.pressed {
                    r.device = Some(Device::KeyboardMouse);
                }
            }
            Control::PadButton(i) => {
                for pad in 0..MAX_GAMEPADS as u32 {
                    let (held, pressed, released) = self.pads.masks(pad);
                    let bit = 1u32 << i;
                    if held & bit != 0 || pressed & bit != 0 {
                        r.device.get_or_insert(self.pad_family(pad));
                    }
                    if held & bit != 0 {
                        r.value.x = 1.0;
                    }
                    r.pressed |= pressed & bit != 0;
                    r.released |= released & bit != 0;
                }
            }
            Control::Touch => {
                for id in self.touch_ids() {
                    if self.pointers.down(id) {
                        r.value.x = 1.0;
                    }
                    r.pressed |= self.pointers.is_pressed(id);
                    r.released |= self.pointers.is_released(id);
                }
                if r.value.x > 0.0 || r.pressed {
                    r.device = Some(Device::Touch);
                }
            }
            Control::Axis(axis, half) => {
                let (v, device) = match axis {
                    Axis::MouseX => (self.pointers.movement.x, Device::KeyboardMouse),
                    Axis::MouseY => (-self.pointers.movement.y, Device::KeyboardMouse),
                    Axis::WheelX => (self.input.wheel.x / 100.0, Device::KeyboardMouse),
                    Axis::WheelY => (-self.input.wheel.y / 100.0, Device::KeyboardMouse),
                    Axis::Pad(a) => {
                        let mut best = (0.0f32, Device::Xbox);
                        for pad in 0..MAX_GAMEPADS as u32 {
                            if !self.pads.is_connected(pad) {
                                continue;
                            }
                            let v = match half {
                                Half::Full => self.pad_axis(a, pad, o),
                                Half::Positive => self.pad_axis(a, pad, o).max(0.0),
                                Half::Negative => (-self.pad_axis(a, pad, o)).max(0.0),
                            };
                            if v.abs() > best.0.abs() {
                                best = (v, self.pad_family(pad));
                            }
                        }
                        r.value.x = best.0;
                        if best.0 != 0.0 {
                            r.device = Some(best.1);
                        }
                        return r;
                    }
                };
                r.value.x = match half {
                    Half::Full => v,
                    Half::Positive => v.max(0.0),
                    Half::Negative => (-v).max(0.0),
                };
                if r.value.x != 0.0 {
                    r.device = Some(device);
                }
            }
            Control::Axis2(a) => match a {
                Axis2::Mouse => {
                    let m = self.pointers.movement;
                    r.value = Vec2::new(m.x, -m.y);
                    if r.value != Vec2::ZERO {
                        r.device = Some(Device::KeyboardMouse);
                    }
                }
                Axis2::PadLeft | Axis2::PadRight => {
                    let (ax, ay) = if a == Axis2::PadLeft {
                        (GamepadAxis::LeftX, GamepadAxis::LeftY)
                    } else {
                        (GamepadAxis::RightX, GamepadAxis::RightY)
                    };
                    for pad in 0..MAX_GAMEPADS as u32 {
                        if !self.pads.is_connected(pad) {
                            continue;
                        }
                        let raw = Vec2::new(self.pads.axis(ax, pad), -self.pads.axis(ay, pad));
                        let d = if o.deadzone > 0.0 {
                            o.deadzone
                        } else {
                            self.deadzones[pad as usize].stick
                        };
                        let v = deadzone2(raw, d);
                        if v.length() > r.value.length() {
                            r.value = v;
                            r.device = Some(self.pad_family(pad));
                        }
                    }
                }
                Axis2::Dpad => {
                    let part = |b: u8| self.read(Control::PadButton(b), o);
                    let (up, down, left, right) = (part(12), part(13), part(14), part(15));
                    r.value = Vec2::new(right.value.x - left.value.x, up.value.x - down.value.x);
                    r.device = [up, down, left, right].iter().find_map(|p| p.device);
                }
            },
        }
        r
    }
}
