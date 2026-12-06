//! Injected host input events and their probe JSON wire codec.

use super::{A11yAct, KeyAction, Modifiers, PadLayout, PointerAction, PointerButton, RawPad};
use serde_json::{Value, json};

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
