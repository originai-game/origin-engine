use super::*;

/// How a button action triggers on press/hold/tap/double-tap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TriggerMode {
    /// Fires immediately on press edge (tick 0).
    #[default]
    Instant,
    /// Fires once held continuously for `min_ticks` ticks; stays down until release.
    Hold { min_ticks: u16 },
    /// Fires on release only if held for at most `max_ticks` ticks (mutually exclusive with Hold).
    Tap { max_ticks: u16 },
    /// Fires when pressed a second time within `window_ticks` ticks of the first press.
    DoubleTap { window_ticks: u16 },
}

/// A modifier control required to be held for a chord binding (e.g. `"Shift+KeyE"` or `"pad.leftBumper+pad.a"`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModifierControl {
    Exact(Control),
    AnyShift,
    AnyCtrl,
    AnyAlt,
    AnyMeta,
}

impl ModifierControl {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "Shift" => Some(Self::AnyShift),
            "Control" | "Ctrl" => Some(Self::AnyCtrl),
            "Alt" => Some(Self::AnyAlt),
            "Meta" => Some(Self::AnyMeta),
            other => Control::parse(other).map(Self::Exact),
        }
    }

    pub fn is_down(self, r: &Reader, o: &ReadOptions) -> bool {
        let down = |c: Control| r.read(c, o).value.x >= 0.5;
        let pair = |a: &str, b: &str| {
            Control::parse(a).is_some_and(down) || Control::parse(b).is_some_and(down)
        };
        match self {
            Self::Exact(c) => down(c),
            Self::AnyShift => pair("ShiftLeft", "ShiftRight"),
            Self::AnyCtrl => pair("ControlLeft", "ControlRight"),
            Self::AnyAlt => pair("AltLeft", "AltRight"),
            Self::AnyMeta => pair("MetaLeft", "MetaRight"),
        }
    }
}

/// Splits a chord specification such as `"Shift+KeyE"` or `"pad.leftBumper+pad.a"`
/// into `(modifiers, primary_control_str)`. Preserves trailing `+` on half-axes
/// such as `"pad.leftX+"` or `"Shift+pad.leftX+"`.
pub fn split_chord(spec: &str) -> (Vec<&str>, &str) {
    let mut parts = Vec::new();
    let bytes = spec.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'+' && i + 1 < bytes.len() && i > start {
            parts.push(&spec[start..i]);
            start = i + 1;
        }
        i += 1;
    }
    let primary = &spec[start..];
    (parts, primary)
}

/// Parses a chord spec into up to 2 modifiers and its primary [`Control`].
pub fn parse_chord(spec: &str) -> Option<(Vec<ModifierControl>, Control)> {
    let (mod_strs, primary_str) = split_chord(spec);
    if mod_strs.len() > 2 {
        return None;
    }
    let primary = Control::parse(primary_str)?;
    let mut mods = Vec::with_capacity(mod_strs.len());
    for m in mod_strs {
        mods.push(ModifierControl::parse(m)?);
    }
    Some((mods, primary))
}

/// One binding of an action: a control (optionally a chord like `"Shift+KeyE"` or
/// `"pad.leftBumper+pad.a"`), or a composite of parts (A and D as an axis, WASD
/// as two), with its own sensitivity and dead zone.
#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    /// The control ([`Control::parse`] or chord `"Mod+Control"`, up to 2 modifiers);
    /// empty for a composite or an unbound slot.
    pub control: String,
    /// A one-axis composite's parts.
    pub negative: String,
    pub positive: String,
    /// A two-axis composite's parts.
    pub up: String,
    pub down: String,
    pub left: String,
    pub right: String,
    /// Multiplies the value (negative inverts): the binding's sensitivity.
    pub scale: f32,
    /// A two-axis value's y is turned over.
    pub invert_y: bool,
    /// A pad axis's dead zone, over the pad's when above 0.
    pub deadzone: f32,
}

impl Default for Binding {
    fn default() -> Self {
        Binding {
            control: String::new(),
            negative: String::new(),
            positive: String::new(),
            up: String::new(),
            down: String::new(),
            left: String::new(),
            right: String::new(),
            scale: 1.0,
            invert_y: false,
            deadzone: 0.0,
        }
    }
}

pub(super) fn f32_of(v: &Value, key: &str, default: f32) -> Result<f32, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(x) => x
            .as_f64()
            .map(|f| f as f32)
            .filter(|f| f.is_finite())
            .ok_or_else(|| format!("{key} is a finite number")),
    }
}

pub(super) fn str_of(v: &Value, key: &str) -> Result<String, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(x) => x
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("{key} is a string")),
    }
}

pub(super) fn bool_of(v: &Value, key: &str, default: bool) -> Result<bool, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(x) => x.as_bool().ok_or_else(|| format!("{key} is true or false")),
    }
}

impl Binding {
    /// A binding of one control (supports chord syntax like `"Shift+KeyE"`).
    pub fn control(name: &str) -> Binding {
        Binding {
            control: name.to_string(),
            ..Binding::default()
        }
    }

    /// A binding with explicit chord modifiers (up to 2), encoded canonically in `control`.
    pub fn with_modifiers(control: &str, modifiers: &[&str]) -> Binding {
        let full = if modifiers.is_empty() {
            control.to_string()
        } else {
            format!("{}+{control}", modifiers.join("+"))
        };
        Binding {
            control: full,
            ..Binding::default()
        }
    }

    /// The chord modifiers parsed from `self.control`, if any.
    pub fn modifiers(&self) -> Vec<&str> {
        split_chord(&self.control).0
    }

    /// A one-axis composite.
    pub fn axis(negative: &str, positive: &str) -> Binding {
        Binding {
            negative: negative.into(),
            positive: positive.into(),
            ..Binding::default()
        }
    }

    /// A two-axis composite (WASD: `plane("KeyW", "KeyS", "KeyA", "KeyD")`).
    pub fn plane(up: &str, down: &str, left: &str, right: &str) -> Binding {
        Binding {
            up: up.into(),
            down: down.into(),
            left: left.into(),
            right: right.into(),
            ..Binding::default()
        }
    }

    /// A composite part's control (`None` for a name that is no part).
    pub fn part(&self, part: &str) -> Option<&str> {
        Some(match part {
            "negative" => &self.negative,
            "positive" => &self.positive,
            "up" => &self.up,
            "down" => &self.down,
            "left" => &self.left,
            "right" => &self.right,
            _ => return None,
        })
    }

    pub(super) fn part_mut(&mut self, part: &str) -> Option<&mut String> {
        Some(match part {
            "negative" => &mut self.negative,
            "positive" => &mut self.positive,
            "up" => &mut self.up,
            "down" => &mut self.down,
            "left" => &mut self.left,
            "right" => &mut self.right,
            _ => return None,
        })
    }

    /// Every part's name and control, in the order prompts read them
    /// (up, left, down, right: W A S D; negative, positive).
    fn parts(&self) -> [(&'static str, &str); 6] {
        [
            ("up", &self.up),
            ("left", &self.left),
            ("down", &self.down),
            ("right", &self.right),
            ("negative", &self.negative),
            ("positive", &self.positive),
        ]
    }

    /// Whether it binds nothing (an unbound slot).
    pub fn is_empty(&self) -> bool {
        self.control.is_empty() && !self.is_composite()
    }

    /// Whether it is a composite.
    pub fn is_composite(&self) -> bool {
        self.parts().iter().any(|(_, c)| !c.is_empty())
    }

    /// A single analog control (the mouse's movement, the wheel, a stick,
    /// a trigger): what a player's sensitivity scales. Keys,
    /// buttons, the d-pad and composites read whole.
    pub fn is_analog(&self) -> bool {
        !self.is_composite()
            && matches!(
                parse_chord(&self.control).map(|(_, c)| c),
                Some(Control::Axis(..))
                    | Some(Control::Axis2(
                        Axis2::Mouse | Axis2::PadLeft | Axis2::PadRight
                    ))
            )
    }

    /// Its controls with the part each is (`None`: the binding's own),
    /// skipping names that name none.
    pub fn controls(&self) -> Vec<(Option<&'static str>, Control)> {
        let mut out = Vec::new();
        if let Some((_, c)) = parse_chord(&self.control) {
            out.push((None, c));
        }
        for (part, name) in self.parts() {
            if let Some(c) = Control::parse(name) {
                out.push((Some(part), c));
            }
        }
        out
    }

    /// Its controls together with any chord modifiers (`None`: the binding's own).
    pub fn chord_controls(&self) -> Vec<(Option<&'static str>, Vec<ModifierControl>, Control)> {
        let mut out = Vec::new();
        if let Some((mods, c)) = parse_chord(&self.control) {
            out.push((None, mods, c));
        }
        for (part, name) in self.parts() {
            if let Some((mods, c)) = parse_chord(name) {
                out.push((Some(part), mods, c));
            }
        }
        out
    }

    fn options(&self, device_mask: DeviceMask) -> ReadOptions {
        ReadOptions {
            deadzone: self.deadzone,
            device_mask,
        }
    }

    /// Whether it fits an action of `kind`: the reason when it does not.
    pub fn check(&self, kind: ActionKind) -> Result<(), String> {
        if !self.scale.is_finite() {
            return Err("scale is a finite number".into());
        }
        if !(0.0..=0.95).contains(&self.deadzone) {
            return Err("deadzone is 0 to 0.95".into());
        }
        let parse = |name: &str| -> Result<Option<Control>, String> {
            if name.is_empty() {
                return Ok(None);
            }
            Control::parse(name)
                .map(Some)
                .ok_or_else(|| format!("'{name}' names no control: {NO_CONTROL}"))
        };
        let control = if self.control.is_empty() {
            None
        } else {
            let (mods, c) = parse_chord(&self.control)
                .ok_or_else(|| format!("'{}' names no control: {NO_CONTROL}", self.control))?;
            if mods.len() > 2 {
                return Err("a chord binding takes at most 2 modifiers".into());
            }
            Some(c)
        };
        let composite = self.is_composite();
        if control.is_some() && composite {
            return Err(format!(
                "a binding is a control or a composite, not both: '{}' with parts",
                self.control
            ));
        }
        for (part, name) in self.parts() {
            let Some(c) = parse(name)? else { continue };
            if !kind.parts().contains(&part) {
                return Err(match kind {
                    ActionKind::Button => format!(
                        "a button action binds single controls: write {{ control: \"{name}\" }}, not {part}"
                    ),
                    ActionKind::Axis => {
                        format!("an axis's composite has negative and positive, not {part}")
                    }
                    ActionKind::Axis2 => {
                        format!("a two-axis composite has up, down, left and right, not {part}")
                    }
                });
            }
            if c.shape() != Shape::Digital {
                return Err(format!(
                    "a composite's {part} is 0 to 1 (a key, a button, a trigger or a half axis such as {name}+), not '{name}'"
                ));
            }
        }
        if let Some(c) = control {
            match (kind, c.shape()) {
                (ActionKind::Axis2, Shape::Plane) => {}
                (ActionKind::Axis2, _) => {
                    return Err(format!(
                        "'{}' is one axis: a two-axis action binds pad.leftXY, pad.rightXY, pad.dpad, mouse.xy, or a composite (up, down, left, right)",
                        self.control
                    ));
                }
                (_, Shape::Plane) => {
                    return Err(format!(
                        "'{}' is two axes: bind it to an axis2 action, or take one of its axes (pad.leftX)",
                        self.control
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn from_json(v: &Value) -> Result<Binding, String> {
        if !v.is_object() {
            return Err("a binding is an object such as { control: \"KeyW\" }".into());
        }
        let mut control = str_of(v, "control")?;
        if let Some(Value::Array(a)) = v.get("modifiers") {
            let mut prefix = Vec::with_capacity(a.len());
            for m in a {
                prefix.push(
                    m.as_str()
                        .ok_or_else(|| "modifiers is a list of control strings".to_string())?,
                );
            }
            if !prefix.is_empty() && !control.is_empty() {
                control = format!("{}+{control}", prefix.join("+"));
            }
        }
        Ok(Binding {
            control,
            negative: str_of(v, "negative")?,
            positive: str_of(v, "positive")?,
            up: str_of(v, "up")?,
            down: str_of(v, "down")?,
            left: str_of(v, "left")?,
            right: str_of(v, "right")?,
            scale: f32_of(v, "scale", 1.0)?,
            invert_y: bool_of(v, "invertY", false)?,
            deadzone: f32_of(v, "deadzone", 0.0)?,
        })
    }

    /// As JSON, its defaults left out.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        for (key, val) in [
            ("control", &self.control),
            ("negative", &self.negative),
            ("positive", &self.positive),
            ("up", &self.up),
            ("down", &self.down),
            ("left", &self.left),
            ("right", &self.right),
        ] {
            if !val.is_empty() {
                m.insert(key.into(), json!(val));
            }
        }
        if self.scale != 1.0 {
            m.insert("scale".into(), json!(self.scale));
        }
        if self.invert_y {
            m.insert("invertY".into(), json!(true));
        }
        if self.deadzone != 0.0 {
            m.insert("deadzone".into(), json!(self.deadzone));
        }
        Value::Object(m)
    }

    /// Its reading this tick for an action of `kind` (x for one value),
    /// with `muted` controls reading nothing, filtered by `device_mask`.
    pub(super) fn read(
        &self,
        kind: ActionKind,
        r: &Reader,
        device_mask: DeviceMask,
        muted: &dyn Fn(Control) -> bool,
    ) -> Reading {
        let o = self.options(device_mask);
        let one = |name: &str| -> Reading {
            match Control::parse(name) {
                Some(c) if !muted(c) => r.read(c, &o),
                _ => Reading::default(),
            }
        };
        if !self.control.is_empty() {
            let Some((chord_mods, primary)) = parse_chord(&self.control) else {
                return Reading::default();
            };
            for mc in chord_mods {
                if !mc.is_down(r, &o) {
                    return Reading::default();
                }
            }
            let mut out = if muted(primary) {
                Reading::default()
            } else {
                r.read(primary, &o)
            };
            match kind {
                ActionKind::Button => out.value = Vec2::new(out.value.x.abs().min(1.0), 0.0),
                ActionKind::Axis => out.value.x *= self.scale,
                ActionKind::Axis2 => {
                    if self.invert_y {
                        out.value.y = -out.value.y;
                    }
                    out.value *= self.scale;
                }
            }
            return out;
        }
        let parts: Vec<(&str, Reading)> = self
            .parts()
            .iter()
            .filter(|(_, c)| !c.is_empty())
            .map(|(p, c)| (*p, one(c)))
            .collect();
        let get = |p: &str| {
            parts
                .iter()
                .find(|(q, _)| *q == p)
                .map_or(0.0, |(_, r)| r.value.x.clamp(0.0, 1.0))
        };
        let mut out = Reading {
            pressed: parts.iter().any(|(_, r)| r.pressed),
            released: parts.iter().any(|(_, r)| r.released),
            device: parts.iter().find_map(|(_, r)| r.device),
            ..Reading::default()
        };
        match kind {
            ActionKind::Button => {}
            ActionKind::Axis => out.value.x = (get("positive") - get("negative")) * self.scale,
            ActionKind::Axis2 => {
                let mut v = Vec2::new(get("right") - get("left"), get("up") - get("down"));
                if v.length() > 1.0 {
                    v = v.normalize();
                }
                if self.invert_y {
                    v.y = -v.y;
                }
                out.value = v * self.scale;
            }
        }
        out
    }
}

pub(super) fn set_field(b: &mut Binding, name: &str, to: &str) {
    let field = if name.is_empty() {
        &mut b.control
    } else {
        b.part_mut(name).expect("a part")
    };
    *field = to.to_string();
}

/// Whether two controls read the same input (a stick and one of its axes,
/// a half axis and the whole, the d-pad and its buttons).
pub fn overlaps(a: Control, b: Control) -> bool {
    let axes_of = |s: Axis2| -> &'static [Axis] {
        match s {
            Axis2::Mouse => &[Axis::MouseX, Axis::MouseY],
            Axis2::PadLeft => &[Axis::Pad(GamepadAxis::LeftX), Axis::Pad(GamepadAxis::LeftY)],
            Axis2::PadRight => &[
                Axis::Pad(GamepadAxis::RightX),
                Axis::Pad(GamepadAxis::RightY),
            ],
            Axis2::Dpad => &[],
        }
    };
    match (a, b) {
        // Touch zones may lie apart: touches never conflict.
        (Control::Touch, _) | (_, Control::Touch) => false,
        (Control::Axis(x, hx), Control::Axis(y, hy)) => {
            x == y && (hx == hy || hx == Half::Full || hy == Half::Full)
        }
        (Control::Axis2(s), Control::Axis(x, _)) | (Control::Axis(x, _), Control::Axis2(s)) => {
            axes_of(s).contains(&x)
        }
        (Control::Axis2(Axis2::Dpad), Control::PadButton(i))
        | (Control::PadButton(i), Control::Axis2(Axis2::Dpad)) => (12..=15).contains(&i),
        _ => a == b,
    }
}
