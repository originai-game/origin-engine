//! The command channel: a script of steps, each run once the one before it is done, from `og play "action[:args];..."` (the game stays open between calls, its clock standing), `og run --commands`, a playtest or the probe's commands(). To play as a player would, say where to go and what to do there: `go:<where>` moves the player (GameDesc.go) and `play:<name>` is a way to play the game has itself (GameDesc.play).
//! Core actions ship with the engine; a module or a game registers more. Unknown actions warn and continue. Not in publish builds.
//! Outputs are relative to the output directory: an absolute path, a `..` component or a name starting with `.` (kept for the harness, such as a playtest's kept store) is refused. A file an earlier step of the script wrote is never overwritten: the later step's is written as `<stem>-2.<ext>` with a warning naming both steps.
#![og::module(commands, publish = false, core(CommandDesc))]

/// The actions the engine ships. Arguments follow the action, separated by `:`.
pub enum CoreAction {
    /// `screenshot[:path][:full|:N][:pass=final+<view>...]`: capture the next frame. `pass=` names what to draw of the same tick, each its own file `<stem>.<pass>.png`: `final` (the frame as played, the default), or a debug view (render.DebugView) in place of the lit image: `direct`, `ao`, `normals`, `clay`, ... Beside each frame `<stem>.shot.json` says what it is of: the pass, tick, seed, size, backend, engine build, camera, the inputs accepted by then and the world's hash. Without a renderer it writes nothing and logs, not as a warning, that the frame is unchecked.
    screenshot,
    /// `listen[:path][:seconds]`: write the last seconds of rendered audio as a WAV.
    listen,
    /// `touch_move_to:<ui id>`: move the pointer to a UI element. One the screen does not show fails the run.
    touch_move_to,
    /// `touch_move:x,y`: move the pointer to CSS pixel coordinates.
    touch_move,
    /// `touch_start`: press the pointer where it is. It is the mouse: `touch:1:down:<x,y | ui id>` is a finger, and only a finger makes the game show its touch controls.
    touch_start,
    /// `touch_end`: release the pointer.
    touch_end,
    /// `scroll:dx,dy`: scroll at the pointer.
    scroll,
    /// `touch:<id>:<down|move|up>:<x,y | ui id>`: a further touch (pointer 1 to 4) held while the pointer is busy elsewhere.
    touch,
    /// `gamepad:<a+b+...|->[@pad][:lx,ly[,rx,ry]][:lt,rt]`: set a pad's whole state (pad 0 unless `@1` to `@3` follows the buttons); `gamepad:off` disconnects it.
    gamepad,
    /// `intent:<Event>[:<fields as JSON>]`: send a gameplay intent through og.input.intent's recorded input path for the next tick, its fields from the JSON object and the rest at their defaults (`intent:Buy:{"item":3}`).
    intent,
    /// `key_down:[Mod+]<Key>`: hold a key by its code, with the modifiers named before it (`Shift+ArrowLeft`, `Meta+ArrowLeft` for Command, apart from Ctrl). A key already down when a screen turns its action's map on reads nothing until it is let go: after `ui:activate:#start`, `wait:0.1` first.
    key_down,
    /// `key_up:[Mod+]<Key>`: release a key, then the modifiers named before it.
    key_up,
    /// `type:<text>`: type text, two ticks per character: its key press and the character as typed text (input.TextInput); a character no key types is typed text alone. The text runs to the `;` exactly, trailing space included; after it a text field takes typed text only, so a bare key_down types nothing.
    r#type,
    /// `compose:<text>`: an input method's composition so far (input.TextInput composing); a focused text field shows it underlined at the caret, `compose:` with nothing ends it.
    compose,
    /// `commit:<text>`: an input method commits text; a focused text field inserts it and the composition ends.
    commit,
    /// `move_to_text:[=]text[@N]`: move the pointer to the UI element showing the text (exactly with `=`, the Nth with `@N`).
    move_to_text,
    /// `teleport:<entity>:x,y,z`: set an entity's position.
    teleport,
    /// `frame_entity:<entity>`: point the camera at an entity.
    frame_entity,
    /// `dump_world[:path]`: tables, systems and their matched counts.
    dump_world,
    /// `dump_entity:<name>[:path]`: one entity's components and transform, and `visible`: whether the main camera draws it and why (probe.Visibility).
    dump_entity,
    /// `dump_drawn[:path]`: what the main camera's cull keeps of the frame (probe.DrawnDump): every entity with something to draw, whether it is drawn and its reason code.
    dump_drawn,
    /// `dump_ui[:path]`: the UI tree with bounds, and `style`, the configured UI style's name (empty for the engine's default style).
    dump_ui,
    /// `set:<entity>.<component>.<field>=<value>` or `set:<Resource>.<field>=<value>` (the engine's by its whole name: `set:og.Camera.fov=40`): a Tune write through the schema: a number, `true` or `false` for a bool, `x,y,z` for a vector, an enum's variant name or its index; refused outside the field's FieldOptions min/max, never clamped.
    set,
    /// `get:<Resource>[.<field>]` or `get:<entity>[.<component>[.<field>[.<part>]]][:path]` (the engine's by their whole names: `get:og.Camera.fov`, `get:hero.og.Transform`): read through the schema as game code sees it (enums by variant name, og.Time whole, lights as drawn), logged and written as JSON to `get-<tick>.json` (more unnamed ones on one tick: `get-<tick>-2.json`, ...).
    get,
    /// `seed:<n>`: reseed the Rng resource.
    seed,
    /// `pause`: hold the clock; advance still steps.
    pause,
    /// `resume`: release the clock.
    resume,
    /// `advance:<ticks>`: take fixed steps, also with the clock held; the script's later steps run once it has stepped (`advance:300;screenshot` shoots tick 300).
    advance,
    /// `quit`: exit.
    quit,
    /// `describe[:path]`: write the frame as data (probe.Description): the visible entities with screen boxes, depth order and occlusion from the entity-id pass, what each secondary camera (og.CameraView, og.Mirror) shows from its own pass, the UI elements with rects and text, the camera.
    describe,
    /// `expect:<what>`: assert at this tick (probe.ExpectResult): `entity:`, `event:`, `ui:text:`, `region:`, `frame:`, `state:`, `timings:` or `audio:`. Failures warn and exit 1 in `og run --json`; frame/audio checks without a renderer/sink are unchecked.
    expect,
    /// `invariant:<what>`: check an expectation (any `expect:` form except `region`, `frame` and `audio`) after every tick: the first failing tick is an assertion violation with the tick and observed value, failing `og run --json` and playtests.
    invariant,
    /// `wait:<max seconds>:<what>`: hold the script's later steps until an expectation holds (any `expect:` form except `region`, `frame` and `audio`), checked at each tick's start, for at most the seconds given: `wait:5:state:ready==1;key_down:KeyE` presses the key the tick the game is ready. Recorded as an `expect:` is: one that runs out fails the run. `wait:<seconds>` alone lets that much simulation time pass.
    wait,
    /// `on:<what>=><step>`: run one step the first tick an expectation holds (the forms `wait` takes), while the script goes on: `on:state:depth>0=>screenshot:ford.png` before the steps that get there. Recorded as an `expect:` is: one that never held by the script's end fails the run.
    on,
    /// `replay:<file.input.json>`: give a game just opened exactly what a recording was given, each input on its tick (`og play --save <name>.input.json` writes one, a project path). While the simulation is the same it is the same run to the bit, so pictures of it compare a look before and after a change. In a game that plays otherwise since, `go` and `play` steps find their way anew; a recording does not.
    replay,
    /// `help`: list every action the channel knows, core and registered.
    help,
    /// `mouse_move:dx,dy`: move the mouse by relative CSS pixels (movementX/Y, summed in og.Pointers.movement: mouse-look) with the pointer's position held, as a locked pointer moves.
    mouse_move,
    /// `pointer_lock:<on|off>`: report the pointer locked or released (og.PointerLock.locked), as the web shell does from pointerlockchange; headless hosts never lock on their own.
    pointer_lock,
    /// `revert_prefab:<entity>[:<Component>[.<field>]]`: reset selected live fields to the cooked prefab's values in memory only; authored overrides and source files remain unchanged.
    revert_prefab,
    /// `ui:<action>:<selector>[:<value>]`: the probe's uiAct as a step (probe.UiActRequest): `ui:activate:button/Resume`, `ui:set:slider/Music volume:40`, `ui:drag:gridcell/Sword:gridcell/Slot 3`, `ui:act:#inv:sort`. A refusal names what the screen has instead and fails the run (`og run`, a playtest): wait for a screen that comes later (`wait:5:ui:text:Start`).
    ui,
}

/// A registered action. It runs at the start of the tick it was scheduled for.
#[og::callback]
pub fn CommandHandler(
    /// The world.
    world: World,
    /// The `:`-separated arguments after the action name.
    args: List<String>,
) {
}

/// How a registered action describes itself in `og run --help` and the wiki.
#[og::desc]
pub struct CommandDesc {
    /// The argument form, such as `<count>`.
    pub usage: String,
    /// One sentence on what it does.
    pub doc: String,
}

/// One parsed step of a command script.
pub struct CommandStep {
    /// The action name.
    pub action: String,
    /// The arguments.
    pub args: List<String>,
}

/// One action as help lists it.
pub struct CommandInfo {
    /// The action name.
    pub name: String,
    /// Its argument form, such as `screenshot[:path][:full|:N][:pass=final+<view>...]`.
    pub usage: String,
    /// One sentence on what it does.
    pub doc: String,
    /// Shipped with the engine (true) or registered by a module or a game.
    pub core: bool,
}

/// What scheduling a script did.
pub struct CommandsReport {
    /// Steps scheduled.
    pub scheduled: u32,
    /// The earliest tick the last step can run on.
    pub untilTick: u32,
    /// Unknown actions and other skipped steps, each naming the fix.
    pub warnings: List<String>,
}

/// Register an action into the command channel. GameDesc.commands does this for a game's own actions.
#[og::aliases("console command, cheat, debug command, dev console, cvar")]
#[og::custom]
#[og::returns("Refused for a name a core action or another registration already uses.")]
pub fn register(
    /// The action name, snake_case, such as `spawn_wave`.
    name: String,
    /// What it does.
    handler: CommandHandler,
    /// Its usage line and doc.
    desc: CommandDesc,
) -> Result<Void> {
}

/// Parse a script without scheduling it.
#[og::returns("The steps, or the first malformed step.")]
pub fn parse(
    /// `action[:args];...`: each step runs once the one before it is done.
    script: String,
) -> Result<List<CommandStep>> {
}

/// Every action the channel knows: core actions in CoreAction order, then registered ones by name.
pub fn help(
    /// The world whose channel is asked.
    world: World,
) -> List<CommandInfo> {
}

/// Schedule a script from the current tick, beside the ones that run; inside a system, from the next tick (it is checked at the call and scheduled at the tick boundary, so its unknown actions are logged as warnings then).
#[og::returns("The report, or the first malformed step.")]
pub fn schedule(
    /// The world.
    world: World,
    /// `action[:args];...`: each step runs once the one before it is done.
    script: String,
) -> Result<CommandsReport> {
}
