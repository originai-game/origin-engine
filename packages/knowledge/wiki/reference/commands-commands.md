<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="commands-commands"></a>
### `commands`

Built-in --commands actions. Times are seconds; separate steps with semicolons. Game-registered actions are listed by the running game's help action.

```json
{
  "actions": [
    {
      "description": "Capture the frame at this tick: the render target's size, `full` the same, `N` a long edge of N pixels.",
      "name": "screenshot",
      "usage": "screenshot[:path][:full|:N]"
    },
    {
      "description": "Move the pointer to the centre of a UI element by its id, or a `Parent/Child` path of ids.",
      "name": "touch_move_to",
      "usage": "touch_move_to:<ui id>"
    },
    {
      "description": "Move the pointer to CSS pixel coordinates.",
      "name": "touch_move",
      "usage": "touch_move:x,y"
    },
    {
      "description": "Press the pointer (left button) where it is.",
      "name": "touch_start",
      "usage": "touch_start"
    },
    {
      "description": "Release the pointer where it is.",
      "name": "touch_end",
      "usage": "touch_end"
    },
    {
      "description": "Scroll at the pointer by CSS pixels.",
      "name": "scroll",
      "usage": "scroll:dx,dy"
    },
    {
      "description": "A further touch (pointer 1 to 4, og.Pointers) while the pointer is held elsewhere: press, move or lift it at CSS pixel coordinates or a UI element's centre.",
      "name": "touch",
      "usage": "touch:<id>:<down|move|up>:<x,y | ui id>"
    },
    {
      "description": "Set a pad's whole state (og.Gamepad; pad 0 unless `@1` to `@3` follows the buttons): the standard buttons held, joined by `+` (`-` none), the stick axes (y down) and the triggers; `gamepad:off` disconnects it (`gamepad:off@2` pad 2).",
      "name": "gamepad",
      "usage": "gamepad:<a+b+...|->[@pad][:lx,ly[,rx,ry]][:lt,rt]"
    },
    {
      "description": "Send a gameplay intent (og.input.intent's recorded input path) for the next tick: the event's fields as a JSON object, the ones left out at their defaults.",
      "name": "intent",
      "usage": "intent:<Event>[:<fields as JSON>]"
    },
    {
      "description": "Hold a key by its KeyboardEvent.code, such as `KeyW` or `Space`, with the modifiers named before it held too (`Shift+ArrowLeft`, `Meta+ArrowLeft` for Command, `Ctrl+Shift+KeyZ`; Shift, Ctrl, Alt or Option, Meta or Cmd).",
      "name": "key_down",
      "usage": "key_down:[Mod+]<Key>"
    },
    {
      "description": "Release a key, then the modifiers named before it.",
      "name": "key_up",
      "usage": "key_up:[Mod+]<Key>"
    },
    {
      "description": "Type text, two ticks per character: its key press (Shift for capitals and symbols) and the character as typed text (og.TextInput); a character no key types (é, 中) is typed text alone. The text runs to the `;` exactly, a trailing space included (`\\;` types a semicolon). From then on a text field takes typed text only: a bare key_down after it types nothing.",
      "name": "type",
      "usage": "type:<text>"
    },
    {
      "description": "An input method's composition so far (og.TextInput with composing): a focused text field shows it underlined at the caret; `compose:` with nothing ends it without a commit.",
      "name": "compose",
      "usage": "compose:<text>"
    },
    {
      "description": "An input method commits text (og.TextInput): a focused text field inserts it at the caret and the composition ends.",
      "name": "commit",
      "usage": "commit:<text>"
    },
    {
      "description": "Move the pointer to the UI element showing the text: a substring, exactly with `=`, the Nth match (0-based, negative from the end) with `@N`; topmost first.",
      "name": "move_to_text",
      "usage": "move_to_text:[=]text[@N]"
    },
    {
      "description": "Set an entity's Transform.position.",
      "name": "teleport",
      "usage": "teleport:<entity>:x,y[,z]"
    },
    {
      "description": "Turn the Camera resource to look at an entity's Transform.position.",
      "name": "frame_entity",
      "usage": "frame_entity:<entity>"
    },
    {
      "description": "Write the world dump: archetype tables, systems and their matched counts, resources.",
      "name": "dump_world",
      "usage": "dump_world[:path]"
    },
    {
      "description": "Write one entity's dump: its components with every field, and its transform.",
      "name": "dump_entity",
      "usage": "dump_entity:<entity>[:path]"
    },
    {
      "description": "Write what the main camera's cull keeps of the frame: every entity with something to draw, whether it is drawn and its reason code (`drawn`, `hlod`, `hidden`, `loading`, `layer`, `outside_view`, `untracked`), with its drawables drawn and culled.",
      "name": "dump_drawn",
      "usage": "dump_drawn[:path]"
    },
    {
      "description": "Write the UI tree with bounds; `layers` writes the layer stack alone, `motion` the elements in visual states or animating alone.",
      "name": "dump_ui",
      "usage": "dump_ui[:layers|motion][:path]"
    },
    {
      "description": "Write one field of a component or a resource through the schema; a number, `true`/`false` for a bool, vectors as `x,y,z`; refused outside the field's min/max, never clamped.",
      "name": "set",
      "usage": "set:<entity>.<component>.<field>=<value> | set:<Resource>.<field>=<value>"
    },
    {
      "description": "Read a resource, an entity, a component or one field as game code sees it (og.Time whole, a light og.DayNight drives as drawn): logged and written as JSON (`get-<tick>.json`, then `get-<tick>-2.json`, ... on one tick).",
      "name": "get",
      "usage": "get:<Resource>[.<field>] | get:<entity>[.<component>[.<field>]][:path]"
    },
    {
      "description": "Reseed the world's Rng resource.",
      "name": "seed",
      "usage": "seed:<n>"
    },
    {
      "description": "Hold the clock; advance still steps.",
      "name": "pause",
      "usage": "pause"
    },
    {
      "description": "Release the clock.",
      "name": "resume",
      "usage": "resume"
    },
    {
      "description": "Take fixed steps now (at most 3600), running the steps scheduled on the way; the script's steps at the same time after it run once it has stepped.",
      "name": "advance",
      "usage": "advance:<ticks>"
    },
    {
      "description": "Write the last seconds (default 1, at most 2) of audio the host's mixer rendered as a 16-bit stereo WAV.",
      "name": "listen",
      "usage": "listen[:path][:seconds]"
    },
    {
      "description": "Write the frame as data: the visible entities with their screen boxes, depth order and occlusion (the entity-id pass), names, archetypes and labels; the UI elements with rects and text; the camera.",
      "name": "describe",
      "usage": "describe[:path]"
    },
    {
      "description": "Assert at this tick (a value written `$<path>` is another path of the same source: `state:coins<=$total`): a failure is logged as a warning with the tick and the observed value, and fails `og run --json` (exit 1) and the playtest; a frame expectation without a renderer or an audio expectation without audio is unchecked.",
      "name": "expect",
      "usage": "expect:<entity:<id>:within:x,y,w,h | event:<Name>[:count] | ui:text:<text> | region:x,y,w,h:color:#rrggbb[:tol] | frame:<ref.png>:rmse:<=v | state:<path>==<value> | entity:<id>:<path>==<value> | timings:<path>==<value> | audio:[<sec>:]<audible|silent|<metric><op><value>>>"
    },
    {
      "description": "From now on, check the expectation after every tick: the first tick it fails is an assertion violation (the probe's `assertions`, `og run --json`'s) with the tick and the observed value, which fails `og run` (exit 1) and the playtest.",
      "name": "invariant",
      "usage": "invariant:<an expect: form but region, frame and audio>"
    },
    {
      "description": "Reset selected live fields to the cooked prefab's values in memory only; authored overrides and source files remain unchanged.",
      "name": "revert_prefab",
      "usage": "revert_prefab:<entity>[:<Component>[.<field>]]"
    },
    {
      "description": "End the run.",
      "name": "quit",
      "usage": "quit"
    },
    {
      "description": "List every action the channel knows, core and registered.",
      "name": "help",
      "usage": "help"
    },
    {
      "description": "Move the mouse by dx,dy CSS pixels of relative movement (movementX/Y, what og.Pointers.movement sums for mouse-look) with the pointer's position held, as a locked pointer moves.",
      "name": "mouse_move",
      "usage": "mouse_move:dx,dy"
    },
    {
      "description": "Report the pointer locked or released, as the web shell does from pointerlockchange (og.PointerLock.locked); headless hosts never lock on their own.",
      "name": "pointer_lock",
      "usage": "pointer_lock:<on|off>"
    },
    {
      "description": "Act on a UI node by role and name, as the probe's ui_act: focus, activate (starts a timed hold when set), release (cancels that hold), increment, decrement, set, type, select, expand, collapse, scroll, drag (`ui:drag:<selector>:<to>`) or act (`ui:act:<selector>:<agent action>[:<value>]`). A selector is `role/name`, `#id` or `@ref`, scoped with ` > `; a refusal warns with the candidates. It applies at the start of the next frame.",
      "name": "ui",
      "usage": "ui:<action>:<selector>[:<value>]"
    }
  ],
  "syntax": "t:action[:args];..."
}
```
