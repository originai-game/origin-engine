//! Gameplay actions (IDL `input.ActionDesc`): named buttons and one- and
//! two-axis values bound to controls ([`crate::Control`]: keys, the mouse,
//! the wheel, pad buttons, sticks and triggers, touch), in contexts, with
//! dead zones, sensitivity, holds and toggles; the player's rebinding with
//! conflict detection, a key-capture flow for a controls screen, and
//! bindings saved and loaded as text; the glyph of an action's binding on
//! the device used last; rumble requests for the host.
//!
//! An [`ActionMap`] is sampled once per tick, before the game's systems,
//! from the tick's `og.Input`, `og.Pointers` and `og.Gamepad`
//! ([`ActionMap::sample`]). Those are world state, and the map with its
//! per-action state is a state block ([`ActionsBlock`]), so snapshots carry
//! it, the world hash covers it, and a replay reads the same actions. Like
//! og.Input it is each peer's own: lockstep leaves it out of the hash it
//! compares, and a game hands its actions to og.net.submit.
//!
//! Edges follow og.Input's: `pressed` and `released` last one tick, and a
//! tap shorter than a tick sets both. An analog control presses a button
//! action at its threshold and releases it under three quarters of it.

use crate::control::{
    Axis, Axis2, Control, ControlZone, Half, PadDeadzone, ReadOptions, Reader, Reading, Shape,
    Surface, ZoneKind, ZoneState, deadzone, deadzone2,
};
use crate::event::{GAMEPAD_BUTTONS, MAX_GAMEPADS, MAX_POINTERS};
use crate::glyph::{Device, Glyph};
use crate::resource::{Gamepad, GamepadAxis, Input, KeySet, Pointers};
use og_core::glam::Vec2;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
mod binding;
mod block;
mod glyph;
mod rebind;
pub use binding::*;
pub use block::*;
pub use glyph::*;
pub use rebind::*;

/// The state block an [`ActionMap`] is saved in.
pub const ACTIONS_BLOCK: &str = "og.input.actions";
/// The engine system that samples it, first in the tick.
pub const ACTIONS_SYSTEM: &str = "og.input.actions";
/// The context an action is in when its desc names none.
pub const DEFAULT_CONTEXT: &str = "gameplay";
/// The context of the UI's built-in actions ([`ui_actions`]): live behind
/// the ones [`ActionMap::set_contexts`] names, unless it names it.
pub const UI_CONTEXT: &str = "ui";

/// The UI's built-in actions, in [`UI_CONTEXT`]: what the UI's focus,
/// tabs, dialogs and prompts answer (docs/ui.md §2.1). Every map
/// [`install`] makes has them; a game redefines one with its own desc
/// (og.input.defineAction), and the player rebinds them as any action.
pub fn ui_actions() -> Vec<ActionDesc> {
    let a = |name: &str, controls: &[&str], label: &str| ActionDesc {
        name: name.into(),
        context: UI_CONTEXT.into(),
        label: label.into(),
        bindings: controls
            .iter()
            .map(|c| Binding {
                control: c.to_string(),
                ..Binding::default()
            })
            .collect(),
        ..ActionDesc::default()
    };
    vec![
        a("confirm", &["Enter", "Space", "pad.a"], "Confirm"),
        a("back", &["Escape", "pad.b"], "Back"),
        a(
            "tabNext",
            &["KeyE", "BracketRight", "pad.rightBumper"],
            "Next tab",
        ),
        a(
            "tabPrev",
            &["KeyQ", "BracketLeft", "pad.leftBumper"],
            "Previous tab",
        ),
        a("details", &["KeyX", "pad.y"], "Details"),
        // A held piece turns a quarter (an inventory's item, a placed
        // building): R, as in the games that carry items in grids, and the
        // pad's free face button.
        a("rotate", &["KeyR", "pad.x"], "Rotate"),
    ]
}

const NO_CONTROL: &str = "write a key code (KeyW, Space), mouse.left, mouse.xy, wheel.y, pad.a, pad.leftX, pad.leftXY, pad.dpad or touch; a one-axis control takes + or - for its half (pad.leftX+)";

/// What an action gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionKind {
    /// On or off.
    #[default]
    Button,
    /// One value, -1..1.
    Axis,
    /// Two values, x right and y up.
    Axis2,
}

impl ActionKind {
    pub const NAMES: [&'static str; 3] = ["button", "axis", "axis2"];
    const ALL: [ActionKind; 3] = [ActionKind::Button, ActionKind::Axis, ActionKind::Axis2];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    pub fn from_name(n: &str) -> Option<ActionKind> {
        Self::NAMES
            .iter()
            .position(|x| *x == n)
            .map(|i| Self::ALL[i])
    }

    /// The composite parts a binding of this kind may have.
    pub fn parts(self) -> &'static [&'static str] {
        match self {
            ActionKind::Button => &[],
            ActionKind::Axis => &["negative", "positive"],
            ActionKind::Axis2 => &["up", "down", "left", "right"],
        }
    }
}

/// An action as a game defines it (IDL `input.ActionDesc`).
#[derive(Clone, Debug, PartialEq)]
pub struct ActionDesc {
    pub name: String,
    pub kind: ActionKind,
    /// Its context ([`ActionMap::set_contexts`]); empty is
    /// [`DEFAULT_CONTEXT`].
    pub context: String,
    /// What a settings screen and prompts call it.
    pub label: String,
    /// The default bindings, in slot order.
    pub bindings: Vec<Binding>,
    /// Where an analog value presses it (0..1].
    pub threshold: f32,
    /// A dead zone on its combined value (radial for two axes).
    pub deadzone: f32,
    /// How long a press is held before `held` (0: never).
    pub hold_ms: f32,
    /// Ticks after its press that [`ActionMap::consume`] still takes it
    /// (0: only in the tick it went down).
    pub buffer_ticks: u32,
    /// The player cannot rebind it.
    pub locked: bool,
    /// A press turns it on and the next press off (a hold's alternative,
    /// XAG 107); the player may change it ([`ActionMap::set_toggle`]).
    pub toggle: bool,
}

impl Default for ActionDesc {
    fn default() -> Self {
        ActionDesc {
            name: String::new(),
            kind: ActionKind::Button,
            context: DEFAULT_CONTEXT.into(),
            label: String::new(),
            bindings: Vec::new(),
            threshold: 0.5,
            deadzone: 0.0,
            hold_ms: 0.0,
            buffer_ticks: 0,
            locked: false,
            toggle: false,
        }
    }
}

impl ActionDesc {
    pub fn from_json(v: &Value) -> Result<ActionDesc, String> {
        if !v.is_object() {
            return Err("an action is an object such as { name: \"jump\", bindings: [{ control: \"Space\" }] }".into());
        }
        let kind = match v.get("kind") {
            None | Some(Value::Null) => ActionKind::Button,
            Some(k) => k
                .as_str()
                .and_then(ActionKind::from_name)
                .ok_or_else(|| format!("kind is button, axis or axis2, not {k}"))?,
        };
        let bindings = match v.get("bindings") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => a
                .iter()
                .enumerate()
                .map(|(i, b)| Binding::from_json(b).map_err(|e| format!("binding {i}: {e}")))
                .collect::<Result<_, _>>()?,
            Some(_) => return Err("bindings is a list".into()),
        };
        let context = str_of(v, "actionMap")?;
        Ok(ActionDesc {
            name: str_of(v, "name")?,
            kind,
            context: if context.is_empty() {
                DEFAULT_CONTEXT.into()
            } else {
                context
            },
            label: str_of(v, "label")?,
            bindings,
            threshold: f32_of(v, "threshold", 0.5)?,
            deadzone: f32_of(v, "deadzone", 0.0)?,
            hold_ms: f32_of(v, "holdMs", 0.0)?,
            buffer_ticks: match v.get("bufferTicks") {
                None | Some(Value::Null) => 0,
                Some(x) => x
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or("bufferTicks is a whole number of ticks, 0 or more")?,
            },
            locked: bool_of(v, "locked", false)?,
            toggle: bool_of(v, "toggle", false)?,
        })
    }

    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name, "kind": self.kind.name(), "actionMap": self.context,
            "label": self.label, "bindings": self.bindings.iter().map(Binding::to_json).collect::<Vec<_>>(),
            "threshold": self.threshold, "deadzone": self.deadzone, "holdMs": self.hold_ms,
            "bufferTicks": self.buffer_ticks, "locked": self.locked, "toggle": self.toggle,
        })
    }

    /// Whether it is well formed: the reason when it is not.
    pub fn check(&self) -> Result<(), String> {
        if self.name.is_empty() {
            return Err("an action has a name".into());
        }
        if !(self.threshold > 0.0 && self.threshold <= 1.0) {
            return Err(format!("{}: threshold is above 0 and at most 1", self.name));
        }
        if !(0.0..=0.95).contains(&self.deadzone) {
            return Err(format!("{}: deadzone is 0 to 0.95", self.name));
        }
        if !(self.hold_ms >= 0.0 && self.hold_ms.is_finite()) {
            return Err(format!("{}: holdMs is 0 or more", self.name));
        }
        if self.toggle && self.kind != ActionKind::Button {
            return Err(format!("{}: only a button action toggles", self.name));
        }
        for (i, b) in self.bindings.iter().enumerate() {
            b.check(self.kind)
                .map_err(|e| format!("{} binding {i}: {e}", self.name))?;
        }
        Ok(())
    }
}

/// An action's state this tick (IDL `input.ActionState`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActionState {
    /// Held: a binding past the threshold (or its toggle on).
    pub down: bool,
    /// It went down this tick.
    pub pressed: bool,
    /// It went up this tick.
    pub released: bool,
    /// Down for its hold (`holdMs`).
    pub held: bool,
    /// A button's strength (0..1: a trigger's travel), an axis's value, a
    /// two-axis value's length.
    pub value: f32,
    /// A two-axis action's value (x right, y up); (value, 0) for the others.
    pub vector: Vec2,
    /// The device whose binding drove it last.
    pub device: Device,
    /// When in the tick it went down, in seconds from the tick's start
    /// (-dt to dt), from the press events of its controls (0 when none
    /// carried a time, or it did not go down this tick).
    pub pressed_at: f32,
    /// A press [`ActionMap::consume`] would take now.
    pub buffered: bool,
    /// It went up this tick from an aimed touch button whose finger lifted
    /// over a cancel target ([`crate::ZoneKind::Cancel`]): the player
    /// called the skill off, so the game does not fire it.
    pub cancelled: bool,
}

impl ActionState {
    pub fn to_json(&self) -> Value {
        json!({
            "down": self.down, "justPressed": self.pressed, "justReleased": self.released, "held": self.held,
            "value": self.value, "vector": { "x": self.vector.x, "y": self.vector.y },
            "device": self.device.name(), "pressedAt": self.pressed_at, "buffered": self.buffered, "cancelled": self.cancelled,
        })
    }
}

/// A rumble the game asked for (IDL `input.RumbleDesc`): output for the
/// host, never world state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rumble {
    /// The pad, 0 to 7; -1 every connected pad.
    pub pad: i32,
    /// The heavy motor, 0..1.
    pub low: f32,
    /// The light motor, 0..1.
    pub high: f32,
    /// How long, ms; 0 stops the pad's rumble.
    pub ms: f32,
}

/// What a capture's tick needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    /// A button action or a composite's part: 0..1.
    Digital,
    /// An axis action's whole binding.
    Signed,
    /// A two-axis action's whole binding.
    Plane,
}

#[derive(Clone, Debug, PartialEq)]
struct Capture {
    desc: CaptureDesc,
    start: u64,
    /// Axes deflected when it started, which count once they return:
    /// bit `pad * 6 + axis`.
    disarmed: u64,
}

/// One action's state between ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Runtime {
    state: ActionState,
    /// Its bindings were past the threshold last tick.
    raw_down: bool,
    /// The tick its press started.
    since: u64,
    toggled: bool,
    /// After a capture: reads nothing until its bindings read nothing.
    suppressed: bool,
    /// The tick of the last press not yet consumed.
    unconsumed: Option<u64>,
    /// An aimed touch button of it was over a cancel target at the last
    /// sample: its release then is cancelled.
    cancelling: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Action {
    desc: ActionDesc,
    /// The player's bindings, when they differ from the desc's.
    current: Option<Vec<Binding>>,
    /// The player's toggle, when set.
    toggle: Option<bool>,
    rt: Runtime,
}

impl Action {
    fn bindings(&self) -> &[Binding] {
        self.current.as_deref().unwrap_or(&self.desc.bindings)
    }

    fn toggles(&self) -> bool {
        self.toggle.unwrap_or(self.desc.toggle)
    }
}

/// One action as a settings screen lists it (IDL `input.ActionInfo`).
#[derive(Clone, Debug, PartialEq)]
pub struct ActionInfo {
    pub desc: ActionDesc,
    /// Its bindings now (the player's, else the defaults).
    pub bindings: Vec<Binding>,
    pub toggle: bool,
    /// The player changed its bindings.
    pub rebound: bool,
}

impl ActionInfo {
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.desc.name, "kind": self.desc.kind.name(), "actionMap": self.desc.context,
            "label": if self.desc.label.is_empty() { &self.desc.name } else { &self.desc.label },
            "bindings": self.bindings.iter().map(Binding::to_json).collect::<Vec<_>>(),
            "defaults": self.desc.bindings.iter().map(Binding::to_json).collect::<Vec<_>>(),
            "locked": self.desc.locked, "toggle": self.toggle, "rebound": self.rebound,
        })
    }
}

/// An action's state and its bindings, as og-ui's UI actions follow it.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionFeed {
    pub name: String,
    pub state: ActionState,
    pub bindings: Vec<Binding>,
}

/// The player's sensitivity and inversion of an axis action on one
/// device class (IDL `input.SensitivityDesc`): a look action's mouse and
/// stick each have their own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sensitivity {
    /// Multiplies the analog bindings' value (the mouse's movement, the
    /// wheel, a stick, a trigger, a touch stick); keys and buttons read
    /// whole whatever it says.
    pub scale: f32,
    /// x (an axis action's only value) is turned over.
    pub invert_x: bool,
    /// A two-axis action's y is turned over (inverted look).
    pub invert_y: bool,
}

impl Sensitivity {
    pub const DEFAULT: Sensitivity = Sensitivity {
        scale: 1.0,
        invert_x: false,
        invert_y: false,
    };
    /// The least and most [`Sensitivity::scale`].
    pub const MIN_SCALE: f32 = 0.01;
    pub const MAX_SCALE: f32 = 100.0;

    /// A binding's value with this sensitivity: turned over where it
    /// inverts, scaled where the binding is `analog`.
    fn apply(self, v: Vec2, analog: bool) -> Vec2 {
        let k = if analog { self.scale } else { 1.0 };
        Vec2::new(
            if self.invert_x { -v.x } else { v.x } * k,
            if self.invert_y { -v.y } else { v.y } * k,
        )
    }

    fn to_json(self, device: Device) -> Value {
        json!({ "device": device.name(), "scale": self.scale, "invertX": self.invert_x, "invertY": self.invert_y })
    }
}

impl Default for Sensitivity {
    fn default() -> Self {
        Sensitivity::DEFAULT
    }
}

/// The device classes a [`Sensitivity`] is kept for, by index: keyboard
/// and mouse, every pad, touch.
const SENSE_CLASSES: [Device; 3] = [Device::KeyboardMouse, Device::Gamepad, Device::Touch];

fn sense_class(device: Device) -> usize {
    match device.class() {
        Device::Gamepad => 1,
        Device::Touch => 2,
        _ => 0,
    }
}

/// One action's sensitivities, by [`SENSE_CLASSES`].
type Senses = [Sensitivity; 3];

fn senses_json(s: &Senses) -> Value {
    Value::Array(
        SENSE_CLASSES
            .iter()
            .zip(s)
            .filter(|(_, x)| **x != Sensitivity::DEFAULT)
            .map(|(d, x)| x.to_json(*d))
            .collect(),
    )
}

/// An action's sensitivities from [`senses_json`]'s list.
fn senses_of(v: &Value) -> Result<Senses, String> {
    let mut out = [Sensitivity::DEFAULT; 3];
    for e in v.as_array().ok_or("its sensitivities are a list")? {
        let device = Device::from_name(&str_of(e, "device")?)
            .ok_or_else(|| format!("{} is not an input device", e["device"]))?;
        out[sense_class(device)] = Sensitivity {
            scale: f32_of(e, "scale", 1.0)?.clamp(Sensitivity::MIN_SCALE, Sensitivity::MAX_SCALE),
            invert_x: bool_of(e, "invertX", false)?,
            invert_y: bool_of(e, "invertY", false)?,
        };
    }
    Ok(out)
}

/// Gameplay actions, their bindings and state, and the player's
/// settings: see the module docs.
#[derive(Clone, Debug, Default)]
pub struct ActionMap {
    actions: Vec<Action>,
    /// Loaded bindings of actions not defined yet, applied when they are.
    pending: BTreeMap<String, Vec<Binding>>,
    pending_toggles: BTreeMap<String, bool>,
    contexts: Vec<String>,
    deadzones: [PadDeadzone; MAX_GAMEPADS],
    /// The player's sensitivities of axis actions, by action name (kept
    /// for an action not defined yet, as loaded bindings are).
    senses: BTreeMap<String, Senses>,
    device: Device,
    capture: Option<Capture>,
    captured: CaptureState,
    /// The last sampled tick, and the pad axes deflected then (bit
    /// `pad * 6 + axis`): where a capture starts.
    tick: u64,
    deflected: u64,
    /// Session output and settings: never saved.
    rumble: Vec<Rumble>,
    surface: Surface,
    /// The on-screen controls the UI lays out, input sources of actions,
    /// and what each showed at the last sample.
    zones: Vec<ControlZone>,
    zone_states: Vec<(Reading, ZoneState)>,
    /// Previous sampled positions for look pads; world state so a restored
    /// drag produces the same next delta. Empty when no look pad is live.
    look_pointers: Vec<(u32, Vec2)>,
    /// Moves whenever an action's bindings may have changed: a define, a
    /// rebind, a reset, loaded bindings, a restore ([`ActionMap::bindings_rev`]).
    /// Session state: never saved.
    rev: u64,
}

/// An [`ActionMap`] shared between its system, its state block and the API.
pub type SharedActions = Arc<Mutex<ActionMap>>;

/// Locks a shared map (a panic elsewhere does not poison it for good).
pub fn lock(shared: &SharedActions) -> MutexGuard<'_, ActionMap> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

impl ActionMap {
    pub fn new() -> ActionMap {
        ActionMap::default()
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.actions.iter().position(|a| a.desc.name == name)
    }

    fn known(&self, name: &str) -> Result<usize, String> {
        self.find(name).ok_or_else(|| {
            format!("no action '{name}': define it with og.input.defineAction first")
        })
    }

    /// Defines an action, or redefines one (its state stays when its kind
    /// does, and the player's bindings stay while they fit it).
    pub fn define(&mut self, mut desc: ActionDesc) -> Result<(), String> {
        if desc.context.is_empty() {
            desc.context = DEFAULT_CONTEXT.into();
        }
        desc.check()?;
        let kind = desc.kind;
        let fits = |list: &[Binding]| list.iter().all(|b| b.check(kind).is_ok());
        match self.find(&desc.name) {
            Some(i) => {
                let a = &mut self.actions[i];
                if a.desc.kind != kind {
                    a.rt = Runtime::default();
                }
                if a.current.as_deref().is_some_and(|c| !fits(c)) {
                    a.current = None;
                }
                a.desc = desc;
                self.rev += 1;
                if a.current.as_deref() == Some(a.desc.bindings.as_slice()) {
                    a.current = None;
                }
            }
            None => {
                self.rev += 1;
                let current = self
                    .pending
                    .remove(&desc.name)
                    .filter(|c| fits(c) && *c != desc.bindings);
                let toggle = self
                    .pending_toggles
                    .remove(&desc.name)
                    .filter(|_| kind == ActionKind::Button);
                self.actions.push(Action {
                    desc,
                    current,
                    toggle,
                    rt: Runtime::default(),
                });
            }
        }
        Ok(())
    }

    /// A count that moves whenever an action's bindings may have changed
    /// (a define, a rebind, a reset, loaded bindings, a restore): what
    /// shows an action's glyph asks for it again when it moves.
    pub fn bindings_rev(&self) -> u64 {
        self.rev
    }

    /// Defines the UI's built-in actions ([`ui_actions`]) that are not
    /// defined yet.
    pub fn define_ui(&mut self) {
        for d in ui_actions() {
            if self.find(&d.name).is_none() {
                self.define(d)
                    .expect("the built-in UI actions are well formed");
            }
        }
    }

    /// Every action, in definition order.
    pub fn infos(&self) -> Vec<ActionInfo> {
        self.actions
            .iter()
            .map(|a| ActionInfo {
                desc: a.desc.clone(),
                bindings: a.bindings().to_vec(),
                toggle: a.toggles(),
                rebound: a.current.is_some(),
            })
            .collect()
    }

    /// An action's state this tick (`None`: no such action).
    pub fn state(&self, name: &str) -> Option<ActionState> {
        self.find(name).map(|i| self.actions[i].rt.state)
    }

    /// Takes the action's buffered press: true once for a press, in the
    /// tick it went down or the `bufferTicks` after; false for an unknown
    /// action, one with no press waiting, or a press already taken.
    pub fn consume(&mut self, name: &str) -> bool {
        let Some(i) = self.find(name) else {
            return false;
        };
        let rt = &mut self.actions[i].rt;
        let taken = rt.state.buffered;
        rt.unconsumed = None;
        rt.state.buffered = false;
        taken
    }

    /// An action's bindings now.
    pub fn bindings(&self, name: &str) -> Option<&[Binding]> {
        self.find(name).map(|i| self.actions[i].bindings())
    }

    /// Every action's state and bindings (what og-ui's actions follow).
    pub fn feed(&self) -> Vec<ActionFeed> {
        self.actions
            .iter()
            .map(|a| ActionFeed {
                name: a.desc.name.clone(),
                state: a.rt.state,
                bindings: a.bindings().to_vec(),
            })
            .collect()
    }

    /// The contexts whose actions are live, first the one whose bindings
    /// win a control another holds; empty is every context, none winning.
    pub fn set_contexts(&mut self, contexts: Vec<String>) {
        self.contexts = contexts;
    }

    pub fn contexts(&self) -> &[String] {
        &self.contexts
    }

    /// Whether a live context ahead of the UI's binds `control` (a binding's
    /// control name: `ArrowLeft`, `Space`, `pad.up`, `pad.leftXY`): the UI's
    /// own handling of it (focus moves, presses on the focused control)
    /// leaves it to that context, as the UI's actions already do. Empty
    /// contexts claim nothing.
    pub fn claims(&self, control: &str) -> bool {
        let Some(c) = Control::parse(control) else {
            return false;
        };
        let ui = self
            .contexts
            .iter()
            .position(|x| x == UI_CONTEXT)
            .unwrap_or(self.contexts.len());
        self.live_claims()
            .iter()
            .any(|(cc, r)| *r < ui && overlaps(*cc, c))
    }

    /// A pad's dead zones (`None`: every pad).
    pub fn set_deadzone(&mut self, pad: Option<usize>, dz: PadDeadzone) -> Result<(), String> {
        if !(0.0..=0.95).contains(&dz.stick) || !(0.0..=0.95).contains(&dz.trigger) {
            return Err("a dead zone is 0 to 0.95".into());
        }
        match pad {
            Some(p) if p >= MAX_GAMEPADS => Err(format!("pad {p}: pads are 0 to 7")),
            Some(p) => {
                self.deadzones[p] = dz;
                Ok(())
            }
            None => {
                self.deadzones = [dz; MAX_GAMEPADS];
                Ok(())
            }
        }
    }

    pub fn deadzone(&self, pad: usize) -> PadDeadzone {
        self.deadzones.get(pad).copied().unwrap_or_default()
    }

    /// The device the player used last.
    pub fn device(&self) -> Device {
        self.device
    }

    /// The on-screen controls the UI laid out: each feeds its action, from
    /// the next sample, as one more binding would. Session state, as the
    /// surface is: never saved, kept by a restore.
    pub fn set_zones(&mut self, zones: Vec<ControlZone>) {
        if self.zones != zones {
            self.zones = zones;
            self.zone_states.clear();
        }
    }

    /// What each on-screen control showed at the last sample, in the
    /// order [`ActionMap::set_zones`] gave them: the knob, the press and
    /// the pointer holding it, for the UI to draw. Empty until a sample
    /// after the zones changed.
    pub fn zone_states(&self) -> impl ExactSizeIterator<Item = &ZoneState> {
        self.zone_states.iter().map(|(_, s)| s)
    }

    /// The play surface: whether its pointer is a finger.
    pub fn set_surface(&mut self, surface: Surface) {
        // A touch screen's player starts on their finger: before any input
        // (a title's "Tap to start"), until a key, a pad or a mouse is used.
        if surface.coarse && !self.surface.coarse && self.device == Device::KeyboardMouse {
            self.device = Device::Touch;
        }
        self.surface = surface;
    }

    /// The player's toggle for a button action (`None`: its desc's).
    pub fn set_toggle(&mut self, name: &str, on: Option<bool>) -> Result<(), String> {
        let i = self.known(name)?;
        if self.actions[i].desc.kind != ActionKind::Button {
            return Err(format!("{name}: only a button action toggles"));
        }
        self.actions[i].toggle = on;
        Ok(())
    }

    /// The player's sensitivity and inversion of an axis action on a
    /// device's class (any pad family is every pad's).
    pub fn set_sensitivity(
        &mut self,
        name: &str,
        device: Device,
        sense: Sensitivity,
    ) -> Result<(), String> {
        let i = self.known(name)?;
        if self.actions[i].desc.kind == ActionKind::Button {
            return Err(format!(
                "{name} is a button action: sensitivity is an axis action's (axis, axis2)"
            ));
        }
        if !sense.scale.is_finite() || sense.scale <= 0.0 {
            return Err(format!(
                "scale {}: a sensitivity is a number above 0 (1 as bound)",
                sense.scale
            ));
        }
        let sense = Sensitivity {
            scale: sense
                .scale
                .clamp(Sensitivity::MIN_SCALE, Sensitivity::MAX_SCALE),
            ..sense
        };
        let entry = self
            .senses
            .entry(name.to_string())
            .or_insert([Sensitivity::DEFAULT; 3]);
        entry[sense_class(device)] = sense;
        if entry.iter().all(|x| *x == Sensitivity::DEFAULT) {
            self.senses.remove(name);
        }
        Ok(())
    }

    /// An action's sensitivity on a device's class (the default for an
    /// action the player never set).
    pub fn sensitivity(&self, name: &str, device: Device) -> Sensitivity {
        self.senses
            .get(name)
            .map_or(Sensitivity::DEFAULT, |s| s[sense_class(device)])
    }

    /// Takes the player's settings from `from` (each action's bindings and
    /// toggle, by name; bindings kept for actions not defined yet; the
    /// pads' dead zones), keeping everything else: what a loaded save keeps
    /// of the session.
    pub fn keep_player(&mut self, from: &ActionMap) {
        for a in &mut self.actions {
            match from.actions.iter().find(|b| b.desc.name == a.desc.name) {
                Some(b) => {
                    let kind = a.desc.kind;
                    a.current = b
                        .current
                        .clone()
                        .filter(|c| c.iter().all(|x| x.check(kind).is_ok()));
                    a.toggle = b.toggle.filter(|_| kind == ActionKind::Button);
                }
                None => {
                    a.current = from.pending.get(&a.desc.name).cloned();
                    a.toggle = from.pending_toggles.get(&a.desc.name).copied();
                }
            }
        }
        self.pending = from.pending.clone();
        self.pending_toggles = from.pending_toggles.clone();
        for b in &from.actions {
            if self.find(&b.desc.name).is_none() {
                if let Some(c) = &b.current {
                    self.pending.insert(b.desc.name.clone(), c.clone());
                }
                if let Some(t) = b.toggle {
                    self.pending_toggles.insert(b.desc.name.clone(), t);
                }
            }
        }
        self.deadzones = from.deadzones;
        self.senses = from.senses.clone();
        self.rev = self.rev.max(from.rev) + 1;
    }

    /// Queues a rumble for the host.
    pub fn rumble(&mut self, r: Rumble) -> Result<(), String> {
        if !(-1..MAX_GAMEPADS as i32).contains(&r.pad) {
            return Err(format!(
                "pad {}: pads are 0 to 7, or -1 for every pad",
                r.pad
            ));
        }
        if ![r.low, r.high, r.ms].iter().all(|v| v.is_finite()) || r.ms < 0.0 {
            return Err("low, high and ms are finite, ms 0 or more".into());
        }
        self.rumble.push(Rumble {
            low: r.low.clamp(0.0, 1.0),
            high: r.high.clamp(0.0, 1.0),
            ..r
        });
        Ok(())
    }

    /// The rumbles asked for since the last call.
    pub fn take_rumble(&mut self) -> Vec<Rumble> {
        std::mem::take(&mut self.rumble)
    }

    // ── sampling ────────────────────────────────────────────────────────

    /// Reads this tick's actions from the tick's input. `tick` and `dt`
    /// are og.Time's (holds and a capture's timeout count ticks).
    pub fn sample(
        &mut self,
        input: &Input,
        pointers: &Pointers,
        pads: &Gamepad,
        presses: &[(Control, f32)],
        tick: u64,
        dt: f32,
    ) {
        let deadzones = self.deadzones;
        let reader = Reader {
            input,
            pointers,
            pads,
            deadzones: &deadzones,
            surface: self.surface,
        };
        self.track_device(&reader);
        self.tick = tick;
        self.deflected = 0;
        for pad in 0..MAX_GAMEPADS as u32 {
            for (k, ax) in GamepadAxis::ALL.iter().enumerate() {
                if pads.axis(*ax, pad).abs() >= 0.25 {
                    self.deflected |= 1 << (pad as usize * 6 + k);
                }
            }
        }
        let capturing = self.capture.is_some();
        if capturing {
            self.capture_step(&reader, tick, dt);
        }
        let claims = self.live_claims();
        let contexts = self.contexts.clone();
        self.zone_states.clear();
        for z in &self.zones {
            let (mut r, mut state) = reader.read_zone(z);
            if z.kind == ZoneKind::Look
                && let Some(id) = state.pointer
            {
                let previous = if pointers.is_pressed(id) {
                    pointers.start(id)
                } else {
                    self.look_pointers
                        .iter()
                        .find(|p| p.0 == id)
                        .map_or(pointers.position(id), |p| p.1)
                };
                let delta = pointers.position(id) - previous;
                r.value = Vec2::new(delta.x, -delta.y);
                state.value = r.value;
            }
            self.zone_states.push((r, state));
        }
        // A drag that starts on a button, a stick or a d-pad is theirs: a
        // look pad under them (a camera drag over the right half) reads
        // nothing of it.
        for k in 0..self.zones.len() {
            let Some(id) = self.zone_states[k].1.pointer else {
                continue;
            };
            let start = pointers.start(id);
            if self.zones[k].kind == ZoneKind::Look
                && self.zones.iter().any(|o| {
                    matches!(o.kind, ZoneKind::Button | ZoneKind::Stick | ZoneKind::Pad)
                        && o.contains(start)
                })
            {
                self.zone_states[k] = (Reading::default(), ZoneState::default());
            }
        }
        // An aimed button's finger over a cancel target: the button shows
        // it, its aim reads nothing, and every cancel target shows while
        // any aimed button is held.
        let aiming = self.zones.iter().zip(&self.zone_states).any(|(z, (_, s))| {
            z.kind == ZoneKind::Button
                && !z.aim.is_empty()
                && (s.pointer.is_some() || z.input.is_some())
        });
        for k in 0..self.zones.len() {
            let z = &self.zones[k];
            let Some(id) = self.zone_states[k].1.pointer else {
                continue;
            };
            if z.kind != ZoneKind::Button || z.aim.is_empty() {
                continue;
            }
            let at = pointers.position(id);
            let over = self
                .zones
                .iter()
                .position(|c| c.kind == ZoneKind::Cancel && c.contains(at));
            if let Some(c) = over {
                self.zone_states[c].1.cancel = true;
                let s = &mut self.zone_states[k].1;
                s.cancel = true;
                s.aim = Vec2::ZERO;
            }
        }
        for (z, (_, s)) in self.zones.iter().zip(&mut self.zone_states) {
            s.aiming = aiming && z.kind == ZoneKind::Cancel;
        }
        self.look_pointers.clear();
        if self.zones.iter().any(|z| z.kind == ZoneKind::Look) {
            self.look_pointers.extend(
                (0..MAX_POINTERS as u32)
                    .filter(|&id| pointers.down(id))
                    .map(|id| (id, pointers.position(id))),
            );
        }
        let zones = &self.zones;
        let zone_states = &self.zone_states;
        let senses = &self.senses;
        for a in &mut self.actions {
            let sense = senses.get(&a.desc.name);
            let rank = if contexts.is_empty() {
                Some(usize::MAX)
            } else {
                contexts
                    .iter()
                    .position(|c| *c == a.desc.context)
                    .or((a.desc.context == UI_CONTEXT).then_some(contexts.len()))
            };
            let muted = |c: Control| {
                rank.is_some_and(|r| claims.iter().any(|(cc, ci)| *ci < r && overlaps(*cc, c)))
            };
            // The binding that reads most this tick.
            let mut best = Reading::default();
            let mut best_len = 0.0f32;
            let mut any_pressed = false;
            let mut cancelling = false;
            if rank.is_some() && !capturing {
                for (z, (r, st)) in zones.iter().zip(zone_states) {
                    // An aimed button's drag feeds its aim action, a stick's way.
                    if z.aim == a.desc.name && (st.pointer.is_some() || z.input.is_some()) {
                        let len = st.aim.length();
                        if a.desc.kind == ActionKind::Axis2 && len > best_len {
                            best_len = len;
                            best = Reading {
                                value: st.aim,
                                device: r.device,
                                ..Reading::default()
                            };
                        }
                        continue;
                    }
                    if z.action != a.desc.name {
                        continue;
                    }
                    cancelling |= st.cancel;
                    let mut r = *r;
                    if a.desc.kind == ActionKind::Axis && z.kind == ZoneKind::Button {
                        r.value.x = r.value.length();
                    }
                    if let (Some(s), Some(d)) = (sense, r.device)
                        && a.desc.kind != ActionKind::Button
                        && z.kind == ZoneKind::Look
                    {
                        r.value = s[sense_class(d)].apply(r.value, true);
                    }
                    any_pressed |= r.pressed;
                    let len = match a.desc.kind {
                        ActionKind::Axis2 => r.value.length(),
                        ActionKind::Button => r.value.length(),
                        ActionKind::Axis => r.value.x.abs(),
                    };
                    if len > best_len {
                        best_len = len;
                        best = r;
                    }
                }
                for b in a.bindings() {
                    if b.is_empty() {
                        continue;
                    }
                    let mut r = b.read(a.desc.kind, &reader, &muted);
                    if let (Some(s), Some(d)) = (sense, r.device)
                        && a.desc.kind != ActionKind::Button
                    {
                        r.value = s[sense_class(d)].apply(r.value, b.is_analog());
                    }
                    any_pressed |= r.pressed;
                    let len = match a.desc.kind {
                        ActionKind::Axis2 => r.value.length(),
                        _ => r.value.x.abs(),
                    };
                    if len > best_len
                        || best.device.is_none() && r.device.is_some() && len >= best_len
                    {
                        best_len = len;
                        best = r;
                    }
                }
            }
            // The earliest press of one of its controls this tick, in ticks.
            let press_at = a
                .bindings()
                .iter()
                .flat_map(|b| b.controls())
                .filter_map(|(_, c)| presses.iter().find(|p| p.0 == c).map(|p| p.1))
                .fold(None, |m: Option<f32>, t| Some(m.map_or(t, |m| m.min(t))))
                .unwrap_or(0.0);
            let rt = &mut a.rt;
            if rt.suppressed {
                if best_len == 0.0 && !any_pressed {
                    rt.suppressed = false;
                }
                best = Reading::default();
                best_len = 0.0;
                any_pressed = false;
            }
            let (value, vector) = match a.desc.kind {
                ActionKind::Button => (best_len, Vec2::new(best_len, 0.0)),
                ActionKind::Axis => {
                    let v = deadzone(best.value.x, a.desc.deadzone);
                    (v, Vec2::new(v, 0.0))
                }
                ActionKind::Axis2 => {
                    let v = if a.desc.deadzone > 0.0 {
                        deadzone2(best.value, a.desc.deadzone)
                    } else {
                        best.value
                    };
                    (v.length(), v)
                }
            };
            let magnitude = value.abs();
            let threshold = a.desc.threshold;
            let on = if rt.raw_down {
                magnitude >= threshold * 0.75 && magnitude > 0.0
            } else {
                magnitude >= threshold
            };
            // A press and a release between two ticks: both edges.
            let tap = any_pressed && !on;
            let pressed = (!rt.raw_down && on) || tap;
            let released = (rt.raw_down && !on) || tap;
            rt.raw_down = on;
            let cancelled = released && rt.cancelling;
            rt.cancelling = cancelling;
            let mut s = ActionState {
                value,
                vector,
                device: best.device.unwrap_or(rt.state.device),
                cancelled,
                ..ActionState::default()
            };
            if a.toggle.unwrap_or(a.desc.toggle) {
                if pressed {
                    rt.toggled = !rt.toggled;
                    s.pressed = rt.toggled;
                    s.released = !rt.toggled;
                }
                s.down = rt.toggled;
                s.value = f32::from(u8::from(rt.toggled));
                s.vector = Vec2::new(s.value, 0.0);
            } else {
                s.down = on;
                s.pressed = pressed;
                s.released = released;
            }
            if s.pressed {
                rt.since = tick;
                rt.unconsumed = Some(tick);
                s.pressed_at = press_at * dt;
            }
            s.buffered = rt
                .unconsumed
                .is_some_and(|t| tick <= t + u64::from(a.desc.buffer_ticks));
            if a.desc.hold_ms > 0.0 && s.down && dt > 0.0 {
                let need = ((a.desc.hold_ms / 1000.0) / dt).ceil() as u64;
                s.held = tick.saturating_sub(rt.since) >= need;
            }
            rt.state = s;
        }
        if capturing && self.capture.is_none() {
            // The capture ended: what the player pressed for it moves no
            // action until it is let go.
            for a in &mut self.actions {
                a.rt.suppressed = true;
            }
        }
    }

    /// Each control the live contexts bind, with the rank of the first
    /// context that binds it (empty when every context is live).
    fn live_claims(&self) -> Vec<(Control, usize)> {
        let mut out: Vec<(Control, usize)> = Vec::new();
        for (rank, ctx) in self.contexts.iter().enumerate() {
            for a in self.actions.iter().filter(|a| a.desc.context == *ctx) {
                for b in a.bindings() {
                    for (_, c) in b.controls() {
                        if !out.iter().any(|(x, _)| *x == c) {
                            out.push((c, rank));
                        }
                    }
                }
            }
        }
        out
    }

    fn track_device(&mut self, r: &Reader) {
        for pad in 0..MAX_GAMEPADS as u32 {
            if !r.pads.is_connected(pad) {
                continue;
            }
            let moved = GamepadAxis::ALL
                .iter()
                .any(|a| r.pads.axis(*a, pad).abs() > 0.5);
            if r.pads.masks(pad).1 != 0 || moved {
                self.device = r.pads.device(pad).unwrap_or(Device::Xbox);
                return;
            }
        }
        let p = r.pointers;
        let touch_mask = if r.surface.coarse { !0 } else { !1 };
        if p.pressed & touch_mask != 0 {
            self.device = Device::Touch;
            return;
        }
        let keys = (0..4).any(|w| r.input.word(KeySet::Pressed, w) != 0);
        let mouse = !r.surface.coarse
            && (r.input.buttons_pressed != 0
                || r.input.wheel != Vec2::ZERO
                || p.movement != Vec2::ZERO);
        if keys || mouse {
            self.device = Device::KeyboardMouse;
        }
    }

    // ── rebinding ───────────────────────────────────────────────────────

    /// The other bindings (of actions in the same context, or other slots
    /// of this one) that share a control with `binding` in `slot` of
    /// `action`.
    pub fn conflicts(&self, action: &str, slot: u32, binding: &Binding) -> Vec<Conflict> {
        let Some(i) = self.find(action) else {
            return Vec::new();
        };
        let context = &self.actions[i].desc.context;
        let mine = binding.controls();
        let mut out = Vec::new();
        for (j, other) in self.actions.iter().enumerate() {
            if other.desc.context != *context {
                continue;
            }
            for (s, b) in other.bindings().iter().enumerate() {
                if j == i && s as u32 == slot {
                    continue;
                }
                let theirs = b.controls();
                if let Some((_, c)) = mine
                    .iter()
                    .find(|(_, c)| theirs.iter().any(|(_, t)| overlaps(*c, *t)))
                {
                    out.push(Conflict {
                        action: other.desc.name.clone(),
                        slot: s as u32,
                        control: c.name(),
                        context: context.clone(),
                    });
                }
            }
        }
        out
    }

    /// The binding `slot` of `action` becomes with `binding` (or, for a
    /// part, with the part's control), checked against the action's kind.
    fn rebound(
        &self,
        i: usize,
        slot: u32,
        part: &str,
        binding: &Binding,
    ) -> Result<Binding, String> {
        let a = &self.actions[i];
        let list = a.bindings();
        if slot as usize > list.len() {
            return Err(format!(
                "{}: slot {slot} is past its {} bindings (one past the last adds one)",
                a.desc.name,
                list.len()
            ));
        }
        let out = if part.is_empty() {
            binding.clone()
        } else {
            if !a.desc.kind.parts().contains(&part) {
                return Err(format!(
                    "{}: a {} action has no part '{part}'{}",
                    a.desc.name,
                    a.desc.kind.name(),
                    match a.desc.kind {
                        ActionKind::Button => String::new(),
                        k => format!(" (its parts: {})", k.parts().join(", ")),
                    }
                ));
            }
            let mut b = list.get(slot as usize).cloned().unwrap_or_default();
            b.control.clear();
            *b.part_mut(part).expect("a part") = binding.control.clone();
            b
        };
        out.check(a.desc.kind)
            .map_err(|e| format!("{}: {e}", a.desc.name))?;
        Ok(out)
    }

    /// Rebinds a slot of an action: the player's binding, kept until reset
    /// and written by [`ActionMap::save_bindings`].
    pub fn rebind(&mut self, desc: &RebindDesc) -> Result<RebindAnswer, String> {
        let i = self.known(&desc.action)?;
        if self.actions[i].desc.locked {
            return Err(format!(
                "{} is locked: the player cannot rebind it",
                desc.action
            ));
        }
        let new = self.rebound(i, desc.slot, &desc.part, &desc.binding)?;
        let conflicts = self.conflicts(&desc.action, desc.slot, &new);
        if !conflicts.is_empty() && desc.policy == ConflictPolicy::Refuse {
            return Ok(RebindAnswer {
                applied: false,
                conflicts,
            });
        }
        let old = self.actions[i]
            .bindings()
            .get(desc.slot as usize)
            .cloned()
            .unwrap_or_default();
        // What the other actions get in a swap: what this slot (or part) had.
        let given = if desc.part.is_empty() {
            old.control.clone()
        } else {
            old.part(&desc.part).unwrap_or_default().to_string()
        };
        let mut changes: Vec<(usize, usize, Binding)> = Vec::new();
        if matches!(desc.policy, ConflictPolicy::Swap | ConflictPolicy::Replace) {
            for c in &conflicts {
                let j = self.find(&c.action).expect("a conflict names an action");
                if j != i && self.actions[j].desc.locked {
                    return Err(format!(
                        "{} is locked: its {} cannot move (refuse or allow instead)",
                        c.action, c.control
                    ));
                }
                let shared = Control::parse(&c.control).expect("a conflict names a control");
                let mut b = changes
                    .iter()
                    .find(|(x, s, _)| *x == j && *s == c.slot as usize)
                    .map(|(_, _, b)| b.clone())
                    .unwrap_or_else(|| self.actions[j].bindings()[c.slot as usize].clone());
                let to = if desc.policy == ConflictPolicy::Swap {
                    given.clone()
                } else {
                    String::new()
                };
                let kind = self.actions[j].desc.kind;
                for name in ["", "negative", "positive", "up", "down", "left", "right"] {
                    let now = if name.is_empty() {
                        b.control.as_str()
                    } else {
                        b.part(name).expect("a part")
                    };
                    if !Control::parse(now).is_some_and(|f| overlaps(f, shared)) {
                        continue;
                    }
                    let mut trial = b.clone();
                    set_field(&mut trial, name, &to);
                    if trial.check(kind).is_err() {
                        // What this slot had does not fit there: unbind it instead.
                        set_field(&mut trial, name, "");
                    }
                    b = trial;
                }
                match changes
                    .iter_mut()
                    .find(|(x, s, _)| *x == j && *s == c.slot as usize)
                {
                    Some(entry) => entry.2 = b,
                    None => changes.push((j, c.slot as usize, b)),
                }
            }
        }
        changes.push((i, desc.slot as usize, new));
        for (j, slot, b) in changes {
            let a = &mut self.actions[j];
            let mut list = a.bindings().to_vec();
            if slot == list.len() {
                list.push(b);
            } else {
                list[slot] = b;
            }
            a.current = (list != a.desc.bindings).then_some(list);
        }
        self.rev += 1;
        Ok(RebindAnswer {
            applied: true,
            conflicts,
        })
    }

    /// Back to the defaults: one action's bindings and toggle, or every
    /// action's.
    pub fn reset(&mut self, action: Option<&str>) -> Result<(), String> {
        self.rev += 1;
        match action {
            Some(name) => {
                let i = self.known(name)?;
                self.actions[i].current = None;
                self.actions[i].toggle = None;
                self.senses.remove(name);
            }
            None => {
                for a in &mut self.actions {
                    a.current = None;
                    a.toggle = None;
                }
                self.pending.clear();
                self.pending_toggles.clear();
                self.deadzones = [PadDeadzone::DEFAULT; MAX_GAMEPADS];
                self.senses.clear();
            }
        }
        Ok(())
    }

    /// The player's settings as data to keep (og.platform's settings, a
    /// save): every rebound action's bindings, the toggles they set and
    /// the dead zones that differ from the defaults.
    pub fn save_bindings(&self) -> Value {
        let mut bindings = Map::new();
        let mut toggles = Map::new();
        for a in &self.actions {
            if let Some(c) = &a.current {
                bindings.insert(
                    a.desc.name.clone(),
                    Value::Array(c.iter().map(Binding::to_json).collect()),
                );
            }
            if let Some(t) = a.toggle {
                toggles.insert(a.desc.name.clone(), json!(t));
            }
        }
        // Loaded for actions not defined (yet) in this run: kept as they were.
        for (name, c) in &self.pending {
            bindings
                .entry(name.clone())
                .or_insert_with(|| Value::Array(c.iter().map(Binding::to_json).collect()));
        }
        for (name, t) in &self.pending_toggles {
            toggles.entry(name.clone()).or_insert(json!(t));
        }
        let deadzones: Vec<Value> = self
            .deadzones
            .iter()
            .enumerate()
            .filter(|(_, d)| **d != PadDeadzone::DEFAULT)
            .map(|(p, d)| json!({ "pad": p, "stick": d.stick, "trigger": d.trigger }))
            .collect();
        let mut out = json!({ "bindings": bindings, "toggles": toggles, "deadzones": deadzones });
        if !self.senses.is_empty() {
            out["sensitivity"] = self
                .senses
                .iter()
                .map(|(k, v)| (k.clone(), senses_json(v)))
                .collect::<Map<_, _>>()
                .into();
        }
        out
    }

    /// Takes what [`ActionMap::save_bindings`] wrote, in place of the
    /// player's settings now. Answers a warning for each entry it could
    /// not take (and leaves that action at its defaults); bindings of an
    /// action not defined yet are kept until it is.
    pub fn load_bindings(&mut self, v: &Value) -> Result<Vec<String>, String> {
        if !v["bindings"].is_object()
            || !v["toggles"].is_object()
            || !v["deadzones"].is_array()
            || v.as_object().is_none_or(|o| {
                o.keys().any(|k| {
                    !["bindings", "toggles", "deadzones", "sensitivity"].contains(&k.as_str())
                })
            })
        {
            return Err("bindings must contain bindings and toggles objects and a deadzones array, with optional sensitivity and no other fields".into());
        }
        let mut warnings = Vec::new();
        self.rev += 1;
        for a in &mut self.actions {
            a.current = None;
            a.toggle = None;
        }
        self.pending.clear();
        self.pending_toggles.clear();
        self.deadzones = [PadDeadzone::DEFAULT; MAX_GAMEPADS];
        self.senses.clear();
        for (name, list) in v["sensitivity"].as_object().into_iter().flatten() {
            match senses_of(list) {
                Ok(_)
                    if self
                        .find(name)
                        .is_some_and(|i| self.actions[i].desc.kind == ActionKind::Button) =>
                {
                    warnings.push(format!("{name}: only an axis action has a sensitivity"))
                }
                Ok(senses) => {
                    self.senses.insert(name.clone(), senses);
                }
                Err(e) => warnings.push(format!("{name}: {e}")),
            }
        }
        for (name, list) in v["bindings"].as_object().into_iter().flatten() {
            let parsed: Result<Vec<Binding>, String> = list
                .as_array()
                .ok_or_else(|| "its bindings are a list".to_string())
                .and_then(|l| l.iter().map(Binding::from_json).collect());
            let parsed = match parsed {
                Ok(p) => p,
                Err(e) => {
                    warnings.push(format!("{name}: {e}"));
                    continue;
                }
            };
            match self.find(name) {
                Some(i) => {
                    let a = &mut self.actions[i];
                    match parsed.iter().try_for_each(|b| b.check(a.desc.kind)) {
                        Ok(()) if a.desc.locked => warnings
                            .push(format!("{name} is locked: its saved bindings are not used")),
                        Ok(()) => a.current = (parsed != a.desc.bindings).then_some(parsed),
                        Err(e) => warnings.push(format!("{name}: {e}")),
                    }
                }
                None => {
                    self.pending.insert(name.clone(), parsed);
                }
            }
        }
        for (name, t) in v["toggles"].as_object().into_iter().flatten() {
            let Some(t) = t.as_bool() else {
                warnings.push(format!("{name}: its toggle is true or false"));
                continue;
            };
            match self.find(name) {
                Some(i) if self.actions[i].desc.kind == ActionKind::Button => {
                    self.actions[i].toggle = Some(t)
                }
                Some(_) => warnings.push(format!("{name}: only a button action toggles")),
                None => {
                    self.pending_toggles.insert(name.clone(), t);
                }
            }
        }
        for d in v["deadzones"].as_array().into_iter().flatten() {
            let pad = d["pad"].as_u64().unwrap_or(u64::MAX) as usize;
            let dz = PadDeadzone {
                stick: d["stick"].as_f64().unwrap_or(-1.0) as f32,
                trigger: d["trigger"].as_f64().unwrap_or(-1.0) as f32,
            };
            if let Err(e) = self.set_deadzone(Some(pad), dz) {
                warnings.push(format!("dead zone: {e}"));
            }
        }
        Ok(warnings)
    }

    // ── capture ─────────────────────────────────────────────────────────

    /// Starts capturing the player's next input for a slot of an action
    /// (a controls screen's "press a key"): from the next tick every
    /// action reads nothing until it ends ([`ActionMap::capture`]).
    pub fn start_capture(&mut self, desc: CaptureDesc) -> Result<(), String> {
        let i = self.known(&desc.action)?;
        let a = &self.actions[i];
        if a.desc.locked {
            return Err(format!(
                "{} is locked: the player cannot rebind it",
                desc.action
            ));
        }
        // The same checks a rebinding of this slot and part makes.
        self.rebound(i, desc.slot, &desc.part, &Binding::default())?;
        for c in &desc.cancel {
            Control::parse(c)
                .ok_or_else(|| format!("cancel: '{c}' names no control: {NO_CONTROL}"))?;
        }
        let disarmed = self.deflected;
        let tick = self.tick;
        self.captured = CaptureState {
            active: true,
            action: desc.action.clone(),
            slot: desc.slot,
            part: desc.part.clone(),
            ..CaptureState::default()
        };
        self.capture = Some(Capture {
            desc,
            start: tick,
            disarmed,
        });
        Ok(())
    }

    /// Where the capture is: waiting, done with the control it took and
    /// the conflicts applying it would meet, or cancelled.
    pub fn capture(&self) -> &CaptureState {
        &self.captured
    }

    /// Stops a capture without taking anything.
    pub fn cancel_capture(&mut self) {
        if self.capture.take().is_some() {
            self.captured.active = false;
            self.captured.cancelled = true;
            for a in &mut self.actions {
                a.rt.suppressed = true;
            }
        }
    }

    /// Applies what a capture took ([`ActionMap::rebind`] with its slot,
    /// part and binding). Refused when no capture is done.
    pub fn apply_capture(&mut self, policy: ConflictPolicy) -> Result<RebindAnswer, String> {
        if !self.captured.done {
            return Err("no capture took a control: start one with og.input.startCapture and wait for capture().done".into());
        }
        let c = self.captured.clone();
        let answer = self.rebind(&RebindDesc {
            action: c.action,
            slot: c.slot,
            part: String::new(),
            binding: c.binding,
            policy,
        })?;
        if answer.applied {
            self.captured.done = false;
        } else {
            self.captured.conflicts = answer.conflicts.clone();
        }
        Ok(answer)
    }

    fn capture_step(&mut self, r: &Reader, tick: u64, dt: f32) {
        let Some(cap) = self.capture.as_mut() else {
            return;
        };
        // Axes that were deflected at the start count once they return.
        for pad in 0..MAX_GAMEPADS as u32 {
            for (k, ax) in GamepadAxis::ALL.iter().enumerate() {
                if r.pads.axis(*ax, pad).abs() < 0.25 {
                    cap.disarmed &= !(1 << (pad as usize * 6 + k));
                }
            }
        }
        let desc = cap.desc.clone();
        let disarmed = cap.disarmed;
        let cancel: Vec<Control> = if desc.cancel.is_empty() {
            vec![
                Control::parse("Escape").expect("a key"),
                Control::parse("pad.back").expect("a button"),
            ]
        } else {
            desc.cancel
                .iter()
                .filter_map(|c| Control::parse(c))
                .collect()
        };
        let o = ReadOptions::default();
        let timed_out = desc.timeout_ms > 0.0
            && dt > 0.0
            && tick.saturating_sub(cap.start) >= ((desc.timeout_ms / 1000.0) / dt).ceil() as u64;
        if timed_out || cancel.iter().any(|c| r.read(*c, &o).pressed) {
            self.capture = None;
            self.captured.active = false;
            self.captured.cancelled = true;
            return;
        }
        let Some(i) = self.find(&desc.action) else {
            self.capture = None;
            self.captured.active = false;
            self.captured.cancelled = true;
            return;
        };
        let kind = self.actions[i].desc.kind;
        let need = match (kind, desc.part.is_empty()) {
            (_, false) | (ActionKind::Button, true) => Need::Digital,
            (ActionKind::Axis, true) => Need::Signed,
            (ActionKind::Axis2, true) => Need::Plane,
        };
        let keys = desc.accept != CaptureAccept::Gamepad;
        let pads = desc.accept != CaptureAccept::KeyboardMouse;
        let mut found: Option<Control> = None;
        if keys && need != Need::Plane {
            found = (0..crate::KEY_CODES.len())
                .find(|k| r.input.contains(KeySet::Pressed, *k))
                .map(|k| Control::Key(k as u16))
                .or_else(|| {
                    [
                        crate::PointerButton::Left,
                        crate::PointerButton::Middle,
                        crate::PointerButton::Right,
                    ]
                    .into_iter()
                    .find(|b| r.input.buttons_pressed & b.bit() != 0)
                    .map(Control::Mouse)
                })
                .or_else(|| {
                    let w = r.input.wheel;
                    let half = |v: f32| {
                        if v < 0.0 {
                            Half::Positive
                        } else {
                            Half::Negative
                        }
                    };
                    if w.y != 0.0 {
                        Some(Control::Axis(
                            Axis::WheelY,
                            if need == Need::Signed {
                                Half::Full
                            } else {
                                half(w.y)
                            },
                        ))
                    } else if w.x != 0.0 {
                        Some(Control::Axis(
                            Axis::WheelX,
                            if need == Need::Signed {
                                Half::Full
                            } else {
                                half(-w.x)
                            },
                        ))
                    } else {
                        None
                    }
                });
        }
        if found.is_none() && pads {
            'pads: for pad in 0..MAX_GAMEPADS as u32 {
                if !r.pads.is_connected(pad) {
                    continue;
                }
                let pressed = r.pads.masks(pad).1;
                for (b, _) in GAMEPAD_BUTTONS.iter().enumerate() {
                    if pressed & (1 << b) == 0 || b == 6 || b == 7 {
                        continue;
                    }
                    found = match need {
                        Need::Plane if (12..=15).contains(&b) => Some(Control::Axis2(Axis2::Dpad)),
                        Need::Plane => None,
                        _ => Some(Control::PadButton(b as u8)),
                    };
                    if found.is_some() {
                        break 'pads;
                    }
                }
                for (k, ax) in GamepadAxis::ALL.iter().enumerate() {
                    let v = r.pads.axis(*ax, pad);
                    if v.abs() < 0.5 || disarmed & (1 << (pad as usize * 6 + k)) != 0 {
                        continue;
                    }
                    // Up-positive, as actions read it.
                    let v = if matches!(ax, GamepadAxis::LeftY | GamepadAxis::RightY) {
                        -v
                    } else {
                        v
                    };
                    found = Some(match (need, ax.is_trigger()) {
                        (Need::Plane, _) => Control::Axis2(match ax {
                            GamepadAxis::LeftX | GamepadAxis::LeftY => Axis2::PadLeft,
                            GamepadAxis::RightX | GamepadAxis::RightY => Axis2::PadRight,
                            _ => continue,
                        }),
                        (_, true) | (Need::Signed, _) => Control::Axis(Axis::Pad(*ax), Half::Full),
                        (Need::Digital, false) => Control::Axis(
                            Axis::Pad(*ax),
                            if v > 0.0 {
                                Half::Positive
                            } else {
                                Half::Negative
                            },
                        ),
                    });
                    break 'pads;
                }
            }
        }
        let Some(control) = found else {
            return;
        };
        let name = control.name();
        let template = Binding::control(&name);
        // A control that does not fit here (a stick for a key's part)
        // leaves it waiting for another.
        if let Ok(binding) = self.rebound(i, desc.slot, &desc.part, &template) {
            {
                let conflicts = self.conflicts(&desc.action, desc.slot, &binding);
                self.captured = CaptureState {
                    active: false,
                    done: true,
                    cancelled: false,
                    action: desc.action,
                    slot: desc.slot,
                    part: desc.part,
                    control: name,
                    binding,
                    conflicts,
                };
                self.capture = None;
            }
        }
    }

    // ── glyphs ──────────────────────────────────────────────────────────

    /// The glyphs of an action's first binding on `device` (the device
    /// used last when `None`), one per control: a composite's parts in
    /// prompt order (up, left, down, right; negative, positive). `None`
    /// for an unknown action; empty when it has no binding there.
    pub fn glyphs(&self, action: &str, device: Option<Device>) -> Option<Vec<(Glyph, String)>> {
        let i = self.find(action)?;
        let device = device.unwrap_or(self.device);
        Some(binding_glyphs(self.actions[i].bindings(), device))
    }
}

/// Adds the map's sampling system and its state block to `world`, at the
/// end of the schedule so far: add it before the game's systems. The
/// system reads og.Input, og.Pointers and og.Gamepad (registered by
/// [`crate::register`]); `surface` gives the play surface each tick
/// (`None` keeps the map's).
pub fn install(
    world: &mut og_ecs::World,
    shared: SharedActions,
    surface: impl Fn() -> Option<Surface> + Send + 'static,
) -> og_core::Result<()> {
    let sampler = shared.clone();
    world.add_system(
        og_ecs::SystemDesc::new(ACTIONS_SYSTEM)
            .read::<Input>()
            .read::<Pointers>()
            .read::<Gamepad>()
            .read::<crate::KeyDown>()
            .read::<crate::PointerDown>(),
        move |ctx| {
            let input = ctx.resource::<Input>().map(|r| *r).unwrap_or_default();
            let pointers = ctx.resource::<Pointers>().map(|r| *r).unwrap_or_default();
            let pads = ctx.resource::<Gamepad>().map(|r| *r).unwrap_or_default();
            // The tick's presses with when they happened (KeyDown.at, in ticks).
            let mut presses: Vec<(Control, f32)> = Vec::new();
            for k in ctx.events::<crate::KeyDown>().unwrap_or_default() {
                if !k.repeat
                    && let Some(c) = Control::parse(k.key.as_str())
                {
                    presses.push((c, k.at));
                }
            }
            for p in ctx.events::<crate::PointerDown>().unwrap_or_default() {
                if let Some(b) = crate::PointerButton::from_index(p.button) {
                    if p.id == 0 {
                        presses.push((Control::Mouse(b), p.at));
                    }
                    presses.push((Control::Touch, p.at));
                }
            }
            let time = ctx.time();
            let mut map = lock(&sampler);
            if let Some(s) = surface() {
                map.set_surface(s);
            }
            map.sample(&input, &pointers, &pads, &presses, time.tick, time.dt());
            Ok(())
        },
    )?;
    lock(&shared).define_ui();
    world.add_state_block(ACTIONS_BLOCK, Box::new(ActionsBlock(shared)))
}
