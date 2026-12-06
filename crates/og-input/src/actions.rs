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
    Axis, Axis2, Control, DeviceMask, Half, MAX_ACTION_PLAYERS, PadDeadzone, PlayerSlot,
    ReadOptions, Reader, Reading, Shape, deadzone, deadzone2,
};
use crate::event::{GAMEPAD_BUTTONS, MAX_GAMEPADS, dequantize_subtick, quantize_subtick};
use crate::glyph::{Device, Glyph};
use crate::resource::{Gamepad, GamepadAxis, Input, KeySet, Pointers};
use crate::router::{InputSurface, NormalizedVirtualAction, hash_action_name};
use og_core::glam::Vec2;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
mod binding;
mod block;
mod glyph;
mod rebind;
mod sample;
mod settings;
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
    /// (-dt to dt), derived deterministically from [`Self::pressed_subtick`].
    pub pressed_at: f32,
    /// Quantized Q15 sub-tick offset (`[-32767..=32767]` -> `[-1.0..=1.0]` ticks).
    pub pressed_subtick: i16,
    /// A press [`ActionMap::consume`] would take now.
    pub buffered: bool,
    /// It went up this tick from an aimed touch button whose finger lifted
    /// over a cancel target: the player called the skill off.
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

/// One action's state between ticks, per player slot.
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
    /// Ticks continuously held while raw is down (for Hold/Tap TriggerMode).
    hold_ticks: u16,
    /// True once `TriggerMode::Hold` has triggered during the current press.
    hold_fired: bool,
    /// Tick of the previous tap press (for `TriggerMode::DoubleTap`).
    last_tap_tick: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
struct Action {
    desc: ActionDesc,
    /// FNV-1a 64-bit hash of `desc.name` for zero-alloc matching against
    /// [`NormalizedVirtualAction::action_hash`].
    hash: u64,
    /// The player's bindings, when they differ from the desc's.
    current: Option<Vec<Binding>>,
    /// The player's toggle, when set.
    toggle: Option<bool>,
    /// Trigger mode for button actions (`Instant`, `Hold`, `Tap`, `DoubleTap`).
    trigger: TriggerMode,
    rts: [Runtime; MAX_ACTION_PLAYERS],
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

fn default_player_devices() -> [DeviceMask; MAX_ACTION_PLAYERS] {
    [
        DeviceMask::Any,
        DeviceMask::Pad(1),
        DeviceMask::Pad(2),
        DeviceMask::Pad(3),
        DeviceMask::Pad(4),
        DeviceMask::Pad(5),
        DeviceMask::Pad(6),
        DeviceMask::Pad(7),
    ]
}

/// Gameplay actions, their bindings and state, and the player's
/// settings: see the module docs.
#[derive(Clone, Debug)]
pub struct ActionMap {
    actions: Vec<Action>,
    /// Loaded bindings of actions not defined yet, applied when they are.
    pending: BTreeMap<String, Vec<Binding>>,
    pending_toggles: BTreeMap<String, bool>,
    contexts: Vec<String>,
    deadzones: [PadDeadzone; MAX_GAMEPADS],
    /// Per-player device routing masks (`PlayerSlot(0..7)`).
    player_devices: [DeviceMask; MAX_ACTION_PLAYERS],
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
    surface: InputSurface,
    /// Pre-tick normalized virtual actions routed from on-screen touch zones
    /// by `HostInputRouter` (16B Q15 fixed-point, zero UI pixel dependencies).
    virtual_actions: Vec<NormalizedVirtualAction>,
    /// The keys and buttons down that a live action map took as they went
    /// down, with that map: until let go they read nothing for another
    /// map's actions (the Escape that paused is no `back` of the menu its
    /// press opened). World state.
    taken: Vec<(Control, String)>,
    /// Moves whenever an action's bindings may have changed: a define, a
    /// rebind, a reset, loaded bindings, a restore ([`ActionMap::bindings_rev`]).
    /// Session state: never saved.
    rev: u64,
}

impl Default for ActionMap {
    fn default() -> Self {
        Self {
            actions: Vec::new(),
            pending: BTreeMap::new(),
            pending_toggles: BTreeMap::new(),
            contexts: Vec::new(),
            deadzones: [PadDeadzone::default(); MAX_GAMEPADS],
            player_devices: default_player_devices(),
            senses: BTreeMap::new(),
            device: Device::default(),
            capture: None,
            captured: CaptureState::default(),
            tick: 0,
            deflected: 0,
            rumble: Vec::new(),
            surface: InputSurface::default(),
            virtual_actions: Vec::new(),
            taken: Vec::new(),
            rev: 0,
        }
    }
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
    pub fn define(&mut self, desc: ActionDesc) -> Result<(), String> {
        self.define_with_trigger(desc, TriggerMode::Instant)
    }

    /// Defines an action with an explicit [`TriggerMode`].
    pub fn define_with_trigger(
        &mut self,
        mut desc: ActionDesc,
        trigger: TriggerMode,
    ) -> Result<(), String> {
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
                    a.rts = [Runtime::default(); MAX_ACTION_PLAYERS];
                }
                if a.current.as_deref().is_some_and(|c| !fits(c)) {
                    a.current = None;
                }
                a.desc = desc;
                a.trigger = trigger;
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
                let hash = hash_action_name(&desc.name);
                self.actions.push(Action {
                    desc,
                    hash,
                    current,
                    toggle,
                    trigger,
                    rts: [Runtime::default(); MAX_ACTION_PLAYERS],
                });
            }
        }
        Ok(())
    }

    /// Sets the [`TriggerMode`] for a defined button action.
    pub fn set_trigger(&mut self, name: &str, trigger: TriggerMode) -> Result<(), String> {
        let i = self.known(name)?;
        self.actions[i].trigger = trigger;
        Ok(())
    }

    /// Returns the configured [`TriggerMode`] for an action.
    pub fn trigger(&self, name: &str) -> Option<TriggerMode> {
        self.find(name).map(|i| self.actions[i].trigger)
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

    /// Assigns a physical [`DeviceMask`] to local player `player` (`0..7`).
    pub fn assign_player_device(&mut self, player: PlayerSlot, mask: DeviceMask) {
        self.player_devices[player.index()] = mask;
    }

    /// Returns the assigned [`DeviceMask`] for local player `player`.
    pub fn player_device(&self, player: PlayerSlot) -> DeviceMask {
        self.player_devices[player.index()]
    }

    /// An action's state this tick for player 0 (`None`: no such action).
    pub fn state(&self, name: &str) -> Option<ActionState> {
        self.state_for(PlayerSlot(0), name)
    }

    /// An action's state this tick for `player` (`None`: no such action).
    pub fn state_for(&self, player: PlayerSlot, name: &str) -> Option<ActionState> {
        self.find(name)
            .map(|i| self.actions[i].rts[player.index()].state)
    }

    /// Takes player 0's buffered press: true once for a press, in the
    /// tick it went down or the `bufferTicks` after; false for an unknown
    /// action, one with no press waiting, or a press already taken.
    pub fn consume(&mut self, name: &str) -> bool {
        self.consume_for(PlayerSlot(0), name)
    }

    /// Takes `player`'s buffered press for `name`.
    pub fn consume_for(&mut self, player: PlayerSlot, name: &str) -> bool {
        let Some(i) = self.find(name) else {
            return false;
        };
        let rt = &mut self.actions[i].rts[player.index()];
        let taken = rt.state.buffered;
        rt.unconsumed = None;
        rt.state.buffered = false;
        taken
    }

    /// An action's bindings now.
    pub fn bindings(&self, name: &str) -> Option<&[Binding]> {
        self.find(name).map(|i| self.actions[i].bindings())
    }

    /// Every action's state and bindings for player 0 (what og-ui's actions follow).
    pub fn feed(&self) -> Vec<ActionFeed> {
        self.actions
            .iter()
            .map(|a| ActionFeed {
                name: a.desc.name.clone(),
                state: a.rts[0].state,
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

    /// Pre-tick normalized virtual actions produced by `HostInputRouter`
    /// from on-screen touch zones for this tick's sample.
    pub fn set_virtual_actions(&mut self, actions: Vec<NormalizedVirtualAction>) {
        self.virtual_actions = actions;
    }

    /// The play surface: whether its pointer is a finger.
    pub fn set_surface(&mut self, surface: InputSurface) {
        // A touch screen's player starts on their finger: before any input
        // (a title's "Tap to start"), until a key, a pad or a mouse is used.
        if surface.is_coarse() && !self.surface.is_coarse() && self.device == Device::KeyboardMouse
        {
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
}

/// Adds the map's sampling system and its state block to `world`, at the
/// end of the schedule so far: add it before the game's systems. The
/// system reads `og.Input`, `og.Pointers` and `og.Gamepad` (registered by
/// [`crate::register`]) along with any pre-tick [`NormalizedVirtualAction`]s
/// routed by `HostInputRouter`.
pub fn install(world: &mut og_ecs::World, shared: SharedActions) -> og_core::Result<()> {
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
            map.sample(&input, &pointers, &pads, &presses, time.tick, time.dt());
            Ok(())
        },
    )?;
    lock(&shared).define_ui();
    world.add_state_block(ACTIONS_BLOCK, Box::new(ActionsBlock(shared)))
}
