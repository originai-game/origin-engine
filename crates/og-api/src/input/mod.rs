//! Pure input protocol vocabulary shared across L2 domain crates (`og-input`,
//! `og-probe`, `og-ui-next`) and `og-runtime` with zero domain-to-domain edges.

pub mod keys;

pub use keys::{KEY_CODES, KEY_SET_BITS, key_for_char, key_index};

use serde_json::{Value, json};

/// The most pointers held at once (`og.Pointers`): ids 0 to 4.
pub const MAX_POINTERS: usize = 5;
/// The most gamepads read at once (`og.Gamepad`): pads 0 to 7.
pub const MAX_GAMEPADS: usize = 8;
/// The raw buttons a host sends (more are dropped).
pub const RAW_BUTTONS: usize = 24;
/// The raw axes a host sends, hat 0 apart (more are dropped).
pub const RAW_AXES: usize = 8;

/// Standard-mapping buttons (W3C Gamepad `standard` layout), by index.
pub const GAMEPAD_BUTTONS: [&str; 17] = [
    "a",
    "b",
    "x",
    "y",
    "leftBumper",
    "rightBumper",
    "leftTrigger",
    "rightTrigger",
    "back",
    "start",
    "leftStick",
    "rightStick",
    "up",
    "down",
    "left",
    "right",
    "home",
];

/// The index of a standard-mapping button name ([`GAMEPAD_BUTTONS`]).
pub fn gamepad_button(name: &str) -> Option<usize> {
    GAMEPAD_BUTTONS.iter().position(|n| *n == name)
}

/// Quantizes a sub-tick offset in `[-1.0, 1.0]` to Q15 fixed-point (`i16`).
#[inline]
pub fn quantize_subtick(at: f32) -> i16 {
    if !at.is_finite() {
        return 0;
    }
    (at.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Dequantizes a Q15 fixed-point sub-tick offset back to `[-1.0, 1.0]`.
#[inline]
pub fn dequantize_subtick(q15: i16) -> f32 {
    f32::from(q15) / 32767.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    /// Down, then up on the next tick.
    Press,
    /// Held down until an up.
    Down,
    /// Released.
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerAction {
    /// Down, then up on the next tick, at the point.
    Click,
    Move,
    Down,
    Up,
}

/// A physical pointer button; `None` is a hover move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PointerButton {
    None,
    Left,
    Middle,
    Right,
}

impl PointerButton {
    /// Every button, in variant order (the IDL's `PointerButton`).
    pub const ALL: [PointerButton; 4] = [
        PointerButton::None,
        PointerButton::Left,
        PointerButton::Middle,
        PointerButton::Right,
    ];

    /// The variant names, by index: the `variants` of the events' `button` enum field.
    pub const NAMES: [&'static str; 4] = ["none", "left", "middle", "right"];

    /// Its bit in `og.Input::buttons`: left 1, middle 2, right 4, none 0.
    pub fn bit(self) -> u32 {
        match self {
            PointerButton::None => 0,
            PointerButton::Left => 1,
            PointerButton::Middle => 2,
            PointerButton::Right => 4,
        }
    }

    /// Its variant index (none 0, left 1, middle 2, right 3).
    pub fn index(self) -> u32 {
        match self {
            PointerButton::None => 0,
            PointerButton::Left => 1,
            PointerButton::Middle => 2,
            PointerButton::Right => 3,
        }
    }

    /// The button of a variant index.
    pub fn from_index(index: u32) -> Option<PointerButton> {
        PointerButton::ALL.get(index as usize).copied()
    }

    /// Its IDL name: `none`, `left`, `middle`, `right`.
    pub fn name(self) -> &'static str {
        PointerButton::NAMES[self.index() as usize]
    }

    /// The button an IDL name names.
    pub fn from_name(name: &str) -> Option<PointerButton> {
        PointerButton::NAMES
            .iter()
            .position(|n| *n == name)
            .map(|i| PointerButton::ALL[i])
    }
}

/// Modifier keys held during a key event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub alt: bool,
    pub control: bool,
    /// Command on macOS, the Windows key on Windows.
    pub platform: bool,
    pub shift: bool,
}

/// The order a raw pad's buttons and axes follow: who listed them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PadLayout {
    #[default]
    Standard,
    Web,
    Linux,
    Windows,
    Mac,
    XInput,
}

impl PadLayout {
    pub const ALL: [PadLayout; 6] = [
        PadLayout::Standard,
        PadLayout::Web,
        PadLayout::Linux,
        PadLayout::Windows,
        PadLayout::Mac,
        PadLayout::XInput,
    ];
    const NAMES: [&'static str; 6] = ["standard", "web", "linux", "windows", "macos", "xinput"];
    /// The database's `platform:` value for each.
    pub const PLATFORMS: [&'static str; 6] = ["", "Web", "Linux", "Windows", "Mac OS X", "XInput"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    pub fn from_name(n: &str) -> Option<PadLayout> {
        Self::ALL.into_iter().find(|l| l.name() == n)
    }

    pub fn index(self) -> u32 {
        self as u32
    }

    pub fn from_index(i: u32) -> Option<PadLayout> {
        Self::ALL.get(i as usize).copied()
    }

    pub fn from_platform(p: &str) -> Option<PadLayout> {
        Self::ALL
            .into_iter()
            .find(|l| *l != PadLayout::Standard && Self::PLATFORMS[*l as usize] == p)
    }
}

/// One pad as its host reads it, before any mapping.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawPad {
    /// Its slot, 0 to 7.
    pub pad: u32,
    pub connected: bool,
    pub layout: PadLayout,
    /// SDL's GUID: bus, CRC, vendor, product and version (little-endian).
    pub guid: [u8; 16],
    /// Each button's value, 0 to 1.
    pub buttons: [f32; RAW_BUTTONS],
    /// Each axis, -1 to 1 (a trigger on an axis rests at -1).
    pub axes: [f32; RAW_AXES],
    /// Hat 0's held directions: 1 up, 2 right, 4 down, 8 left.
    pub hat: u8,
}

impl RawPad {
    /// SDL's GUID of a USB pad from its vendor and product ids.
    pub fn usb_guid(vendor: u16, product: u16) -> [u8; 16] {
        let mut g = [0u8; 16];
        g[0] = 0x03;
        g[4..6].copy_from_slice(&vendor.to_le_bytes());
        g[8..10].copy_from_slice(&product.to_le_bytes());
        g
    }

    /// A pad in the standard layout: `buttons` a mask of GAMEPAD_BUTTONS,
    /// the sticks y down, the analog triggers.
    pub fn standard(pad: u32, buttons: u32, sticks: [f32; 4], triggers: [f32; 2]) -> RawPad {
        let mut raw = RawPad {
            pad,
            connected: true,
            ..RawPad::default()
        };
        for (i, b) in raw
            .buttons
            .iter_mut()
            .enumerate()
            .take(GAMEPAD_BUTTONS.len())
        {
            *b = f32::from(u8::from(buttons & (1 << i) != 0));
        }
        raw.buttons[6] = raw.buttons[6].max(triggers[0]);
        raw.buttons[7] = raw.buttons[7].max(triggers[1]);
        raw.axes[..4].copy_from_slice(&sticks);
        raw
    }

    /// Its vendor id (0 when its GUID does not carry one).
    pub fn vendor(&self) -> u16 {
        u16::from_le_bytes([self.guid[4], self.guid[5]])
    }

    /// Every value is finite and the slot is a pad's.
    pub fn is_valid(&self) -> bool {
        (self.pad as usize) < MAX_GAMEPADS
            && self.buttons.iter().chain(&self.axes).all(|v| v.is_finite())
    }
}

/// What an assistive technology asks of one UI control (the `a11y` kind).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A11yAct {
    Focus,
    Activate,
    Increment,
    Decrement,
    Agent,
    Release,
}

impl A11yAct {
    pub const ALL: [A11yAct; 6] = [
        A11yAct::Focus,
        A11yAct::Activate,
        A11yAct::Increment,
        A11yAct::Decrement,
        A11yAct::Agent,
        A11yAct::Release,
    ];
    pub const NAMES: [&'static str; 6] = [
        "focus",
        "activate",
        "increment",
        "decrement",
        "agent",
        "release",
    ];

    pub fn index(self) -> u32 {
        A11yAct::ALL.iter().position(|a| *a == self).unwrap_or(0) as u32
    }

    pub fn from_index(index: u32) -> Option<A11yAct> {
        A11yAct::ALL.get(index as usize).copied()
    }

    pub fn name(self) -> &'static str {
        A11yAct::NAMES[self.index() as usize]
    }

    pub fn from_name(name: &str) -> Option<A11yAct> {
        A11yAct::NAMES
            .iter()
            .position(|n| *n == name)
            .map(|i| A11yAct::ALL[i])
    }
}

/// One input event in the engine's vocabulary.
#[derive(Clone, Debug, PartialEq)]
pub enum InjectedInput {
    Intent {
        name: String,
        layout_hash: u64,
        payload: Vec<u8>,
    },
    Key {
        key: String,
        action: KeyAction,
        modifiers: Modifiers,
        /// Quantized sub-tick timestamp in Q15 (`[-32767..=32767]` -> `[-1.0..=1.0]` ticks).
        subtick_q15: i16,
    },
    Pointer {
        action: PointerAction,
        x: f32,
        y: f32,
        button: PointerButton,
        id: u32,
        movement_x: f32,
        movement_y: f32,
        /// Quantized sub-tick timestamp in Q15 (`[-32767..=32767]` -> `[-1.0..=1.0]` ticks).
        subtick_q15: i16,
    },
    Wheel {
        x: f32,
        y: f32,
        delta_x: f32,
        delta_y: f32,
    },
    Gamepad(RawPad),
    Text {
        text: String,
        composing: bool,
    },
    A11y {
        action: A11yAct,
        path: String,
        name: String,
        value: String,
    },
    PointerLock {
        locked: bool,
    },
}

fn number(value: &Value, key: &str) -> Option<f32> {
    let n = value.get(key)?.as_f64()?;
    (n.is_finite() && n.abs() <= f64::from(f32::MAX)).then_some(n as f32)
}

fn optional_number(value: &Value, key: &str) -> Option<f32> {
    match value.get(key) {
        None | Some(Value::Null) => Some(0.0),
        Some(_) => number(value, key),
    }
}

fn optional_subtick(value: &Value) -> Option<i16> {
    match value.get("subtickQ15") {
        None | Some(Value::Null) => Some(0),
        Some(v) => i16::try_from(v.as_i64()?).ok(),
    }
}

impl InjectedInput {
    /// The quantized Q15 sub-tick timestamp carried by this event (`0` if discrete/none).
    #[inline]
    pub fn subtick_q15(&self) -> i16 {
        match self {
            InjectedInput::Key { subtick_q15, .. } | InjectedInput::Pointer { subtick_q15, .. } => {
                *subtick_q15
            }
            _ => 0,
        }
    }

    /// Returns a copy with its quantized Q15 sub-tick stamp set (for Key/Pointer).
    pub fn with_subtick_q15(mut self, q15: i16) -> Self {
        match &mut self {
            InjectedInput::Key { subtick_q15, .. } | InjectedInput::Pointer { subtick_q15, .. } => {
                *subtick_q15 = q15
            }
            _ => {}
        }
        self
    }

    /// The event a JSON value describes, or `None` for a value of no known shape.
    pub fn from_json(value: &Value) -> Option<InjectedInput> {
        match value.get("kind")?.as_str()? {
            "intent" => Some(InjectedInput::Intent {
                name: value.get("name")?.as_str()?.to_owned(),
                layout_hash: value.get("layoutHash")?.as_str()?.parse().ok()?,
                payload: value
                    .get("payload")?
                    .as_array()?
                    .iter()
                    .map(|v| u8::try_from(v.as_u64()?).ok())
                    .collect::<Option<Vec<_>>>()?,
            }),
            "key" => {
                let key = value.get("key")?.as_str()?;
                if key.is_empty() {
                    return None;
                }
                let action = match value.get("action")?.as_str()? {
                    "press" => KeyAction::Press,
                    "down" => KeyAction::Down,
                    "up" => KeyAction::Up,
                    _ => return None,
                };
                let modifiers = match value.get("modifiers") {
                    None | Some(Value::Null) => Modifiers::default(),
                    Some(m) => Modifiers {
                        alt: m.get("alt")?.as_bool()?,
                        control: m.get("control")?.as_bool()?,
                        platform: m.get("platform")?.as_bool()?,
                        shift: m.get("shift")?.as_bool()?,
                    },
                };
                Some(InjectedInput::Key {
                    key: key.to_owned(),
                    action,
                    modifiers,
                    subtick_q15: optional_subtick(value)?,
                })
            }
            "pointer" => Some(InjectedInput::Pointer {
                action: match value.get("action")?.as_str()? {
                    "click" => PointerAction::Click,
                    "move" => PointerAction::Move,
                    "down" => PointerAction::Down,
                    "up" => PointerAction::Up,
                    _ => return None,
                },
                x: number(value, "x")?,
                y: number(value, "y")?,
                button: PointerButton::from_name(value.get("button")?.as_str()?)?,
                id: match value.get("id") {
                    None | Some(Value::Null) => 0,
                    Some(v) => u32::try_from(v.as_u64()?).ok()?,
                },
                movement_x: optional_number(value, "movementX")?,
                movement_y: optional_number(value, "movementY")?,
                subtick_q15: optional_subtick(value)?,
            }),
            "pointerLock" => Some(InjectedInput::PointerLock {
                locked: value.get("locked")?.as_bool()?,
            }),
            "gamepad" => {
                let mut raw = RawPad {
                    pad: match value.get("pad") {
                        None | Some(Value::Null) => 0,
                        Some(v) => u32::try_from(v.as_u64()?).ok()?,
                    },
                    connected: match value.get("connected") {
                        None | Some(Value::Null) => true,
                        Some(v) => v.as_bool()?,
                    },
                    layout: match value.get("layout") {
                        None | Some(Value::Null) => PadLayout::Standard,
                        Some(v) => PadLayout::from_name(v.as_str()?)?,
                    },
                    hat: match value.get("hat") {
                        None | Some(Value::Null) => 0,
                        Some(v) => u8::try_from(v.as_u64()?).ok().filter(|h| *h < 16)?,
                    },
                    ..RawPad::default()
                };
                if let Some(g) = value.get("guid").filter(|g| !g.is_null()) {
                    let g = g.as_str()?;
                    if g.len() != 32 {
                        return None;
                    }
                    for (i, b) in raw.guid.iter_mut().enumerate() {
                        *b = u8::from_str_radix(g.get(2 * i..2 * i + 2)?, 16).ok()?;
                    }
                }
                let floats = |key: &str, out: &mut [f32]| -> Option<()> {
                    if let Some(list) = value.get(key).and_then(Value::as_array) {
                        if list.len() > out.len() {
                            return None;
                        }
                        for (o, v) in out.iter_mut().zip(list) {
                            let f = v.as_f64()?;
                            if !f.is_finite() {
                                return None;
                            }
                            *o = f as f32;
                        }
                    }
                    Some(())
                };
                floats("buttons", &mut raw.buttons)?;
                floats("axes", &mut raw.axes)?;
                Some(InjectedInput::Gamepad(raw))
            }
            "text" => Some(InjectedInput::Text {
                text: value.get("text")?.as_str()?.to_owned(),
                composing: match value.get("composing") {
                    None | Some(Value::Null) => false,
                    Some(v) => v.as_bool()?,
                },
            }),
            "a11y" => {
                let path = value.get("path")?.as_str()?;
                if path.is_empty() {
                    return None;
                }
                let text = |key: &str| match value.get(key) {
                    None | Some(Value::Null) => Some(String::new()),
                    Some(v) => v.as_str().map(str::to_owned),
                };
                let action = A11yAct::from_name(value.get("action")?.as_str()?)?;
                let name = text("name")?;
                if (action == A11yAct::Agent) == name.is_empty() {
                    return None;
                }
                Some(InjectedInput::A11y {
                    action,
                    path: path.to_owned(),
                    name,
                    value: text("value")?,
                })
            }
            "wheel" => Some(InjectedInput::Wheel {
                x: number(value, "x")?,
                y: number(value, "y")?,
                delta_x: number(value, "deltaX")?,
                delta_y: number(value, "deltaY")?,
            }),
            _ => None,
        }
    }

    /// The event as the current probe contract JSON.
    pub fn to_json(&self) -> Value {
        match self {
            InjectedInput::Intent {
                name,
                layout_hash,
                payload,
            } => json!({
                "kind": "intent", "name": name,
                "layoutHash": layout_hash.to_string(), "payload": payload,
            }),
            InjectedInput::Key {
                key,
                action,
                modifiers,
                subtick_q15,
            } => {
                let mut v = json!({
                    "kind": "key",
                    "key": key,
                    "action": match action { KeyAction::Press => "press", KeyAction::Down => "down", KeyAction::Up => "up" },
                    "modifiers": {"alt": modifiers.alt, "control": modifiers.control, "platform": modifiers.platform, "shift": modifiers.shift},
                });
                if *subtick_q15 != 0 {
                    v["subtickQ15"] = json!(subtick_q15);
                }
                v
            }
            InjectedInput::Pointer {
                action,
                x,
                y,
                button,
                id,
                movement_x,
                movement_y,
                subtick_q15,
            } => {
                let mut v = json!({
                    "kind": "pointer",
                    "action": match action { PointerAction::Click => "click", PointerAction::Move => "move", PointerAction::Down => "down", PointerAction::Up => "up" },
                    "x": x, "y": y, "button": button.name(),
                });
                if *id != 0 {
                    v["id"] = json!(id);
                }
                if *movement_x != 0.0 || *movement_y != 0.0 {
                    v["movementX"] = json!(movement_x);
                    v["movementY"] = json!(movement_y);
                }
                if *subtick_q15 != 0 {
                    v["subtickQ15"] = json!(subtick_q15);
                }
                v
            }
            InjectedInput::PointerLock { locked } => {
                json!({"kind": "pointerLock", "locked": locked})
            }
            InjectedInput::Gamepad(g) => {
                let trim = |v: &[f32]| {
                    let n = v.iter().rposition(|x| *x != 0.0).map_or(0, |i| i + 1);
                    v[..n].to_vec()
                };
                json!({
                    "kind": "gamepad",
                    "pad": g.pad,
                    "connected": g.connected,
                    "layout": g.layout.name(),
                    "guid": g.guid.iter().map(|b| format!("{b:02x}")).collect::<String>(),
                    "buttons": trim(&g.buttons),
                    "axes": trim(&g.axes),
                    "hat": g.hat,
                })
            }
            InjectedInput::Wheel {
                x,
                y,
                delta_x,
                delta_y,
            } => {
                json!({"kind": "wheel", "x": x, "y": y, "deltaX": delta_x, "deltaY": delta_y})
            }
            InjectedInput::Text { text, composing } => {
                let mut v = json!({"kind": "text", "text": text});
                if *composing {
                    v["composing"] = json!(true);
                }
                v
            }
            InjectedInput::A11y {
                action,
                path,
                name,
                value,
            } => {
                let mut v = json!({"kind": "a11y", "action": action.name(), "path": path});
                if *action == A11yAct::Agent {
                    v["name"] = json!(name);
                    v["value"] = json!(value);
                }
                v
            }
        }
    }
}
