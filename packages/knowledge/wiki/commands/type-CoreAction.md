<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="type-CoreAction"></a>

### `CoreAction` (enum)

The actions the engine ships. Arguments follow the action, separated by `:`.

A string: one of the variants below. The zero value is `"screenshot"`.

| Variant | Doc |
|---|---|
| `"screenshot"` | `screenshot[:path][:full\|:N]`: capture the next frame. Without a renderer it writes nothing and logs, not as a warning, that the frame is unchecked. |
| `"listen"` | `listen[:path][:seconds]`: write the last seconds of rendered audio as a WAV. |
| `"touch_move_to"` | `touch_move_to:<ui id>`: move the pointer to a UI element. |
| `"touch_move"` | `touch_move:x,y`: move the pointer to CSS pixel coordinates. |
| `"touch_start"` | `touch_start`: press the pointer where it is. |
| `"touch_end"` | `touch_end`: release the pointer. |
| `"scroll"` | `scroll:dx,dy`: scroll at the pointer. |
| `"touch"` | `touch:<id>:<down\|move\|up>:<x,y \| ui id>`: a further touch (pointer 1 to 4) held while the pointer is busy elsewhere. |
| `"gamepad"` | `gamepad:<a+b+...\|->[@pad][:lx,ly[,rx,ry]][:lt,rt]`: set a pad's whole state (pad 0 unless `@1` to `@3` follows the buttons); `gamepad:off` disconnects it. |
| `"intent"` | `intent:<Event>[:<fields as JSON>]`: send a gameplay intent through og.input.intent's recorded input path for the next tick, its fields from the JSON object and the rest at their defaults (`intent:Buy:{"item":3}`). |
| `"key_down"` | `key_down:[Mod+]<Key>`: hold a key by its code, with the modifiers named before it (`Shift+ArrowLeft`, `Meta+ArrowLeft` for Command, apart from Ctrl). |
| `"key_up"` | `key_up:[Mod+]<Key>`: release a key, then the modifiers named before it. |
| `"type"` | `type:<text>`: type text, two ticks per character: its key press and the character as typed text (input.TextInput); a character no key types is typed text alone. The text runs to the `;` exactly, trailing space included; after it a text field takes typed text only, so a bare key_down types nothing. |
| `"compose"` | `compose:<text>`: an input method's composition so far (input.TextInput composing); a focused text field shows it underlined at the caret, `compose:` with nothing ends it. |
| `"commit"` | `commit:<text>`: an input method commits text; a focused text field inserts it and the composition ends. |
| `"move_to_text"` | `move_to_text:[=]text[@N]`: move the pointer to the UI element showing the text (exactly with `=`, the Nth with `@N`). |
| `"teleport"` | `teleport:<entity>:x,y,z`: set an entity's position. |
| `"frame_entity"` | `frame_entity:<entity>`: point the camera at an entity. |
| `"dump_world"` | `dump_world[:path]`: tables, systems and their matched counts. |
| `"dump_entity"` | `dump_entity:<name>[:path]`: one entity's components and transform, and `visible`: whether the main camera draws it and why (probe.Visibility). |
| `"dump_drawn"` | `dump_drawn[:path]`: what the main camera's cull keeps of the frame (probe.DrawnDump): every entity with something to draw, whether it is drawn and its reason code. |
| `"dump_ui"` | `dump_ui[:path]`: the UI tree with bounds, and `style`, the configured UI style's name (empty for the engine's default style). |
| `"set"` | `set:<entity>.<component>.<field>=<value>` or `set:<Resource>.<field>=<value>`: a Tune write through the schema: a number, `true` or `false` for a bool, `x,y,z` for a vector, an enum's variant name or its index; refused outside the field's FieldOptions min/max, never clamped. |
| `"get"` | `get:<Resource>[.<field>]` or `get:<entity>[.<component>[.<field>]][:path]`: read through the schema as game code sees it (enums by variant name, og.Time whole, lights as drawn), logged and written as JSON to `get-<tick>.json` (more unnamed ones on one tick: `get-<tick>-2.json`, ...). |
| `"seed"` | `seed:<n>`: reseed the Rng resource. |
| `"pause"` | `pause`: hold the clock; advance still steps. |
| `"resume"` | `resume`: release the clock. |
| `"advance"` | `advance:<ticks>`: take fixed steps; the steps the script schedules for the same time after it run once it has stepped (a time is seconds: `0:advance:300;0:screenshot` shoots tick 300). |
| `"quit"` | `quit`: exit. |
| `"describe"` | `describe[:path]`: write the frame as data (probe.Description): the visible entities with screen boxes, depth order and occlusion from the entity-id pass, what each secondary camera (og.CameraView, og.Mirror) shows from its own pass, the UI elements with rects and text, the camera. |
| `"expect"` | `expect:<what>`: assert at this tick (probe.ExpectResult): `entity:`, `event:`, `ui:text:`, `region:`, `frame:`, `state:`, `timings:` or `audio:`. Failures warn and exit 1 in `og run --json`; frame/audio checks without a renderer/sink are unchecked. |
| `"invariant"` | `invariant:<what>`: check an expectation (any `expect:` form except `region`, `frame` and `audio`) after every tick: the first failing tick is an assertion violation with the tick and observed value, failing `og run --json` and playtests. |
| `"help"` | `help`: list every action the channel knows, core and registered. |
| `"mouse_move"` | `mouse_move:dx,dy`: move the mouse by relative CSS pixels (movementX/Y, summed in og.Pointers.movement: mouse-look) with the pointer's position held, as a locked pointer moves. |
| `"pointer_lock"` | `pointer_lock:<on\|off>`: report the pointer locked or released (og.PointerLock.locked), as the web shell does from pointerlockchange; headless hosts never lock on their own. |
| `"revert_prefab"` | `revert_prefab:<entity>[:<Component>[.<field>]]`: reset selected live fields to the cooked prefab's values in memory only; authored overrides and source files remain unchanged. |
| `"ui"` | `ui:<action>:<selector>[:<value>]`: the probe's uiAct as a step (probe.UiActRequest): `ui:activate:button/Resume`, `ui:set:slider/Music volume:40`, `ui:drag:gridcell/Sword:gridcell/Slot 3`, `ui:act:#inv:sort`. A refusal warns with the candidates. |

```rust
/// The actions the engine ships. Arguments follow the action, separated by `:`.
pub enum CoreAction {
    /// `screenshot[:path][:full|:N]`: capture the next frame. Without a renderer it writes nothing and logs, not as a warning, that the frame is unchecked.
    screenshot,
    /// `listen[:path][:seconds]`: write the last seconds of rendered audio as a WAV.
    listen,
    /// `touch_move_to:<ui id>`: move the pointer to a UI element.
    touch_move_to,
    /// `touch_move:x,y`: move the pointer to CSS pixel coordinates.
    touch_move,
    /// `touch_start`: press the pointer where it is.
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
    /// `key_down:[Mod+]<Key>`: hold a key by its code, with the modifiers named before it (`Shift+ArrowLeft`, `Meta+ArrowLeft` for Command, apart from Ctrl).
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
    /// `set:<entity>.<component>.<field>=<value>` or `set:<Resource>.<field>=<value>`: a Tune write through the schema: a number, `true` or `false` for a bool, `x,y,z` for a vector, an enum's variant name or its index; refused outside the field's FieldOptions min/max, never clamped.
    set,
    /// `get:<Resource>[.<field>]` or `get:<entity>[.<component>[.<field>]][:path]`: read through the schema as game code sees it (enums by variant name, og.Time whole, lights as drawn), logged and written as JSON to `get-<tick>.json` (more unnamed ones on one tick: `get-<tick>-2.json`, ...).
    get,
    /// `seed:<n>`: reseed the Rng resource.
    seed,
    /// `pause`: hold the clock; advance still steps.
    pause,
    /// `resume`: release the clock.
    resume,
    /// `advance:<ticks>`: take fixed steps; the steps the script schedules for the same time after it run once it has stepped (a time is seconds: `0:advance:300;0:screenshot` shoots tick 300).
    advance,
    /// `quit`: exit.
    quit,
    /// `describe[:path]`: write the frame as data (probe.Description): the visible entities with screen boxes, depth order and occlusion from the entity-id pass, what each secondary camera (og.CameraView, og.Mirror) shows from its own pass, the UI elements with rects and text, the camera.
    describe,
    /// `expect:<what>`: assert at this tick (probe.ExpectResult): `entity:`, `event:`, `ui:text:`, `region:`, `frame:`, `state:`, `timings:` or `audio:`. Failures warn and exit 1 in `og run --json`; frame/audio checks without a renderer/sink are unchecked.
    expect,
    /// `invariant:<what>`: check an expectation (any `expect:` form except `region`, `frame` and `audio`) after every tick: the first failing tick is an assertion violation with the tick and observed value, failing `og run --json` and playtests.
    invariant,
    /// `help`: list every action the channel knows, core and registered.
    help,
    /// `mouse_move:dx,dy`: move the mouse by relative CSS pixels (movementX/Y, summed in og.Pointers.movement: mouse-look) with the pointer's position held, as a locked pointer moves.
    mouse_move,
    /// `pointer_lock:<on|off>`: report the pointer locked or released (og.PointerLock.locked), as the web shell does from pointerlockchange; headless hosts never lock on their own.
    pointer_lock,
    /// `revert_prefab:<entity>[:<Component>[.<field>]]`: reset selected live fields to the cooked prefab's values in memory only; authored overrides and source files remain unchanged.
    revert_prefab,
    /// `ui:<action>:<selector>[:<value>]`: the probe's uiAct as a step (probe.UiActRequest): `ui:activate:button/Resume`, `ui:set:slider/Music volume:40`, `ui:drag:gridcell/Sword:gridcell/Slot 3`, `ui:act:#inv:sort`. A refusal warns with the candidates.
    ui,
}
```

<sub>Module `commands` line 6</sub>
