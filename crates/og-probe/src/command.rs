//! The command channel's grammar, registry entries, reports and outputs
//! Command-channel script grammar and registry. Execution lives on [`crate::Probe`].
//!
//! ```text
//! script := step (';' step)*            whitespace around steps is ignored, empty steps too
//! step   := action (':' arg)*           it runs once the step before it is done
//! action := [a-z_][a-z0-9_]*
//! arg    := any text; '\' escapes the next character, so '\:' and '\;' are literal
//! ```

use og_ecs::World;
use serde_json::{Value, json};
use std::fmt;
use std::rc::Rc;

/// One parsed step of a command script.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandStep {
    /// The simulation seconds from its script's start to the tick it ran
    /// on; 0 until it runs.
    pub at: f64,
    /// The action name.
    pub action: String,
    /// The `:`-separated arguments after the action name.
    pub args: Vec<String>,
}

impl CommandStep {
    /// Argument `i`, or the refusal that names `usage` when it is missing
    /// or empty.
    pub(crate) fn arg(&self, i: usize, usage: &str) -> Result<&str, String> {
        self.args
            .get(i)
            .map(String::as_str)
            .filter(|a| !a.is_empty())
            .ok_or_else(|| format!("missing argument; write `{usage}`"))
    }

    pub fn to_json(&self) -> Value {
        json!({"at": self.at, "action": self.action, "args": self.args})
    }
}

/// The step as a script writes it, but for its escapes.
impl fmt::Display for CommandStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.action)?;
        self.args.iter().try_for_each(|arg| write!(f, ":{arg}"))
    }
}

/// The first malformed step of a script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// The step's position, from 1.
    pub step: usize,
    /// The step as written.
    pub text: String,
    /// What is wrong and how to write it instead.
    pub reason: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "step {} ('{}'): {}", self.step, self.text, self.reason)
    }
}

impl std::error::Error for ParseError {}

fn is_action(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Actions whose last argument is typed text: kept to the `;` exactly.
const TEXT_ACTIONS: [&str; 3] = ["type", "compose", "commit"];

/// Each step of a script as it is written, its escapes kept.
pub fn texts(script: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut escaped = false;
    for c in script.chars() {
        if c == ';' && !escaped {
            out.push(String::new());
            continue;
        }
        escaped = c == '\\' && !escaped;
        out.last_mut().expect("a step").push(c);
    }
    out.retain(|s| !s.trim().is_empty());
    out.iter_mut().for_each(|s| *s = s.trim_start().to_owned());
    out
}

/// Parse a script without scheduling it.
pub fn parse(script: &str) -> Result<Vec<CommandStep>, ParseError> {
    // Split into steps and fields in one pass, honouring escapes.
    let mut raw: Vec<(String, Vec<String>)> = Vec::new();
    let mut text = String::new();
    let mut fields = vec![String::new()];
    let mut chars = script.chars();
    let flush =
        |text: &mut String, fields: &mut Vec<String>, raw: &mut Vec<(String, Vec<String>)>| {
            if !text.trim().is_empty() {
                raw.push((
                    text.trim().to_owned(),
                    std::mem::replace(fields, vec![String::new()]),
                ));
            } else {
                *fields = vec![String::new()];
            }
            text.clear();
        };
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                text.push(c);
                let literal = chars.next().unwrap_or('\\');
                text.push(literal);
                fields.last_mut().expect("a field").push(literal);
            }
            ';' => flush(&mut text, &mut fields, &mut raw),
            ':' => {
                text.push(c);
                fields.push(String::new());
            }
            _ => {
                text.push(c);
                fields.last_mut().expect("a field").push(c);
            }
        }
    }
    flush(&mut text, &mut fields, &mut raw);

    let mut steps = Vec::with_capacity(raw.len());
    for (index, (text, fields)) in raw.into_iter().enumerate() {
        let fail = |reason: String| ParseError {
            step: index + 1,
            text: text.clone(),
            reason,
        };
        let mut fields = fields.into_iter();
        let action = fields.next().unwrap_or_default();
        let action = action.trim().to_owned();
        if action.parse::<f64>().is_ok() {
            return Err(fail(
                "a step takes no time: it runs once the step before it is done; write `wait:<seconds>` between two steps for time to pass between them".into(),
            ));
        }
        if !is_action(&action) {
            return Err(fail(format!(
                "'{action}' is not an action name (snake_case, such as `dump_world`)"
            )));
        }
        let mut args: Vec<String> = fields.collect();
        if let Some(last) = args.last_mut() {
            // Spaces before the `;` are layout, except in the text a step
            // types (`type:`, `compose:`, `commit:`), which is taken up to
            // the `;` exactly: `type:Mei ` types the space. Trailing
            // white space with a line break in it is a script's layout.
            let end = last.trim_end().len();
            let layout = last[end..].contains(['\r', '\n']);
            if layout || !TEXT_ACTIONS.contains(&action.as_str()) {
                last.truncate(end);
            }
        }
        steps.push(CommandStep {
            at: 0.0,
            action,
            args,
        });
    }
    Ok(steps)
}

/// The script that runs each step at its seconds after the script's start,
/// those of one time in the order given: for a tool that lays steps out in
/// time. No step takes time itself (`type`, `advance`).
pub fn timeline(mut steps: Vec<(f64, String)>) -> String {
    steps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::with_capacity(steps.len() * 2);
    // In whole hundred-millionths of a second, so the waits add up to each
    // step's own time.
    let mut at = 0i64;
    for (seconds, step) in steps {
        let to = (seconds * 1e8).round() as i64;
        if to > at {
            out.push(format!("wait:{}", (to - at) as f64 / 1e8));
            at = to;
        }
        out.push(step);
    }
    out.join(";")
}

/// The fewest ticks from a script's start to its last step: its `wait`s for
/// time alone and what it types and advances.
pub fn least_ticks(steps: &[CommandStep], rate: u32) -> u64 {
    let arg = |s: &CommandStep| s.args.first().and_then(|a| a.trim().parse::<f64>().ok());
    let ticks: f64 = steps
        .iter()
        .map(|s| match s.action.as_str() {
            "wait" if s.args.len() == 1 => arg(s).unwrap_or(0.0) * f64::from(rate),
            "advance" => arg(s).unwrap_or(0.0),
            "type" => 2.0 * s.args.join(":").chars().count() as f64,
            _ => 0.0,
        })
        .sum();
    ticks.round() as u64
}

/// How a registered action describes itself in `help` and `og run --help`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandDesc {
    /// The argument form, such as `<count>`.
    pub usage: String,
    /// One sentence on what it does.
    pub doc: String,
}

/// A registered action: it runs at the start of the tick it was scheduled
/// for with the world and its arguments. `Err` is a warning in the log; the
/// script continues.
pub type CommandHandler = Rc<dyn Fn(&mut World, &[String]) -> Result<(), String>>;

/// A registered dump: it answers JSON for the world as of its tick, which
/// the probe writes as an output like `dump_entity`'s (see
/// [`crate::Probe::register_dump`]).
pub type DumpHandler = Rc<dyn Fn(&World, &[String]) -> Result<serde_json::Value, String>>;

/// Actions an engine module asks for from inside a tick (an AI's game
/// command), run at the start of the next tick before its scheduled steps.
/// Cloning shares it.
#[derive(Clone, Debug, Default)]
pub struct Inbox(std::sync::Arc<std::sync::Mutex<Vec<Queued>>>);

/// An action and its arguments, waiting in an [`Inbox`].
type Queued = (String, Vec<String>);

impl Inbox {
    /// Queues `action` with `args` for the next tick's start.
    pub fn push(&self, action: impl Into<String>, args: Vec<String>) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((action.into(), args));
    }

    pub(crate) fn take(&self) -> Vec<Queued> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Puts back, ahead of anything queued since, actions taken and not run.
    pub(crate) fn requeue(&self, actions: Vec<Queued>) {
        if !actions.is_empty() {
            let mut queued = self.0.lock().unwrap_or_else(|e| e.into_inner());
            queued.splice(0..0, actions);
        }
    }
}

/// One action as `help` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandInfo {
    pub name: String,
    /// `screenshot[:path][:full|:N]`.
    pub usage: String,
    pub doc: String,
    /// Shipped with the engine (true) or registered by a module or game.
    pub core: bool,
}

impl CommandInfo {
    pub fn to_json(&self) -> Value {
        json!({"name": self.name, "usage": self.usage, "doc": self.doc, "core": self.core})
    }
}

/// The steps that play the game as its player would, which the runtime
/// registers: name, usage, doc.
pub const PLAYERS: [(&str, &str, &str); 2] = [
    (
        "go",
        "go:<an entity's name | x,z | road:<ford | bridge | end | metres along it>>",
        "play the entity GameDesc.go names there, with the player's own actions: a car along the terrain's road, a walker round what stands in its way. It fails, saying where it stopped and what is ahead, when it gets no nearer for 8 seconds",
    ),
    (
        "play",
        "play:<name>[:args]",
        "play the game by one of its own GameDesc.play functions until it is done",
    ),
];

/// The actions the engine ships: name, usage, doc (IDL
/// `commands.CoreAction`, plus `help`).
pub const CORE_ACTIONS: &[(&str, &str, &str)] = &[
    (
        "screenshot",
        "screenshot[:path][:full|:N][:pass=final+<view>...]",
        "Capture the frame at this tick: the render target's size, `full` the same, `N` a long edge of N pixels. `pass=` names what to draw of the same tick, each its own file `<stem>.<pass>.png`: `final` (the default), or a debug view (render.DebugView) in place of the lit image: `direct`, `ao`, `normals`, `clay`, ... `<stem>.shot.json` beside each frame says what it is of.",
    ),
    (
        "touch_move_to",
        "touch_move_to:<ui id>",
        "Move the pointer to the centre of a UI element by its id, or a `Parent/Child` path of ids. An id the screen does not show fails the run.",
    ),
    (
        "touch_move",
        "touch_move:x,y",
        "Move the pointer to CSS pixel coordinates.",
    ),
    (
        "touch_start",
        "touch_start",
        "Press the pointer (left button) where it is.",
    ),
    ("touch_end", "touch_end", "Release the pointer where it is."),
    (
        "scroll",
        "scroll:dx,dy",
        "Scroll at the pointer by CSS pixels.",
    ),
    (
        "touch",
        "touch:<id>:<down|move|up>:<x,y | ui id>",
        "A further touch (pointer 1 to 4, og.Pointers) while the pointer is held elsewhere: press, move or lift it at CSS pixel coordinates or a UI element's centre. An element the screen does not show fails the run.",
    ),
    (
        "gamepad",
        "gamepad:<a+b+...|->[@pad][:lx,ly[,rx,ry]][:lt,rt]",
        "Set a pad's whole state (og.Gamepad; pad 0 unless `@1` to `@3` follows the buttons): the standard buttons held, joined by `+` (`-` none), the stick axes (y down) and the triggers; `gamepad:off` disconnects it (`gamepad:off@2` pad 2).",
    ),
    (
        "intent",
        "intent:<Event>[:<fields as JSON>]",
        "Send a gameplay intent (og.input.intent's recorded input path) for the next tick: the event's fields as a JSON object, the ones left out at their defaults.",
    ),
    (
        "key_down",
        "key_down:[Mod+]<Key>",
        "Hold a key by its KeyboardEvent.code, such as `KeyW` or `Space`, with the modifiers named before it held too (`Shift+ArrowLeft`, `Meta+ArrowLeft` for Command, `Ctrl+Shift+KeyZ`; Shift, Ctrl, Alt or Option, Meta or Cmd). A key already down when a screen turns its action's map on reads nothing until it is let go: after `ui:activate:#start`, `wait:0.1` first.",
    ),
    (
        "key_up",
        "key_up:[Mod+]<Key>",
        "Release a key, then the modifiers named before it.",
    ),
    (
        "type",
        "type:<text>",
        "Type text, two ticks per character: its key press (Shift for capitals and symbols) and the character as typed text (og.TextInput); a character no key types (é, 中) is typed text alone. The text runs to the `;` exactly, a trailing space included (`\\;` types a semicolon). From then on a text field takes typed text only: a bare key_down after it types nothing.",
    ),
    (
        "compose",
        "compose:<text>",
        "An input method's composition so far (og.TextInput with composing): a focused text field shows it underlined at the caret; `compose:` with nothing ends it without a commit.",
    ),
    (
        "commit",
        "commit:<text>",
        "An input method commits text (og.TextInput): a focused text field inserts it at the caret and the composition ends.",
    ),
    (
        "move_to_text",
        "move_to_text:[=]text[@N]",
        "Move the pointer to the UI element showing the text: a substring, exactly with `=`, the Nth match (0-based, negative from the end) with `@N`; topmost first. A text the screen does not show fails the run.",
    ),
    (
        "teleport",
        "teleport:<entity>:x,y[,z]",
        "Set an entity's Transform.position.",
    ),
    (
        "frame_entity",
        "frame_entity:<entity>",
        "Turn the Camera resource to look at an entity's Transform.position.",
    ),
    (
        "dump_world",
        "dump_world[:path]",
        "Write the world dump: archetype tables, systems and their matched counts, resources.",
    ),
    (
        "dump_entity",
        "dump_entity:<entity>[:path]",
        "Write one entity's dump: its components with every field, and its transform.",
    ),
    (
        "dump_drawn",
        "dump_drawn[:path]",
        "Write what the main camera's cull keeps of the frame: every entity with something to draw, whether it is drawn and its reason code (`drawn`, `hlod`, `hidden`, `loading`, `layer`, `outside_view`, `occluded`, `fading_in`, `no_cull`, `untracked`), with its drawables drawn and culled. `no_cull` says why the frame has no cull record (no renderer, the readback not landed): whether it shows is not known.",
    ),
    (
        "dump_ui",
        "dump_ui[:layers|motion][:path]",
        "Write the UI tree with bounds; `layers` writes the layer stack alone, `motion` the elements in visual states or animating alone.",
    ),
    (
        "set",
        "set:<entity>.<component>.<field>=<value> | set:<Resource>.<field>=<value>",
        "Write one field of a component or a resource through the schema, the engine's by its whole name (`set:og.Camera.fov=40`); a number, `true`/`false` for a bool, vectors as `x,y,z`; refused outside the field's min/max, never clamped.",
    ),
    (
        "get",
        "get:<Resource>[.<field>] | get:<entity>[.<component>[.<field>[.<part>]]][:path]",
        "Read a resource, an entity, a component or one field, the engine's by its whole name (`get:og.Camera.fov`, `get:hero.og.Transform`), as game code sees it (og.Time whole, a light og.DayNight drives as drawn): logged and written as JSON (`get-<tick>.json`, then `get-<tick>-2.json`, ... on one tick).",
    ),
    ("seed", "seed:<n>", "Reseed the world's Rng resource."),
    ("pause", "pause", "Hold the clock; advance still steps."),
    ("resume", "resume", "Release the clock."),
    (
        "advance",
        "advance:<ticks>",
        "Take fixed steps now (at most 3600), also with the clock held; the script's later steps run once it has stepped.",
    ),
    (
        "listen",
        "listen[:path][:seconds]",
        "Write the last seconds (default 1, at most 2) of audio the host's mixer rendered as a 16-bit stereo WAV.",
    ),
    (
        "describe",
        "describe[:path]",
        "Write the frame as data: the visible entities with their screen boxes, depth order and occlusion (the entity-id pass), names, archetypes and labels; the UI elements with rects and text; the camera.",
    ),
    (
        "expect",
        "expect:<entity:<id>:within:x,y,w,h | event:<Name>[:count] | ui:text:<text> | region:x,y,w,h:color:#rrggbb[:tol] | frame:<ref.png>:rmse:<=v | state:<path>==<value> | entity:<id>:<path>==<value> | timings:<path>==<value> | audio:[<sec>:]<audible|silent|<metric><op><value>>>",
        "Assert at this tick (a value written `$<path>` is another path of the same source: `state:coins<=$total`; the empty text is `\"\"`): a failure is logged as a warning with the tick and the observed value, and fails `og run --json` (exit 1) and the playtest; a frame expectation without a renderer or an audio expectation without audio is unchecked.",
    ),
    (
        "wait",
        "wait:<max seconds>:<an expect: form but region, frame and audio> | wait:<seconds>",
        "Hold the script's later steps until the expectation holds, checked at each tick's start, for at most the seconds given (`wait:5:state:ready==1;key_down:KeyE`): it is recorded as an `expect:` is, so one that runs out fails the run. `wait:<seconds>` alone lets that much simulation time pass (none while the script holds the clock).",
    ),
    (
        "on",
        "on:<an expect: form but region, frame and audio>=><step>",
        "Run one step the first tick the expectation holds, while the script goes on: `on:state:depth>0=>screenshot:ford.png` before the steps that get there. Recorded as an `expect:` is: if the script's last step is done and it never held, it fails the run.",
    ),
    (
        "replay",
        "replay:<file.input.json>",
        "Give the game again exactly what a recording was given, each input on its tick (`og play --save <name>.input.json`, a project path): the first step of a game just opened. While the simulation is the same it is the same run to the bit, so what is drawn can be compared before and after a change of looks: `replay:takes/ford.input.json;screenshot:after.png`. `go` and `play` steps find their way anew in a game that changed; a recording does not, and drives into the new wall.",
    ),
    (
        "invariant",
        "invariant:<an expect: form but region, frame and audio>",
        "From now on, check the expectation after every tick: the first tick it fails is an assertion violation (the probe's `assertions`, `og run --json`'s) with the tick and the observed value, which fails `og run` (exit 1) and the playtest.",
    ),
    (
        "revert_prefab",
        "revert_prefab:<entity>[:<Component>[.<field>]]",
        "Reset selected live fields to the cooked prefab's values in memory only; authored overrides and source files remain unchanged.",
    ),
    ("quit", "quit", "End the run."),
    (
        "help",
        "help",
        "List every action the channel knows, core and registered.",
    ),
    (
        "mouse_move",
        "mouse_move:dx,dy",
        "Move the mouse by dx,dy CSS pixels of relative movement (movementX/Y, what og.Pointers.movement sums for mouse-look) with the pointer's position held, as a locked pointer moves.",
    ),
    (
        "pointer_lock",
        "pointer_lock:<on|off>",
        "Report the pointer locked or released, as the web shell does from pointerlockchange (og.PointerLock.locked); headless hosts never lock on their own.",
    ),
    (
        "ui",
        "ui:<action>:<selector>[:<value>]",
        "Act on a UI node by role and name, as the probe's ui_act: focus, activate (starts a timed hold when set), release (cancels that hold), increment, decrement, set, type, select, expand, collapse, scroll, drag (`ui:drag:<selector>:<to>`) or act (`ui:act:<selector>:<agent action>[:<value>]`). A selector is `role/name`, `#id` or `@ref`, scoped with ` > `; a refusal names what the screen has instead and fails the run: wait for a screen that comes later (`wait:5:ui:text:Start`). It applies at the start of the next frame.",
    ),
];

/// What scheduling a script did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandsReport {
    /// Steps scheduled.
    pub scheduled: u32,
    /// The earliest tick the last step can run on.
    pub until_tick: u64,
    /// Unknown actions and other notes, each naming the fix.
    pub warnings: Vec<String>,
}

impl CommandsReport {
    pub fn to_json(&self) -> Value {
        json!({"scheduled": self.scheduled, "untilTick": self.until_tick, "warnings": self.warnings})
    }
}

/// What an output carries.
#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    /// A captured frame.
    Png {
        width: u32,
        height: u32,
        bytes: Vec<u8>,
    },
    /// A dump.
    Json(Value),
    /// A listing, such as `help`.
    Text(String),
    /// Audio: a WAV file (`listen`).
    Wav(Vec<u8>),
}

/// A file a command produced (`screenshot`, `dump_*`, `help`). The probe
/// never writes files: the host takes outputs and writes or posts them.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    /// The tick it shows.
    pub tick: u64,
    /// The action that produced it.
    pub action: String,
    /// The path the script asked for, if any.
    pub path: Option<String>,
    pub payload: Payload,
}

impl Output {
    /// The path to write: the script's, or `<action>-<tick>.<ext>` with the
    /// tick zero-padded to six digits.
    pub fn file_name(&self) -> String {
        if let Some(path) = &self.path {
            return path.clone();
        }
        let ext = match self.payload {
            Payload::Png { .. } => "png",
            Payload::Json(_) => "json",
            Payload::Text(_) => "txt",
            Payload::Wav(_) => "wav",
        };
        format!("{}-{:06}.{ext}", self.action, self.tick)
    }

    /// The bytes to write: the PNG, pretty JSON with a final newline, or the text.
    pub fn bytes(&self) -> Vec<u8> {
        match &self.payload {
            Payload::Png { bytes, .. } => bytes.clone(),
            Payload::Json(value) => {
                let mut text = serde_json::to_string_pretty(value).expect("JSON serialises");
                text.push('\n');
                text.into_bytes()
            }
            Payload::Text(text) => text.clone().into_bytes(),
            Payload::Wav(bytes) => bytes.clone(),
        }
    }
}

/// One log line: warnings from the channel and the probe, each naming the fix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    pub tick: u64,
    pub warning: bool,
    pub text: String,
}

impl fmt::Display for LogLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let level = if self.warning { "WARN" } else { "INFO" };
        write!(f, "{level} tick {}: {}", self.tick, self.text)
    }
}
