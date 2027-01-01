//! Input as the game sees it: the Input resource for polling, events for edges, og.Pointers for several pointers at once (multi-touch) and og.Gamepad for up to eight pads. All of it is world state, so it replays.
//! Gameplay actions (og.input.defineAction) name what the player does instead of the keys that do it, in action maps the player rebinds; prompts read each action's glyph (og.input.glyph).
//! Mouse-look (pointer lock, mouse delta, relative mouse movement): set og.PointerLock.wanted and turn the camera by og.Pointers.movement each tick.
#![og::module(
    input,
    core(
        Input,
        Pointers,
        Gamepad,
        defineAction,
        action,
        isActionDown,
        isActionJustPressed,
        actionVector
    )
)]

/// The most pointers og.Pointers tracks at once: ids 0 (the primary pointer) to 4.
pub const MAX_POINTERS: u32 = 5;

/// The most gamepads og.Gamepad reads: pads 0 to 7.
pub const MAX_GAMEPADS: u32 = 8;

/// Send a reflected gameplay intent for the next tick and record its name, packed payload and layout hash. UI controls use this boundary instead of writing gameplay state. Inside a system, declare the event among its writes.
pub fn intent<E: AnyEvent>(
    /// The game world.
    world: World,
    /// The reflected event type supplies the stable name and schema.
    event: E,
    /// The event's fields.
    payload: Value<E>,
) -> Result<Void> {
}

/// One deterministic input, independent of presentation checkpoints. Replay it between ticks, when world.time.tick equals tick.
pub struct RecordedIntent {
    /// The simulation boundary at which the input was sent.
    pub tick: f64,
    /// The reflected event name.
    pub name: String,
    /// The schema layout hash as an exact decimal u64.
    pub layoutHash: String,
    /// The reflected packed field bytes, each 0 to 255.
    pub payload: List<u32>,
}

/// Drain accepted intents in delivery order for recording. Call regularly; no presentation state is included.
pub fn takeIntents(
    /// The game world.
    world: World,
) -> List<RecordedIntent> {
}

/// Deliver recorded input between ticks without UI state. Refuse an unknown event, layout hash mismatch, invalid payload or wrong tick as an error value without changing the world.
pub fn replayIntent(
    /// The game world.
    world: World,
    /// The recorded input.
    intent: RecordedIntent,
) -> Result<Void> {
}

/// An engine gameplay intent: apply scale at the next tick boundary. UI pause layers send this through the same recorded intent path as game controls.
#[og::event]
pub struct PauseIntent {
    /// Simulation time scale; zero pauses.
    #[og::min(0)]
    #[og::max(10)]
    pub scale: f32,
}

/// A kind of input device: the set a glyph is drawn from, the device used last, and what a pad is.
pub enum InputDevice {
    /// Keyboard and mouse.
    keyboardMouse,
    /// An Xbox pad (and the family a pad whose kind the host could not tell is drawn as).
    xbox,
    /// A PlayStation pad.
    playstation,
    /// A Nintendo Switch pad (its south button is B).
    switch,
    /// A generic pad: glyphs name positions (South, East).
    gamepad,
    /// A touch screen.
    touch,
}

/// What an action gives.
pub enum ActionKind {
    /// On or off: down, justPressed, justReleased, held. An analog control (a trigger, a half axis) presses it at ActionDesc.threshold and lets go under three quarters of it.
    button,
    /// One value, -1 to 1: A and D, a stick's x, a trigger (0 to 1), the wheel, the mouse's x movement (CSS px).
    axis,
    /// Two values, x right and y up: WASD, a stick, the d-pad, a touch stick, the mouse's movement.
    axis2,
}

/// One binding of an action: a control, or a composite of parts. A binding with neither a control nor parts is an unbound slot.
/// A key alone is `{ control: "KeyW" }`. A control is named by a key code (`KeyW`, `Space`); `mouse.left`, `mouse.middle`, `mouse.right`, `mouse.x`, `mouse.y`, `mouse.xy`; `wheel.x`, `wheel.y`; `pad.a` to `pad.home` (GamepadButton's names); `pad.leftX`, `pad.leftY`, `pad.rightX`, `pad.rightY`, `pad.leftTrigger`, `pad.rightTrigger`, `pad.leftXY`, `pad.rightXY`, `pad.dpad`; `touch`. A one-axis control takes `+` or `-` for its half (`pad.leftX+`). Every y is up-positive.
#[og::desc]
pub struct InputBinding {
    /// The control; empty for a composite or an unbound slot.
    pub control: String,
    /// An axis composite's control for -1 (`KeyA`).
    pub negative: String,
    /// An axis composite's control for +1 (`KeyD`).
    pub positive: String,
    /// A two-axis composite's control for y = 1 (`KeyW`).
    pub up: String,
    /// A two-axis composite's control for y = -1.
    pub down: String,
    /// A two-axis composite's control for x = -1.
    pub left: String,
    /// A two-axis composite's control for x = 1.
    pub right: String,
    /// Multiplies the value: the binding's sensitivity (a mouse look's 0.1, a stick's 2); negative inverts it.
    #[og::default(1)]
    pub scale: f32,
    /// A two-axis value's y is turned over (inverted look).
    pub invertY: bool,
    /// A pad axis's dead zone for this binding, over the pad's (og.input.setDeadzones) when above 0: values inside it read 0 and the rest is rescaled to reach 1.
    #[og::min(0)]
    #[og::max(0.95)]
    pub deadzone: f32,
}

/// How an action activates from its bindings.
pub enum TriggerKind {
    /// Fires immediately on press (default).
    instant,
    /// Fires after being held down for `ticks`.
    hold,
    /// Fires on release if held for at most `ticks`.
    tap,
    /// Fires on a second press within `ticks` of the first.
    doubleTap,
}

/// Optional trigger mode for an action.
#[og::desc]
pub struct TriggerDesc {
    /// Trigger mode kind.
    pub kind: TriggerKind,
    /// Window or threshold in ticks (hold/tap/doubleTap).
    #[og::min(0)]
    #[og::max(600)]
    pub ticks: u32,
}

/// Which physical devices feed a local player slot (0..7).
pub enum PlayerDeviceKind {
    /// Any keyboard, mouse, touch, or gamepad.
    any,
    /// Keyboard and mouse only.
    keyboardMouse,
    /// A specific gamepad slot index (`pad`).
    pad,
    /// Keyboard/mouse plus a specific gamepad slot index (`pad`).
    keyboardAndPad,
    /// Touch input only.
    touch,
}

/// Device assignment for a local player slot.
#[og::desc]
pub struct PlayerDeviceDesc {
    /// Device filter kind.
    pub kind: PlayerDeviceKind,
    /// Gamepad index (for `pad` and `keyboardAndPad`).
    #[og::min(0)]
    #[og::max(7)]
    pub pad: u32,
}

/// A gameplay action: a name the game reads instead of keys (`jump`, `move`, `look`), its kind and default bindings over keys, the mouse, pads and touch. Read once per tick, before the game's systems, from og.Input, og.Pointers and og.Gamepad.
#[og::desc]
pub struct ActionDesc {
    /// Its name.
    pub name: String,
    /// Button, one axis or two.
    pub kind: ActionKind,
    /// Its action map (og.input.setActionMaps): `gameplay`, `menu`, `vehicle`, or the game's own.
    #[og::default("gameplay")]
    pub actionMap: String,
    /// What a player reads for it, in a settings screen and a prompt: words, or a key of the string table (empty: its name, which is the code's).
    pub label: String,
    /// The default bindings, in slot order: the player's rebinding replaces a slot, reset brings these back.
    pub bindings: List<InputBinding>,
    /// Where an analog value presses it (a button; and an axis's down).
    #[og::default(0.5)]
    #[og::min(0.01)]
    #[og::max(1)]
    pub threshold: f32,
    /// A dead zone on its combined value (radial for two axes), after each binding's own.
    #[og::min(0)]
    #[og::max(0.95)]
    pub deadzone: f32,
    /// How long it is down before `held` (0: never), counted in ticks.
    #[og::min(0)]
    #[og::unit(ms)]
    pub holdMs: f32,
    /// How many ticks after its press og.input.consume still takes it (0: only in the tick it went down): a press made just before the game can act on it is not lost. Each press is taken once.
    #[og::min(0)]
    #[og::max(600)]
    pub bufferTicks: u32,
    /// The player cannot rebind it (pause, a debug key).
    pub locked: bool,
    /// A button whose press turns it on and the next press off (a hold's alternative, XAG 107); the player may change it (og.input.setToggle).
    pub toggle: bool,
    /// Optional trigger mode (instant, hold, tap, doubleTap).
    pub trigger: Option<TriggerDesc>,
}

/// An action this tick.
pub struct ActionState {
    /// Its binding is past the threshold (or its toggle is on).
    pub down: bool,
    /// It went down this tick (a press and a release between two ticks set both edges).
    pub justPressed: bool,
    /// It went up this tick.
    pub justReleased: bool,
    /// Down for its holdMs.
    pub held: bool,
    /// A button's strength (0 to 1: a trigger's travel), an axis's value, a two-axis value's length.
    pub value: f32,
    /// A two-axis action's value (x right, y up); value and 0 for the others.
    pub vector: Vector2,
    /// The device whose binding drove it last.
    pub device: InputDevice,
    /// When in the tick it went down, in seconds from the tick's start (-dt to dt): the time its key or pointer press carried, so its world time is `time.elapsed + pressedAt` and a replay gives it again. 0 when it did not go down this tick or its press carried no time (a gamepad, an on-screen control).
    #[og::unit(s)]
    pub pressedAt: f32,
    /// A press og.input.consume would take now: within its bufferTicks and not taken yet.
    pub buffered: bool,
    /// It went up this tick from an aimed on-screen skill button whose finger lifted over the cancel target: the player called it off, so do not fire it.
    pub cancelled: bool,
}

/// An action as a controls screen lists it.
pub struct ActionInfo {
    /// Its name.
    pub name: String,
    /// Its kind.
    pub kind: ActionKind,
    /// Its action map.
    pub actionMap: String,
    /// Its label (its name when it has none).
    pub label: String,
    /// Its bindings now: the player's, else the defaults.
    pub bindings: List<InputBinding>,
    /// Its default bindings.
    pub defaults: List<InputBinding>,
    /// The player cannot rebind it.
    pub locked: bool,
    /// It toggles (the player's choice, else its desc's).
    pub toggle: bool,
    /// The player changed its bindings.
    pub rebound: bool,
}

/// Another binding a rebinding would share a control with: an action of the same action map (or another slot of the same action).
pub struct BindingConflict {
    /// The other action.
    pub action: String,
    /// Its binding's slot.
    pub slot: u32,
    /// The shared control, as the new binding names it.
    pub control: String,
    /// The action map they share.
    pub actionMap: String,
}

/// What a rebinding does with a control another action holds.
pub enum ConflictPolicy {
    /// Change nothing and answer the conflicts (a controls screen asks the player).
    refuse,
    /// The other action takes what this slot had.
    swap,
    /// The other action loses the control (its slot is left unbound).
    replace,
    /// Bind it anyway: both actions read it.
    allow,
}

/// A player's rebinding of one slot of an action.
#[og::desc]
pub struct RebindDesc {
    /// The action.
    pub action: String,
    /// Which binding: 0 the first; one past the last adds one.
    pub slot: u32,
    /// A composite's part to change (`up`, `down`, `left`, `right`, `negative`, `positive`); empty sets the whole binding.
    pub part: String,
    /// The new binding; for a part, its control is the part's.
    pub binding: InputBinding,
    /// What to do with a control another action holds.
    pub policy: ConflictPolicy,
}

/// What a rebinding did.
pub struct RebindAnswer {
    /// The binding changed (false: refused over conflicts).
    pub applied: bool,
    /// The bindings it shared a control with.
    pub conflicts: List<BindingConflict>,
}

/// Which devices a capture takes.
pub enum CaptureAccept {
    /// Keyboard, mouse and pads.
    any,
    /// Keyboard and mouse.
    keyboardMouse,
    /// Pads.
    gamepad,
}

/// A capture of the player's next input for a slot of an action: a controls screen's "press a key". From the next tick every action reads nothing until it ends; the control that went down for it moves no action until it is let go.
#[og::desc]
pub struct CaptureDesc {
    /// The action.
    pub action: String,
    /// Which binding: 0 the first; one past the last adds one.
    pub slot: u32,
    /// A composite's part (`up` of WASD); empty: the whole binding (a two-axis action then takes a stick or the d-pad).
    pub part: String,
    /// The devices it takes.
    pub accept: CaptureAccept,
    /// Controls that cancel it (empty: `Escape` and `pad.back`).
    pub cancel: List<String>,
    /// It cancels itself after this long (0: never), counted in ticks.
    #[og::min(0)]
    #[og::unit(ms)]
    pub timeoutMs: f32,
}

/// Where a capture is: waiting, done with the control it took, or cancelled.
pub struct CaptureState {
    /// It waits for input.
    pub active: bool,
    /// It took a control: apply it with og.input.applyCapture (or show the conflicts first).
    pub done: bool,
    /// The player cancelled it, or it timed out.
    pub cancelled: bool,
    /// The action.
    pub action: String,
    /// The slot.
    pub slot: u32,
    /// The part.
    pub part: String,
    /// The control it took.
    pub control: String,
    /// The slot's binding with that control in it.
    pub binding: InputBinding,
    /// What applying it would share a control with.
    pub conflicts: List<BindingConflict>,
}

/// A control's glyph, for prompts and a controls screen.
pub struct InputGlyph {
    /// The icon a style's set draws: `key.space`, `mouse.left`, `xbox.a`, `ps.cross`, `switch.b`, `pad.south`, `xbox.stickL`, `touch.tap`.
    pub icon: String,
    /// The text that names it: `Space`, `LMB`, `A`, `×`, `L Stick`, `W A S D`.
    pub text: String,
    /// The device it is drawn for.
    pub device: InputDevice,
    /// The control it names (a composite's: its parts', space-separated).
    pub control: String,
}

/// The player's sensitivity and inversion of an axis action on one device class: a look action's mouse and its stick each have their own. Kept by og.input.saveBindings, forgotten by og.input.resetBindings.
#[og::desc]
pub struct SensitivityDesc {
    /// The action (axis or axis2).
    pub action: String,
    /// The device class it is for: keyboardMouse (the mouse's movement and the wheel; inversion turns the keys over too), any pad family (every pad), or touch (a touch stick).
    pub device: InputDevice,
    /// Multiplies the value of the action's analog bindings on that class (the mouse's movement, the wheel, a stick, a trigger, a touch stick), after each binding's own scale: 2 turns twice as far for the same mouse movement. Keys, buttons, the d-pad and composites read whole.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(100)]
    pub scale: f32,
    /// The value's x (an axis action's only value) is turned over.
    pub invertX: bool,
    /// A two-axis value's y is turned over: inverted look (an action's y is up-positive, so the mouse moved up then reads down).
    pub invertY: bool,
}

/// A key and what the player's keyboard layout prints on it: `KeyQ` and `a` on AZERTY.
#[og::desc]
pub struct KeyLabel {
    /// The physical key (KeyboardEvent.code).
    pub code: String,
    /// The character it types without modifiers, as the layout map gives it (`a`, `,`, `ö`).
    pub label: String,
}

/// How the host reads the mouse while the pointer is locked (og.PointerLock): the player's setting, kept by the game with its settings (og.platform.saveSettings). Host only: none of it is world state.
#[og::desc]
pub struct MouseDesc {
    /// Raw input: ask the browser for the mouse's movement without the OS's pointer acceleration (requestPointerLock with unadjustedMovement); where it refuses, the lock is the plain one (MouseInfo.rawUnsupported). Takes effect at the next lock.
    #[og::default(true)]
    pub raw: bool,
}

/// The mouse as the host reads it (og.input.mouse).
pub struct MouseInfo {
    /// Raw input is asked for (MouseDesc.raw).
    pub raw: bool,
    /// The lock now delivers raw movement: the browser granted unadjustedMovement. False while unlocked.
    pub rawActive: bool,
    /// The browser refused unadjustedMovement (Firefox, Safari, Linux): its lock moves with the OS's acceleration.
    pub rawUnsupported: bool,
}

/// A pad's dead zones: what its sticks and triggers read as rest. The player's to set (a settings slider); og.input.saveBindings keeps them.
#[og::desc]
pub struct DeadzoneDesc {
    /// The pad, 0 to 7; -1 every pad.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(7)]
    pub pad: i32,
    /// The sticks' (radial for a stick's two axes).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(0.95)]
    pub stick: f32,
    /// The triggers'.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(0.95)]
    pub trigger: f32,
}

/// A rumble of a pad's motors: output for the host, never world state (a replay does not repeat it).
#[og::desc]
pub struct RumbleDesc {
    /// The pad, 0 to 7; -1 every connected pad.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(7)]
    pub pad: i32,
    /// The heavy (low-frequency) motor.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub low: f32,
    /// The light (high-frequency) motor.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub high: f32,
    /// How long; 0 stops the pad's rumble.
    #[og::default(200)]
    #[og::min(0)]
    #[og::unit(ms)]
    pub ms: f32,
}

/// Define (or redefine) a gameplay action. A redefinition keeps the player's bindings while they fit it, and its state while its kind stays. Callable anywhere (GameDesc.start, a system); the map is world state, so snapshots carry it. The UI's actions (confirm, back, tabNext, tabPrev, details, rotate) are defined already, in the `ui` action map, which stays live behind the maps setActionMaps names; redefine one to change its defaults. A player reads its key in `KeyHints`, `Prompt` or `InputGlyph`, which draw the device's in hand, and in a line of words by `<key=jump/>` (`<RichText markup="Press <key=jump/> to jump" />`). A phone has no key: the game draws the button that gives the action there (`TouchButton`, `VirtualJoystick`, or `TouchPrimitive` with no look): `og.input.defineAction(world, { name: "jump", label: "Jump", bindings: [{ control: "Space" }, { control: "pad.a" }] })`.
#[og::aliases("input action, InputAction, Godot InputMap action, key binding")]
#[og::returns(
    "Refused, naming the fix, for a binding whose control names none or that does not fit the kind (a stick on a button, a key alone on a two-axis action)."
)]
pub fn defineAction(
    /// The world.
    world: World,
    /// The action.
    desc: ActionDesc,
) -> Result<Void> {
}

/// Every action, in definition order, with its bindings now and its defaults: what a controls screen lists.
pub fn actions(
    /// The world.
    world: World,
) -> List<ActionInfo> {
}

/// An action this tick: down, the edges, held, its value and vector, and the device that drove it. Null for an unknown action.
pub fn action(
    /// The world.
    world: World,
    /// The action.
    name: String,
) -> Option<ActionState> {
}

/// Take an action's buffered press: true once per press, in the tick it went down or the ActionDesc.bufferTicks after it, then false until the next press. What a combo, a jump or a cancel window calls when it can act on the press, so one press starts one move.
#[og::aliases("input buffer, buffered input, consume input, jump buffer, combo buffer")]
#[og::returns("Whether a press was waiting; false for an unknown action.")]
pub fn consume(
    /// The world.
    world: World,
    /// The action.
    name: String,
) -> bool {
}

/// Set an action's trigger mode (instant, hold, tap, doubleTap).
pub fn setTrigger(
    /// The world.
    world: World,
    /// The action.
    name: String,
    /// Trigger mode descriptor.
    trigger: TriggerDesc,
) -> Result<Void> {
}

/// Assign a device filter to a local player slot (0..7).
pub fn assignPlayerDevice(
    /// The world.
    world: World,
    /// Player slot index (0..7).
    player: u32,
    /// Device assignment descriptor.
    device: PlayerDeviceDesc,
) -> Result<Void> {
}

/// Read an action's state for a specific local player slot (0..7).
pub fn actionFor(
    /// The world.
    world: World,
    /// Player slot index (0..7).
    player: u32,
    /// The action name.
    name: String,
) -> Option<ActionState> {
}

/// Consume a buffered press of an action for a specific local player slot (0..7).
pub fn consumeFor(
    /// The world.
    world: World,
    /// Player slot index (0..7).
    player: u32,
    /// The action name.
    name: String,
) -> bool {
}

/// Whether an action is down this tick (false for an unknown one).
pub fn isActionDown(
    /// The world.
    world: World,
    /// The action.
    name: String,
) -> bool {
}

/// Whether an action went down this tick.
#[og::aliases("button down this frame, GetButtonDown, is_action_just_pressed")]
pub fn isActionJustPressed(
    /// The world.
    world: World,
    /// The action.
    name: String,
) -> bool {
}

/// Whether an action went up this tick.
pub fn isActionJustReleased(
    /// The world.
    world: World,
    /// The action.
    name: String,
) -> bool {
}

/// Whether an action has been down for at least its ActionDesc.holdMs: a long press, true from that tick until it goes up. isActionDown is down at all.
#[og::aliases("long press, press and hold, hold button, isActionHeld")]
pub fn isActionLongPressed(
    /// The world.
    world: World,
    /// The action.
    name: String,
) -> bool {
}

/// An action's value: a button's strength (0 to 1), an axis's value, a two-axis value's length. 0 for an unknown action.
pub fn actionValue(
    /// The world.
    world: World,
    /// The action.
    name: String,
) -> f32 {
}

/// A two-axis action's value (x right, y up; each -1 to 1 but the mouse's movement); (value, 0) for the others.
pub fn actionVector(
    /// The world.
    world: World,
    /// The action.
    name: String,
) -> Vector2 {
}

/// A two-axis action as a horizontal world vector seen from a camera: the action's y goes into the screen and its x to the screen's right, whatever the camera's pitch, so W walks away from the camera wherever it has orbited. The length is the action's (a stick's tilt is kept) and y is 0. A 2D game uses og.input.actionVector as it is.
#[og::aliases(
    "camera relative movement, WASD to world direction, move direction, third person movement, strafe"
)]
pub fn moveRelative(
    /// The world.
    world: World,
    /// The two-axis action.
    name: String,
    /// The camera's rotation (og.Camera.quaternion).
    camera: Quaternion,
) -> Vector3 {
}

/// The action maps whose actions are live, first the one whose bindings win a control another action map also binds (`["vehicle", "gameplay"]`: E exits the car, not interacts). Empty (the default) is every action map, none winning. Takes effect from the next tick's actions. A key or button held across the change presses nothing new: it stays with the action map it went down for until it is let go, and an action whose map was not live reads nothing until its controls are let go.
pub fn setActionMaps(
    /// The world.
    world: World,
    /// The live action maps, by priority.
    actionMaps: List<String>,
) {
}

/// The live action maps as og.input.setActionMaps set them (empty: every action map).
pub fn actionMaps(
    /// The world.
    world: World,
) -> List<String> {
}

/// Rebind one slot of an action (or one part of a composite) for the player. With policy refuse (the default) a binding that shares a control with another action of its action map changes nothing and answers the conflicts; swap, replace and allow resolve them. The player's bindings stay until reset and are what og.input.saveBindings writes.
#[og::aliases(
    "remap, key remapping, rebinding, control settings, Unity PerformInteractiveRebinding, Godot InputMap.action_add_event"
)]
#[og::returns(
    "Refused for an unknown or locked action, a slot past one after the last, a part the kind has not, or a binding that does not fit."
)]
pub fn rebind(
    /// The world.
    world: World,
    /// The action, slot, part, binding and policy.
    desc: RebindDesc,
) -> Result<RebindAnswer> {
}

/// What a rebinding would share a control with, changing nothing.
pub fn conflicts(
    /// The world.
    world: World,
    /// The rebinding.
    desc: RebindDesc,
) -> Result<List<BindingConflict>> {
}

/// Back to the defaults: one action's bindings and toggle, or (no action) every action's, and the pads' dead zones.
pub fn resetBindings(
    /// The world.
    world: World,
    /// The action; omitted is every action.
    #[og::optional]
    action: String,
) -> Result<Void> {
}

/// The player's choice for a button action: a press turns it on and the next off (true), or it is down while held (false).
pub fn setToggle(
    /// The world.
    world: World,
    /// The action.
    action: String,
    /// Toggle.
    on: bool,
) -> Result<Void> {
}

/// One saved sensitivity, under its action's name.
pub struct SavedInputSensitivity {
    /// Device class.
    pub device: InputDevice,
    /// Analog multiplier.
    #[og::default(1)]
    pub scale: f32,
    /// Inverted x axis.
    pub invertX: bool,
    /// Inverted y axis.
    pub invertY: bool,
}

/// The player's rebound actions and settings, including actions not defined yet.
pub struct SavedInputBindings {
    /// Rebound slots by action name.
    pub bindings: Map<List<InputBinding>>,
    /// Toggle choices by action name.
    pub toggles: Map<bool>,
    /// Pads with non-default dead zones.
    pub deadzones: List<DeadzoneDesc>,
    /// Non-default sensitivity by action name.
    pub sensitivity: Map<List<SavedInputSensitivity>>,
}

/// The player's settings to keep (og.platform.saveSettings, a save): every rebound action's bindings, the toggles and the dead zones that differ from the defaults.
pub fn saveBindings(
    /// The world.
    world: World,
) -> Result<SavedInputBindings> {
}

/// Take what og.input.saveBindings wrote, in place of the player's settings now. Bindings for an action not defined yet are kept until it is (load at start, before or after defining).
#[og::returns(
    "A warning for each entry it could not take (that action keeps its defaults); refused for values that are not saved bindings."
)]
pub fn loadBindings(
    /// The world.
    world: World,
    /// The saved settings.
    bindings: SavedInputBindings,
) -> Result<List<String>> {
}

/// Start capturing the player's next input for a slot of an action (a controls screen's "press a key"): read og.input.capture each tick until it is done or cancelled, then og.input.applyCapture.
#[og::returns(
    "Refused for an unknown or locked action, a slot or part a rebinding would refuse, or a cancel control that names none."
)]
pub fn startCapture(
    /// The world.
    world: World,
    /// The action, slot, part and the devices it takes.
    desc: CaptureDesc,
) -> Result<Void> {
}

/// Where the capture is: active while it waits, done with the control it took, its binding and the conflicts applying it would meet, or cancelled.
pub fn capture(
    /// The world.
    world: World,
) -> CaptureState {
}

/// Stop a capture without taking anything.
pub fn cancelCapture(
    /// The world.
    world: World,
) {
}

/// Apply what the capture took: og.input.rebind with its slot and binding.
#[og::returns("Refused when no capture is done.")]
pub fn applyCapture(
    /// The world.
    world: World,
    /// What to do with a conflict; omitted is refuse.
    #[og::optional]
    policy: ConflictPolicy,
) -> Result<RebindAnswer> {
}

/// An action's prompt glyph: its first binding on the device (the device used last when omitted); a composite's in one (the text `W A S D`, without an icon). Null for an unknown action or one with no binding on that device.
pub fn glyph(
    /// The world.
    world: World,
    /// The action.
    action: String,
    /// The device; omitted is the one used last.
    #[og::optional]
    device: InputDevice,
) -> Option<InputGlyph> {
}

/// An action's first binding on the device, one glyph per control (a composite's parts in prompt order: up, left, down, right; negative, positive). Empty for an unknown action or one with no binding there.
pub fn glyphs(
    /// The world.
    world: World,
    /// The action.
    action: String,
    /// The device; omitted is the one used last.
    #[og::optional]
    device: InputDevice,
) -> List<InputGlyph> {
}

/// A control's glyph (what a capture took, before it is applied). Null for a name that names no control.
pub fn controlGlyph(
    /// The control.
    control: String,
    /// The device it is drawn for (a pad's family); omitted is xbox for a pad control.
    #[og::optional]
    device: InputDevice,
) -> Option<InputGlyph> {
}

/// The device the player used last: a key or the mouse, a pad (its family), or a touch. Prompts follow it live.
pub fn device(
    /// The world.
    world: World,
) -> InputDevice {
}

/// A pad's family (Xbox, PlayStation, Switch or a generic pad), from its vendor id, else the name its mapping gives. Null for a pad that is not connected.
pub fn padDevice(
    /// The world.
    world: World,
    /// The pad, 0 to 7.
    pad: u32,
) -> Option<InputDevice> {
}

/// A pad's dead zones (or every pad's): the player's setting, kept by og.input.saveBindings.
#[og::aliases("controller dead zone, stick deadzone, gamepad drift, trigger dead zone")]
pub fn setDeadzones(
    /// The world.
    world: World,
    /// The pad and its dead zones.
    desc: DeadzoneDesc,
) -> Result<Void> {
}

/// Set the player's sensitivity and inversion of an axis action on a device class (SensitivityDesc): applied from the next tick's actions, kept by og.input.saveBindings.
#[og::returns("Refused for an unknown action, a button action, or a scale that is not above 0.")]
pub fn setSensitivity(
    /// The world.
    world: World,
    /// The action, the device class, the scale and the inversions.
    desc: SensitivityDesc,
) -> Result<Void> {
}

/// An action's sensitivity on a device class (the device used last when omitted): the player's, else scale 1 and nothing inverted.
pub fn sensitivity(
    /// The world.
    world: World,
    /// The action.
    action: String,
    /// The device class; omitted is the one used last.
    #[og::optional]
    device: InputDevice,
) -> SensitivityDesc {
}

/// Set the keys the player's keyboard layout prints, for glyphs: bindings still name physical keys (KeyboardEvent.code), so only their glyphs change (Z Q S D on AZERTY). The web shell sets it; empty is the US layout (native runs). The host's, one for the page: no world state.
pub fn setKeyboardLayout(
    /// Each key's printed label, in place of the last list.
    labels: List<KeyLabel>,
) {
}

/// The keys the layout prints as og.input.setKeyboardLayout last set them, sorted by code (empty: the US layout).
pub fn keyboardLayout() -> List<KeyLabel> {}

/// Set how the host reads the mouse (MouseDesc: raw input). Host only, never world state; fields left out keep their values.
#[og::returns("Refused for a world that is not alive.")]
pub fn setMouse(
    /// The world.
    world: World,
    /// The settings.
    desc: MouseDesc,
) -> Result<Void> {
}

/// How the host reads the mouse: raw input asked for, granted or refused by the browser.
pub fn mouse(
    /// The world.
    world: World,
) -> MouseInfo {
}

/// Rumble a pad (or every connected pad): the web shell plays it on the pad's vibration actuator. Output only: it never feeds back into the simulation, and a native run records it in the frame answer's `rumble`.
#[og::aliases(
    "vibration, vibrate, haptics, force feedback, gamepad motors, Unity Gamepad.SetMotorSpeeds, Godot Input.start_joy_vibration"
)]
#[og::returns("Refused for a pad outside -1 to 7 or a value that is not finite.")]
pub fn rumble(
    /// The world.
    world: World,
    /// The pad, the motors and how long.
    desc: RumbleDesc,
) -> Result<Void> {
}

/// A gamepad button in the W3C standard mapping, in its index order (a is button 0).
pub enum GamepadButton {
    /// The bottom face button (A, Cross).
    a,
    /// The right face button (B, Circle).
    b,
    /// The left face button (X, Square).
    x,
    /// The top face button (Y, Triangle).
    y,
    /// The left shoulder button.
    leftBumper,
    /// The right shoulder button.
    rightBumper,
    /// The left trigger, as a button (its analog value is the leftTrigger axis).
    leftTrigger,
    /// The right trigger, as a button.
    rightTrigger,
    /// Back, Select or View.
    back,
    /// Start, Options or Menu.
    start,
    /// The left stick clicked in.
    leftStick,
    /// The right stick clicked in.
    rightStick,
    /// The d-pad's up.
    up,
    /// The d-pad's down.
    down,
    /// The d-pad's left.
    left,
    /// The d-pad's right.
    right,
    /// The home or guide button.
    home,
}

/// An analog input of a gamepad.
pub enum GamepadAxis {
    /// The left stick's x, -1 (left) to 1 (right).
    leftX,
    /// The left stick's y, -1 (up) to 1 (down), as the Gamepad API reports it.
    leftY,
    /// The right stick's x.
    rightX,
    /// The right stick's y, down positive.
    rightY,
    /// The left trigger, 0 to 1.
    leftTrigger,
    /// The right trigger, 0 to 1.
    rightTrigger,
}

/// What an injected key event does.
pub enum KeyAction {
    /// Down, then up on the next tick.
    press,
    /// Held down until an up.
    down,
    /// Let go.
    up,
}

/// What an injected pointer event does.
pub enum PointerAction {
    /// Down, then up on the next tick, at the point.
    click,
    /// A move to the point.
    r#move,
    /// A press at the point.
    down,
    /// A release at the point.
    up,
}

/// A physical pointer button; `none` is a hover move.
pub enum PointerButton {
    /// No button.
    none,
    /// The primary button, or a touch.
    left,
    /// The middle button.
    middle,
    /// The secondary button.
    right,
}

/// Modifier keys held during a key event.
pub struct Modifiers {
    /// Alt or Option.
    pub alt: bool,
    /// Control.
    pub control: bool,
    /// Command on macOS, the Windows key on Windows.
    pub platform: bool,
    /// Shift.
    pub shift: bool,
}

/// A key event. `key` names the physical key as KeyboardEvent.code does: ArrowRight, Space, KeyA.
pub struct KeyInput {
    /// The physical key code.
    pub key: String,
    /// Press, down or up.
    pub action: KeyAction,
    /// Held modifiers; omitted means none.
    #[og::optional]
    pub modifiers: Modifiers,
    /// When it happened, in ticks from the start of the tick that reads it (-1 to 1; omitted is 0): the KeyDown, KeyUp, PointerDown or PointerUp it raises carry it.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::optional]
    pub at: f32,
}

/// A pointer event at a point in CSS pixels of the play surface.
pub struct PointerInput {
    /// Click, move, down or up.
    pub action: PointerAction,
    /// Horizontal position.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position.
    #[og::unit(cssPx)]
    pub y: f32,
    /// The button; `none` for a hover move.
    pub button: PointerButton,
    /// Which pointer: 0 the primary one (the mouse, the first touch), 1 to 4 further touches held at the same time. Omitted is 0.
    #[og::max(4)]
    #[og::optional]
    pub id: u32,
    /// When it happened, in ticks from the start of the tick that reads it (-1 to 1; omitted is 0): the KeyDown, KeyUp, PointerDown or PointerUp it raises carry it.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::optional]
    pub at: f32,
    /// The mouse's relative movement since its last event (the browser's movementX), which keeps coming while the pointer is locked and x, y stand still: og.Pointers.movement sums pointer 0's over the tick for mouse-look. Omitted is 0.
    #[og::unit(cssPx)]
    #[og::optional]
    pub movementX: f32,
    /// The relative vertical movement (movementY, down positive). Omitted is 0.
    #[og::unit(cssPx)]
    #[og::optional]
    pub movementY: f32,
}

/// The host reports whether the pointer is locked to the play surface now: the web shell sends one from the page's pointerlockchange, and a playtest can send its own; og.PointerLock.locked follows it.
pub struct PointerLockReport {
    /// Locked now (true) or unlocked (false).
    pub locked: bool,
}

/// The order a raw pad's buttons and axes follow: who listed them, so og-input knows which mapping reads it.
pub enum GamepadLayout {
    /// The W3C standard layout already (a browser's `mapping: "standard"`).
    standard,
    /// A browser's own order for a pad it does not map (its hat as two axes).
    web,
    /// Linux evdev, as SDL numbers it.
    linux,
    /// DirectInput or raw HID on Windows, as SDL numbers it.
    windows,
    /// IOKit HID on macOS, as SDL numbers it.
    macos,
    /// Windows.Gaming.Input's Gamepad: West, South, East, North, the bumpers, View, Menu, the stick presses, the d-pad up, right, down, left; left x, y, right x, the triggers, right y.
    xinput,
}

/// A gamepad's raw state, whole: the host sends one whenever a pad changes, and a playtest can send its own. og-input maps it to og.Gamepad's standard layout through SDL_GameControllerDB mappings.
pub struct GamepadInput {
    /// Which pad, 0 to 7; omitted is 0. A host keeps a pad's slot while it is connected.
    #[og::max(7)]
    #[og::optional]
    pub pad: u32,
    /// Whether the pad is connected (omitted is true); a disconnected pad holds nothing.
    #[og::optional]
    pub connected: bool,
    /// The order its buttons and axes follow (omitted is standard).
    #[og::optional]
    pub layout: GamepadLayout,
    /// Its SDL GUID, 32 hex digits (bus, CRC, vendor, product and version, little-endian): which mapping reads it and its family. Omitted is none.
    #[og::optional]
    pub guid: String,
    /// Each raw button's value, 0 to 1, up to 24 (omitted is none). In the standard layout these are GamepadButton's, the triggers' analog values at 6 and 7.
    #[og::optional]
    pub buttons: List<f32>,
    /// Each raw axis, -1 to 1, up to 8; missing values are 0. In the standard layout: left stick x, y, right stick x, y, y down.
    #[og::optional]
    pub axes: List<f32>,
    /// Hat 0's held directions: 1 up, 2 right, 4 down, 8 left (omitted is none).
    #[og::max(15)]
    #[og::optional]
    pub hat: u32,
}

/// A wheel or trackpad scroll at a point.
pub struct WheelInput {
    /// Horizontal position.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position.
    #[og::unit(cssPx)]
    pub y: f32,
    /// Horizontal scroll amount, as the browser's deltaX: positive scrolls right.
    #[og::unit(cssPx)]
    pub deltaX: f32,
    /// Vertical scroll amount, as the browser's deltaY: positive scrolls down (the wheel rolled towards the player).
    #[og::unit(cssPx)]
    pub deltaY: f32,
}

/// Typed or composed text: what the page's `beforeinput` inserted (a key's character, a paste, an input method's commit), or with `composing` an input method's composition so far. Raises TextInput events; the UI's focused text field takes them.
pub struct TextEntry {
    /// The text.
    pub text: String,
    /// An input method's composition, not yet committed: it replaces the composition before it, and empty ends it. Omitted is false: committed text.
    #[og::optional]
    pub composing: bool,
}

/// What an assistive technology asks of a UI control.
pub enum A11yActionKind {
    /// Move the UI's focus to it (with the focus ring).
    focus,
    /// Activate it and focus it. With hold-to-confirm, start its timed hold; release or moving focus away cancels before completion. A text control only takes focus.
    activate,
    /// Step an adjustable control (a slider, a stepper) up.
    increment,
    /// Step an adjustable control down.
    decrement,
    /// Call one of the agent actions the control's primitive publishes (`name`, from definePrimitive's `agent.actions`) with `value`, as a person using it would; `set` on a text field replaces its text. The probe's semantic actions (uiAct) send it; the page never does.
    agent,
    /// Cancel a timed hold started by assistive activation; never releases a physical pointer or confirm key.
    release,
}

/// A screen reader's request on a UI control: the web shell's accessibility mirror sends it when a reader focuses, activates or adjusts a mirrored node, a native window sends it for the platform's reader, and the probe's uiAct sends it for an agent. Raises an A11yAction event; the UI acts on it at the start of the next frame.
pub struct A11yRequest {
    /// What is asked.
    pub action: A11yActionKind,
    /// The node's id in the UI's accessibility tree, as text.
    pub path: String,
    /// An `agent` request's action (`set`, `select`), at most 255 bytes; required for `agent` and refused for the others.
    #[og::optional]
    pub name: String,
    /// An `agent` request's argument as text (`40`, `High`, `true`), at most 255 bytes.
    #[og::optional]
    pub value: String,
}

/// One input event in the game's own vocabulary, as the probe's input() and playtest scripts carry it.
#[og::union(tag = "kind")]
pub enum InjectedInput {
    /// A key event.
    key(KeyInput),
    /// A pointer event.
    pointer(PointerInput),
    /// A wheel event.
    wheel(WheelInput),
    /// A gamepad's state.
    gamepad(GamepadInput),
    /// Typed or composed text.
    text(TextEntry),
    /// A screen reader's request on a UI control.
    a11y(A11yRequest),
    /// The host's word on the pointer lock (og.PointerLock.locked).
    pointerLock(PointerLockReport),
}

/// The input state at the start of this tick (og-input's og.Input). Edges (justPressed, justReleased) last exactly one tick; read the state through the methods.
/// Key sets are 128 bits over og-input's KEY_CODES (KeyboardEvent.code names): code i is bit i % 32 of word i / 32. Button masks: left 1, middle 2, right 4.
#[og::resource]
pub struct Input {
    #[og::group("Pointer")]
    /// The pointer position.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub pointer: Vector2,
    /// Whether a pointer event has placed the pointer over the play surface.
    #[og::readonly]
    pub pointerInside: bool,
    /// Scroll accumulated during this tick, the browser's wheel deltas summed: x positive scrolls right, y positive scrolls down (the wheel rolled towards the player). An action's `wheel.y` control reads it the other way up, in notches.
    #[og::unit(cssPx)]
    #[og::readonly]
    pub wheel: Vector2,
    /// Held pointer buttons, as a mask.
    #[og::readonly]
    pub buttons: u32,
    /// Buttons that went down this tick.
    #[og::readonly]
    pub buttonsJustPressed: u32,
    /// Buttons that went up this tick.
    #[og::readonly]
    pub buttonsJustReleased: u32,
    /// Buttons a click releases at the end of the next tick.
    #[og::readonly]
    pub buttonsReleaseNext: u32,
    #[og::group("Keys held")]
    /// Held keys, word 0: codes 0 to 31 of KEY_CODES.
    #[og::readonly]
    pub keys0: u32,
    /// Held keys, word 1: codes 32 to 63 of KEY_CODES.
    #[og::readonly]
    pub keys1: u32,
    /// Held keys, word 2: codes 64 to 95 of KEY_CODES.
    #[og::readonly]
    pub keys2: u32,
    /// Held keys, word 3: codes 96 to 127 of KEY_CODES.
    #[og::readonly]
    pub keys3: u32,
    #[og::group("Keys that went down this tick")]
    /// Keys that went down this tick, word 0: codes 0 to 31 of KEY_CODES.
    #[og::readonly]
    pub justPressed0: u32,
    /// Keys that went down this tick, word 1: codes 32 to 63 of KEY_CODES.
    #[og::readonly]
    pub justPressed1: u32,
    /// Keys that went down this tick, word 2: codes 64 to 95 of KEY_CODES.
    #[og::readonly]
    pub justPressed2: u32,
    /// Keys that went down this tick, word 3: codes 96 to 127 of KEY_CODES.
    #[og::readonly]
    pub justPressed3: u32,
    #[og::group("Keys that went up this tick")]
    /// Keys that went up this tick, word 0: codes 0 to 31 of KEY_CODES.
    #[og::readonly]
    pub justReleased0: u32,
    /// Keys that went up this tick, word 1: codes 32 to 63 of KEY_CODES.
    #[og::readonly]
    pub justReleased1: u32,
    /// Keys that went up this tick, word 2: codes 64 to 95 of KEY_CODES.
    #[og::readonly]
    pub justReleased2: u32,
    /// Keys that went up this tick, word 3: codes 96 to 127 of KEY_CODES.
    #[og::readonly]
    pub justReleased3: u32,
    #[og::group("Keys a press releases next tick")]
    /// Keys a press releases at the end of the next tick, word 0: codes 0 to 31 of KEY_CODES.
    #[og::readonly]
    pub releaseNext0: u32,
    /// Keys a press releases at the end of the next tick, word 1: codes 32 to 63 of KEY_CODES.
    #[og::readonly]
    pub releaseNext1: u32,
    /// Keys a press releases at the end of the next tick, word 2: codes 64 to 95 of KEY_CODES.
    #[og::readonly]
    pub releaseNext2: u32,
    /// Keys a press releases at the end of the next tick, word 3: codes 96 to 127 of KEY_CODES.
    #[og::readonly]
    pub releaseNext3: u32,
}

impl Input {
    /// Whether a key is down.
    pub fn down(
        /// A KeyboardEvent.code name, such as KeyW or Space.
        key: String,
    ) -> bool {
    }
    /// Whether a key went down this tick.
    pub fn justPressed(
        /// A KeyboardEvent.code name.
        key: String,
    ) -> bool {
    }
    /// Whether a key went up this tick.
    pub fn justReleased(
        /// A KeyboardEvent.code name.
        key: String,
    ) -> bool {
    }
    /// -1, 0 or 1 from two keys, such as `axis("KeyA", "KeyD")`.
    pub fn axis(
        /// The key for -1.
        negative: String,
        /// The key for +1.
        positive: String,
    ) -> f32 {
    }
    /// A 2D axis from four keys, such as `axis2("KeyA", "KeyD", "KeyS", "KeyW")`: each component -1, 0 or 1.
    pub fn axis2(
        /// The key for x = -1.
        left: String,
        /// The key for x = +1.
        right: String,
        /// The key for y = -1.
        down: String,
        /// The key for y = +1.
        up: String,
    ) -> Vector2 {
    }
    /// Whether a pointer button is down.
    pub fn buttonDown(
        /// The button.
        button: PointerButton,
    ) -> bool {
    }
    /// Whether a pointer button went down this tick.
    pub fn buttonJustPressed(
        /// The button.
        button: PointerButton,
    ) -> bool {
    }
    /// Whether a pointer button went up this tick.
    pub fn buttonJustReleased(
        /// The button.
        button: PointerButton,
    ) -> bool {
    }
}

/// Every pointer on the play surface at once, at the start of this tick (og-input's og.Pointers): a touch stick and a touch button can be held together. Pointer 0 is og.Input's pointer; ids 1 to 4 are further touches, in the order they landed (the lowest free id).
/// Edges last exactly one tick, as og.Input's do. Masks are bit `id`; read them through the methods.
#[og::resource]
pub struct Pointers {
    /// Pointers held down, as a mask.
    #[og::readonly]
    pub heldMask: u32,
    /// Pointers that went down this tick.
    #[og::readonly]
    pub justPressedMask: u32,
    /// Pointers that went up this tick.
    #[og::readonly]
    pub justReleasedMask: u32,
    /// Pointers a click releases at the end of the next tick.
    #[og::readonly]
    pub releaseNextMask: u32,
    /// Where pointer 0 is.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub position0: Vector2,
    /// Where pointer 1 is.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub position1: Vector2,
    /// Where pointer 2 is.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub position2: Vector2,
    /// Where pointer 3 is.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub position3: Vector2,
    /// Where pointer 4 is.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub position4: Vector2,
    /// Where pointer 0 went down.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub start0: Vector2,
    /// Where pointer 1 went down.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub start1: Vector2,
    /// Where pointer 2 went down.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub start2: Vector2,
    /// Where pointer 3 went down.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub start3: Vector2,
    /// Where pointer 4 went down.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub start4: Vector2,
    /// The mouse's relative movement this tick: the sum of pointer 0's movementX, movementY since the last tick (y down), zero again when the tick ends. It keeps coming while the pointer is locked (og.PointerLock) and the position stands still; headless, only injected movementX/Y moves it.
    #[og::unit(cssPx)]
    #[og::readonly]
    pub movement: Vector2,
}

impl Pointers {
    /// Whether a pointer is down.
    pub fn down(
        /// The pointer, 0 to 4.
        id: u32,
    ) -> bool {
    }
    /// Whether a pointer went down this tick.
    pub fn justPressed(
        /// The pointer, 0 to 4.
        id: u32,
    ) -> bool {
    }
    /// Whether a pointer went up this tick.
    pub fn justReleased(
        /// The pointer, 0 to 4.
        id: u32,
    ) -> bool {
    }
    /// Where a pointer is, in CSS pixels.
    pub fn position(
        /// The pointer, 0 to 4.
        id: u32,
    ) -> Vector2 {
    }
    /// Where a pointer went down, in CSS pixels: a touch control claims the pointers that started on it.
    pub fn start(
        /// The pointer, 0 to 4.
        id: u32,
    ) -> Vector2 {
    }
    /// How many pointers are held.
    pub fn count() -> u32 {}
}

/// Pointer lock for mouse-look (a first- or third-person camera turned by the mouse), as browser games ask for it with requestPointerLock: the game sets `wanted` (a system that writes og.PointerLock), the host hides the cursor and locks the pointer to the play surface, and og.Pointers.movement carries the mouse's movement each tick. Off by default.
/// While locked, og.Input.pointer and og.Pointers' positions stand still and the mouse's buttons still press. `locked` is the host's session state: a restore keeps it, lockstep peers do not compare it.
#[og::resource]
pub struct PointerLock {
    /// The game wants the pointer locked and the cursor hidden.
    pub wanted: bool,
    /// The pointer is locked now, as the host last reported it (the player's Escape releases it while `wanted` stays true; headless runs stay unlocked unless a script injects a pointerLock report).
    #[og::readonly]
    pub locked: bool,
}

/// Up to eight gamepads at the start of this tick (og-input's og.Gamepad), in the W3C standard layout. A pad is world state and replays.
/// Button masks are bit `GamepadButton` index per pad; edges last exactly one tick, and a press and a release between two ticks leave both edges set. Read them through the methods. Pads are in the W3C standard layout, mapped from what the host sent; sticks and triggers are past no dead zone: dead zones are the actions' (og.input.setDeadzones). `devices` holds each pad's family (og.input.padDevice).
#[og::resource]
pub struct Gamepad {
    #[og::group("Pads")]
    /// Connected pads: bit `pad`.
    #[og::readonly]
    pub connectedMask: u32,
    /// Each pad's family, four bits per pad (pad p at bit 4p): an InputDevice index (1 xbox, 2 playstation, 3 switch, 4 gamepad), 0 for a pad not connected.
    #[og::readonly]
    pub devices: u32,
    #[og::group("Buttons held")]
    /// Held buttons of pad 0.
    #[og::readonly]
    pub buttons0: u32,
    /// Held buttons of pad 1.
    #[og::readonly]
    pub buttons1: u32,
    /// Held buttons of pad 2.
    #[og::readonly]
    pub buttons2: u32,
    /// Held buttons of pad 3.
    #[og::readonly]
    pub buttons3: u32,
    /// Held buttons of pad 4.
    #[og::readonly]
    pub buttons4: u32,
    /// Held buttons of pad 5.
    #[og::readonly]
    pub buttons5: u32,
    /// Held buttons of pad 6.
    #[og::readonly]
    pub buttons6: u32,
    /// Held buttons of pad 7.
    #[og::readonly]
    pub buttons7: u32,
    #[og::group("Went down this tick")]
    /// Buttons of pad 0 that went down this tick.
    #[og::readonly]
    pub justPressed0: u32,
    /// Buttons of pad 1 that went down this tick.
    #[og::readonly]
    pub justPressed1: u32,
    /// Buttons of pad 2 that went down this tick.
    #[og::readonly]
    pub justPressed2: u32,
    /// Buttons of pad 3 that went down this tick.
    #[og::readonly]
    pub justPressed3: u32,
    /// Buttons of pad 4 that went down this tick.
    #[og::readonly]
    pub justPressed4: u32,
    /// Buttons of pad 5 that went down this tick.
    #[og::readonly]
    pub justPressed5: u32,
    /// Buttons of pad 6 that went down this tick.
    #[og::readonly]
    pub justPressed6: u32,
    /// Buttons of pad 7 that went down this tick.
    #[og::readonly]
    pub justPressed7: u32,
    #[og::group("Went up this tick")]
    /// Buttons of pad 0 that went up this tick.
    #[og::readonly]
    pub justReleased0: u32,
    /// Buttons of pad 1 that went up this tick.
    #[og::readonly]
    pub justReleased1: u32,
    /// Buttons of pad 2 that went up this tick.
    #[og::readonly]
    pub justReleased2: u32,
    /// Buttons of pad 3 that went up this tick.
    #[og::readonly]
    pub justReleased3: u32,
    /// Buttons of pad 4 that went up this tick.
    #[og::readonly]
    pub justReleased4: u32,
    /// Buttons of pad 5 that went up this tick.
    #[og::readonly]
    pub justReleased5: u32,
    /// Buttons of pad 6 that went up this tick.
    #[og::readonly]
    pub justReleased6: u32,
    /// Buttons of pad 7 that went up this tick.
    #[og::readonly]
    pub justReleased7: u32,
    #[og::group("Left sticks")]
    /// The left stick of pad 0, -1 to 1, y down.
    #[og::readonly]
    pub leftStick0: Vector2,
    /// The left stick of pad 1, -1 to 1, y down.
    #[og::readonly]
    pub leftStick1: Vector2,
    /// The left stick of pad 2, -1 to 1, y down.
    #[og::readonly]
    pub leftStick2: Vector2,
    /// The left stick of pad 3, -1 to 1, y down.
    #[og::readonly]
    pub leftStick3: Vector2,
    /// The left stick of pad 4, -1 to 1, y down.
    #[og::readonly]
    pub leftStick4: Vector2,
    /// The left stick of pad 5, -1 to 1, y down.
    #[og::readonly]
    pub leftStick5: Vector2,
    /// The left stick of pad 6, -1 to 1, y down.
    #[og::readonly]
    pub leftStick6: Vector2,
    /// The left stick of pad 7, -1 to 1, y down.
    #[og::readonly]
    pub leftStick7: Vector2,
    #[og::group("Right sticks")]
    /// The right stick of pad 0, -1 to 1, y down.
    #[og::readonly]
    pub rightStick0: Vector2,
    /// The right stick of pad 1, -1 to 1, y down.
    #[og::readonly]
    pub rightStick1: Vector2,
    /// The right stick of pad 2, -1 to 1, y down.
    #[og::readonly]
    pub rightStick2: Vector2,
    /// The right stick of pad 3, -1 to 1, y down.
    #[og::readonly]
    pub rightStick3: Vector2,
    /// The right stick of pad 4, -1 to 1, y down.
    #[og::readonly]
    pub rightStick4: Vector2,
    /// The right stick of pad 5, -1 to 1, y down.
    #[og::readonly]
    pub rightStick5: Vector2,
    /// The right stick of pad 6, -1 to 1, y down.
    #[og::readonly]
    pub rightStick6: Vector2,
    /// The right stick of pad 7, -1 to 1, y down.
    #[og::readonly]
    pub rightStick7: Vector2,
    #[og::group("Triggers")]
    /// The left (x) and right (y) triggers of pad 0, 0 to 1.
    #[og::readonly]
    pub triggers0: Vector2,
    /// The left (x) and right (y) triggers of pad 1, 0 to 1.
    #[og::readonly]
    pub triggers1: Vector2,
    /// The left (x) and right (y) triggers of pad 2, 0 to 1.
    #[og::readonly]
    pub triggers2: Vector2,
    /// The left (x) and right (y) triggers of pad 3, 0 to 1.
    #[og::readonly]
    pub triggers3: Vector2,
    /// The left (x) and right (y) triggers of pad 4, 0 to 1.
    #[og::readonly]
    pub triggers4: Vector2,
    /// The left (x) and right (y) triggers of pad 5, 0 to 1.
    #[og::readonly]
    pub triggers5: Vector2,
    /// The left (x) and right (y) triggers of pad 6, 0 to 1.
    #[og::readonly]
    pub triggers6: Vector2,
    /// The left (x) and right (y) triggers of pad 7, 0 to 1.
    #[og::readonly]
    pub triggers7: Vector2,
}

impl Gamepad {
    /// Whether a pad is connected.
    pub fn connected(
        /// The pad, 0 to 7; omitted is 0.
        #[og::optional]
        pad: u32,
    ) -> bool {
    }
    /// Whether a button is down.
    pub fn down(
        /// The button.
        button: GamepadButton,
        /// The pad, 0 to 7; omitted is 0.
        #[og::optional]
        pad: u32,
    ) -> bool {
    }
    /// Whether a button went down this tick.
    pub fn justPressed(
        /// The button.
        button: GamepadButton,
        /// The pad, 0 to 7; omitted is 0.
        #[og::optional]
        pad: u32,
    ) -> bool {
    }
    /// Whether a button went up this tick.
    pub fn justReleased(
        /// The button.
        button: GamepadButton,
        /// The pad, 0 to 7; omitted is 0.
        #[og::optional]
        pad: u32,
    ) -> bool {
    }
    /// An analog input, raw: a stick's x or y (-1 to 1, y down) or a trigger (0 to 1). Actions read sticks past their dead zones and y up (og.input.defineAction).
    pub fn axis(
        /// Which input.
        axis: GamepadAxis,
        /// The pad, 0 to 7; omitted is 0.
        #[og::optional]
        pad: u32,
    ) -> f32 {
    }
}

/// A key went down (a down for a held key is a repeat and sets no edge). Input events are sent between ticks and read by the next tick's systems.
#[og::event]
pub struct KeyDown {
    /// The physical key code.
    pub key: String,
    /// Whether this is an auto-repeat.
    pub repeat: bool,
    /// When it happened, in ticks from the start of the tick that reads it, -1 to 1 (0 when the host gave no time): its world time is `time.elapsed + at * time.dt`. Part of the event, so a replay carries it.
    #[og::min(-1)]
    #[og::max(1)]
    pub at: f32,
}

/// Text typed or composed (an engine extension): the shell sends it from the page's `beforeinput` and composition events, the probe's `type:`, `compose:` and `commit:` from scripts. A text longer than 255 bytes arrives as several events in order. Key events still arrive for the keys; a text field types from these once a world has had one.
#[og::event]
pub struct TextInput {
    /// The text (whole characters).
    pub text: String,
    /// An input method's composition so far, not committed: it replaces the composition before it (empty ends it). False: committed text to insert.
    pub composing: bool,
    /// Continues the composition of the event before it (a composition longer than one event).
    pub more: bool,
}

/// A key went up.
#[og::event]
pub struct KeyUp {
    /// The physical key code.
    pub key: String,
    /// When it happened, in ticks from the start of the tick that reads it, -1 to 1 (0 when the host gave no time): its world time is `time.elapsed + at * time.dt`. Part of the event, so a replay carries it.
    #[og::min(-1)]
    #[og::max(1)]
    pub at: f32,
}

/// A pointer button went down (or a touch landed).
#[og::event]
pub struct PointerDown {
    /// Horizontal position in CSS pixels.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position in CSS pixels.
    #[og::unit(cssPx)]
    pub y: f32,
    /// The button.
    pub button: PointerButton,
    /// Which pointer: 0 the primary one, 1 to 4 further touches (og.Pointers).
    pub id: u32,
    /// When it happened, in ticks from the start of the tick that reads it, -1 to 1 (0 when the host gave no time): its world time is `time.elapsed + at * time.dt`. Part of the event, so a replay carries it.
    #[og::min(-1)]
    #[og::max(1)]
    pub at: f32,
}

/// A pointer button went up (or a touch lifted).
#[og::event]
pub struct PointerUp {
    /// Horizontal position in CSS pixels.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position in CSS pixels.
    #[og::unit(cssPx)]
    pub y: f32,
    /// The button.
    pub button: PointerButton,
    /// Which pointer: 0 the primary one, 1 to 4 further touches.
    pub id: u32,
    /// When it happened, in ticks from the start of the tick that reads it, -1 to 1 (0 when the host gave no time): its world time is `time.elapsed + at * time.dt`. Part of the event, so a replay carries it.
    #[og::min(-1)]
    #[og::max(1)]
    pub at: f32,
}

/// A pointer moved.
#[og::event]
pub struct PointerMove {
    /// Horizontal position in CSS pixels.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position in CSS pixels.
    #[og::unit(cssPx)]
    pub y: f32,
    /// Which pointer: 0 the primary one, 1 to 4 further touches.
    pub id: u32,
    /// The relative movement this event carried (movementX), CSS pixels; 0 when the host gave none. While the pointer is locked x and y stand still and only this moves.
    #[og::unit(cssPx)]
    pub movementX: f32,
    /// The relative vertical movement (movementY, down positive), CSS pixels.
    #[og::unit(cssPx)]
    pub movementY: f32,
}

/// A wheel or trackpad scroll.
#[og::event]
pub struct Wheel {
    /// Horizontal scroll in CSS pixels: positive scrolls right.
    pub deltaX: f32,
    /// Vertical scroll in CSS pixels, as the browser's deltaY: positive scrolls down (the wheel rolled towards the player).
    pub deltaY: f32,
}

/// A screen reader's request on a UI control (an engine extension): the web shell's accessibility mirror or a native window sends it; the UI takes it at the start of the next frame. A path longer than 255 bytes is refused.
#[og::event]
pub struct A11yAction {
    /// What is asked.
    pub action: A11yActionKind,
    /// The node's id in the UI's accessibility tree, as text.
    pub path: String,
    /// An `agent` request's action; empty for the others.
    pub name: String,
    /// An `agent` request's argument as text; empty for none.
    pub value: String,
}
