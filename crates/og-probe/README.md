# og-probe

The command channel and the probe (design §3.3, §3.4; IDL `commands.rs` and
`probe.rs` in `crates/og-api/api/`), over a world the host owns. It
implements the current `RuntimeProbe` shape (`origin/packages/contracts/src/probe.ts`)
plus the engine's wire members, served as JSON-RPC 2.0 over a loopback
WebSocket on native and through a transport-free `call(json) -> json` the
web host drives from its request ring. It depends on `og-core` and `og-ecs`
only: frames, the UI tree and bundle swaps come in through traits. Native hello
calls carry `params.engineBuild`, the exact source-derived engine identity;
missing or mismatching identities are refused before use.

## API map

| Item | Entry points |
|---|---|
| `Probe` | `Probe::new(&mut world)` (registers `og.Input`), `with_input(world, sink)`; hooks `set_capture`, `set_ui`, `set_reloader`, `set_facts`, `set_timings`, `set_engine_version`; `names()` resolves ids over the world's names |
| driving | `frame(world, due)`, `step(world)`, `pump(world)`, `paused()`, `quit_requested()`, `take_outputs()`, `take_log()` |
| command channel | `schedule(world, script) -> CommandsReport`, `register_command(name, CommandDesc, handler)`, `register_dump(name, CommandDesc, path_arg, handler)` (a module's dump: its JSON becomes an output like `dump_entity`'s), `inbox()` (an `Inbox` modules push actions into from inside a tick; the next tick runs them before its scheduled steps), `help()`, `command::parse`, `command::CORE_ACTIONS` |
| probe members | `hello`, `tick`, `state`, `advance`, `pause`, `resume`, `input`, `accepted`, `pick`, `pick_ui`, `entity`, `bounds`, `patch`, `run`, `capture`, `capture_views`, `marks`, `timeline`, `sweep`, `reload`, `snapshot`, `restore`, `dump` (`world`, `entity`, `ui`, `ui:layers`, `ui:motion`, `drawn`, `desync`, and any registered `dump_<name>`), `visible`, `commands`, `listen`, `memory`, `describe`, `expect`, `expectations`, `assertions`, `assertion_events`, `observe`, `logs`, `set`, `get` |
| JSON-RPC | `Probe::call(world, frame) -> frame`, `Probe::answer(world, &Call)`, `rpc::parse`, `rpc::{PARSE_ERROR, INVALID_REQUEST, METHOD_NOT_FOUND, INVALID_PARAMS, INTERNAL_ERROR}` |
| WebSocket (feature `ws`, native) | `server::ProbeServer::start(port)` (`None` for 0), `bind(addr)`, `poll()`, `Probe::serve(world, &server)`, `DEFAULT_PORT = 47800`, `PATH = "/probe"`; a handshake carrying an `Origin` header (every browser page sends one) is refused with 403, so only native clients (`og probe`, the runner) connect |
| hooks | `Capture` (`tier`, `target_size`, `capture`, `pick`), `UiTree` (`elements`) + `StaticUi`, `Reloader` (`rebuild -> Rebuilt { world, ms }`), `InputSink` + `WorldInput`, `set_listen(seconds -> Heard)` (the last seconds of the mix: a WAV with its rate, frames, peak and RMS), `set_memory(world -> Value)` (what `memory` answers) |
| ids | `Names`: an entity's probe id is its name, or `#<index>.<generation>` |

## What a host provides

1. **The loop.** Create the probe once per world, after registering the
   game's types and before adding systems that read `og.Input` and before the
   first snapshot. Drive every tick through `probe.frame(world, due)` (or
   `step`): due command steps run at the start of their tick, then the world
   steps, then input edges expire. A tick taken with `World::step` directly
   skips both. `frame` takes no ticks while `paused()`; stop when
   `quit_requested()`.
2. **Calls between ticks.** Native: `ProbeServer::start(port)` and
   `probe.serve(world, &server)` once per frame; the socket threads never
   touch the world. Web: hand each request-ring frame to `probe.call(world,
   text)` and post the answer. Never call during a system.
3. **Outputs.** The probe writes no files: `take_outputs()` yields
   `Output { tick, action, path, payload }` (`Png`, `Json`, `Text`, `Wav`) with
   `file_name()` (the script's path or `<action>-<tick:06>.<ext>`) and
   `bytes()`; `take_log()` yields warnings, each naming the fix. A script's
   path is relative to the host's output directory: an absolute path, a
   `..` component or a name starting with `.` (kept for the harness: a
   playtest's `store: "keep"` store is `.store/platform.json`) is refused
   with a warning and nothing is output. A file an earlier step of the same
   script wrote is never overwritten: the later step's goes beside it as
   `<stem>-2.<ext>` (then `-3`), with a warning naming both steps.
4. **Hooks, when it has them.** `Capture` over og-render (render the world
   as of the current tick offscreen, PNG bytes; `pick` defaults to `None`
   until the renderer picks), `UiTree` from the UI module, `Reloader` for the
   bundle swap, `set_facts` for `GameDesc.facts`, and `set_timings` with the
   measured step and render milliseconds. Systems and names come from the
   world: `dump_world` reads `World::system_info`, and the host names each
   named spawn with `World::set_name`.

The probe is not `Send` (hooks and handlers may hold JavaScript values):
create it on the engine thread. It reads no clock.

## Command grammar

```text
script := step (';' step)*        whitespace around steps and empty steps are ignored
step   := time ':' action (':' arg)*
time   := simulation seconds, finite, ≥ 0, never below the previous step's
action := [a-z_][a-z0-9_]*
arg    := text; '\' escapes the next character ('\:' and '\;' are literal)
```

A step at `t` runs at the start of tick `now + round(t · tickRate)`, where
`now` is the tick the script was scheduled at. Steps run in time order, then
in script order; an `advance` runs the steps that fall due on its way. While
the clock is held only `advance` moves simulation time, so later steps wait
for it. A malformed script is refused whole with its first bad step
(`ParseError { step, text, reason }`). An unknown action is reported in the
`CommandsReport` warnings, kept (a module may register it before it runs),
and when it runs still unknown, warns and the script continues. `type` and
`set` rejoin their arguments with `:`.

| Action | Does | Without its hook |
|---|---|---|
| `screenshot[:path][:full\|:N]` | capture this tick: the render target's size (`full` the same), `N` a long edge of N px | writes nothing and logs (not a warning) `<t>s screenshot: no renderer, frame unchecked (<file>)` (`FRAME_UNCHECKED`): a host without a renderer runs the script exactly as one with |
| `touch_move_to:<ui id>` | pointer to the centre of an element: an id (topmost first) or a `Parent/Child` path, matched against each element's full `path` at a segment boundary (so `A/Row/Buy` is never B's `Row/Buy`) | warns "target not found" |
| `move_to_text:[=]text[@N]` | pointer to the element showing the text: substring, `=` exact, Nth match (0-based, negative from the end), topmost first | warns |
| `touch_move:x,y` / `touch_start` / `touch_end` / `scroll:dx,dy` | pointer move, left press and release where the pointer is, wheel at the pointer | — |
| `key_down:[Mod+]<Key>` / `key_up:[Mod+]<Key>` / `type:<text>` | `KeyboardEvent.code` keys; a chord names its modifiers first (`Meta+ArrowLeft` for Command, `Ctrl+Shift+KeyZ`; Shift, Ctrl/Control, Alt/Option, Meta/Cmd/Command), held before the key goes down and released after it goes up; `type` presses one key per character, two ticks apart, Shift for capitals and symbols (US layout) | — |
| `teleport:<entity>:x,y[,z]` | write `og.Transform.position` (two numbers keep z) | — |
| `frame_entity:<entity>` | turn `og.Camera.quaternion` so its -Z looks at the entity | warns without `og.Camera` |
| `dump_world[:path]` / `dump_entity:<entity>[:path]` / `dump_ui[:path]` / `dump_drawn[:path]` | JSON outputs, as `dump` returns them | `dump_ui` is empty; `dump_drawn` lists only entities with a `visible` field |
| `set:<entity>.<component>.<field>=<value>`, `set:<Resource>.<field>=<value>` | write any field of a component or a resource through the schema (an enum takes its variant's name or index; a resource name may hold dots: `og.Camera.trauma`) (`1.5`, `true`/`false` for a bool, `1,2,3`); refused outside the field's `min`/`max` (as a look's cook is; game code's own writes are stored as given), never clamped | — |
| `get:<Resource>[.<field>]`, `get:<entity>[.<component>[.<field>]][:path]` | read through the schema as game code sees it (an enum as its variant's name, `"music"`; `og.Time` with its rate and time scale; a light `og.DayNight` drives with the colour and intensity it is drawn with, through the host's `set_derive`): a log line `get <target> = <value>` and a JSON output | `get-<tick>.json`, then `get-<tick>-2.json`, ... for more unnamed ones on one tick |
| `seed:<n>` / `pause` / `resume` / `advance:<ticks>` / `quit` | reseed the world's `Rng`, hold and release the clock, take ≤ 3600 ticks now, end the run | — |
| `listen[:path][:seconds]` | a `Wav` output: the last seconds (default 1, at most 2) of what the mixer rendered | warns without a listen hook |
| `help` | a `Text` output listing every action, core and registered | — |

A target miss (`touch_move_to`, `move_to_text`) also cancels the bare
`touch_start`/`touch_end` after it, so a missed button is not clicked
somewhere else.

The runtime registers more (`crates/og-runtime/src/bind/e6.rs`): `dump_ai`,
`dump_nav`, `dump_platform`, `locale:<tag>` and `dump_pulse` (one tick's
feel sample for playtests: `crates/og-runtime/src/author/pulse.rs`), and
`lanes:<on|off>` with `dump_lanes` (whether the parallel systems run on the
lanes pool, its threads and why they are serial: `crates/og-runtime/src/author/lanes.rs`).

**Registry.** `register_command(name, CommandDesc { usage, doc }, handler)`
adds an action for a module (the UI, the renderer) or a game
(`GameDesc.commands`). The handler gets `(&mut World, &[String])` and runs at
the start of its tick; `Err(reason)` is a warning. Refused for a non
snake_case name, a core name or a taken name. `help()` lists core actions in
`CORE_ACTIONS` order, then registered ones by name.

## Probe members and their refusals

Probe ids are entity names, or `#<index>.<generation>`. A refusal is
`false` or `null` in `result`; an `error` is only a malformed call, an
unknown method, or a fault.

| Member | Params | Result | Refusal (`result`) |
|---|---|---|---|
| `hello` | — | `{protocol: 5, wire: 1, substrate: "origin-engine", engine, ticksPerSecond, tier, build, members}` | — (`tier: "none"` without a renderer) |
| `tick` | — | fixed steps since load | — |
| `state` | — | `{tick, paused, seed, timings: {step, render, frameMs}, entities: [{id}], facts}` | — |
| `advance` | `steps` 0–3600 | the tick after; runs due command steps | — |
| `pause` / `resume` | — | `true` | — |
| `input` | `event` (`InjectedInput`) | `true` | `false` for an event of no known shape or one the input layer refuses (an unknown key code) |
| `accepted` | — | events the input layer accepted | — |
| `pick` | `x`, `y` | `{entity, world, source, ui?}`: `source` the scene line that declares the entity (`content/scenes/main.ts:12`), `ui` (not in a publish build) the UI element over the point as `pick_ui` answers | `null` when nothing is under the point, or no renderer picks yet |
| `pick_ui` (wire) | `x`, `y` | `{id, path, kind, text, rect, layer, source, part, rule, rules}`: the topmost UI element under the point that shows something or takes input, `source` its document line, `part` the style part it is drawn as, `rules` the style rules that dress it with their file and line in the order they apply, `rule` the last | `null` when none (a layout container that draws nothing lets the point through) |
| `entity` | `id` | tunable fields as `{"Component.field": value}` | `null` for an unknown or dead entity |
| `bounds` | `id` | `{"Component.field": {path, label?, min?, max?}}` from the schema | `null` for an unknown entity |
| `patch` | `id`, `parameter`, `value` | `true`, applied before the next tick | `false` for an unknown entity, component or field, a field without `tunable`, a component the entity lacks, a value of another kind, non-finite, non-integral for an integer, or outside `[min, max]` |
| `run` | `program` (≤ 256 ops) | `{results, refused, tick}` | `refused: i` at the first `false`, `entity` `null`, unknown op or malformed op (`advance` takes 1–3600); more than 256 ops: `refused: 0`, nothing runs |
| `capture` | `width`, `height` (both 1–4096, or both 0/absent) | `{tick, width, height, png}` (base64) | `null` without a renderer |
| `sweep` | `id`, `parameter`, `values` (1–64), `steps`, `width`, `height` | `{frames: [{value, tick, png}]}`; per value: restore the call's snapshot, patch, advance (no command steps), capture; the world is restored afterwards | `null` for an unknown entity or parameter, a non-tunable one, any refused value, or no renderer |
| `reload` | — | `{tick, ms, migrated, dropped, warnings}` | `null` without a `Reloader`, when the bundle fails to load, or when a type changed layout; the old bundle keeps running and the reason is logged |
| `snapshot` | — | `{id, tick, hash, bytes}` (the last 16 are kept) | — |
| `restore` | `id` | `true` | `false` for an unknown or dropped id, or a world it no longer fits |
| `dump` | `what`: `world`, `entity` (+ `id`), `ui`, `drawn` | `{kind: "world", tick, hash, entities, archetypes: [{components, count}], systems: [{name, matched, reads, writes, ms}], resources}` / `{kind: "entity", id, name, components}` / `{kind: "ui", tick, elements}` | `null` for an unknown entity |
| `commands` | `script` | `{scheduled, untilTick, warnings}` | `null` for a malformed script (the parse error is logged) |
| `visible` (wire) | `id` | `{id, visible, reason, detail?, drawn, culled}`: whether the main camera drew the entity in the last frame drawn and why (`drawn`, `hlod`, `hidden`, `loading`, `layer`, `outside_view`, `occluded`, `fading_in`, `untracked`, `nothing_to_draw`), from the host's `SceneView::drawn` (the renderer's cull record: what the frame's own culls decided, the GPU's occlusion test included; none without a renderer) and, for an entity it does not account for, its components' `visible` fields; `dump_entity` carries the same as `visible` | `null` for an unknown entity or a host without a scene view |
| `capture_views` (wire) | `views` (1–16 of `{position, target, up?, fov?, height?, near?, far?}`), `width`, `height`, `fit` | `{tick, frames: [{view, width, height, scale, png}]}`: one tick from each camera through `Capture::capture_from`; og.Camera is never written | `null` without a renderer or when a view yields no frame (on the web: ask again) |
| `describe` | `joints`: `all` (absent), `humanoid` or `none` | `probe.Description`: the visible entities nearest first with boxes, pick points, depth and occlusion, the UI, the camera and the secondary views. An entity with og.Skeleton also carries `joints: [{name, point, depth, visible}]`, its skin's joints as the last tick posed them through the main camera: named by humanoid role (og.anim.humanoid's VRM names: `hips`, `head`, `leftFoot`, `rightHand` ...) when the rig is recognised, else by node name; `visible` is on the surface, in front, under no opaque UI and hidden by nothing else drawn. `humanoid` lists only the roles; `none` leaves `joints` out | an unknown `joints` value is a malformed call |
| `listen` | `seconds` (0–2) | `{tick, rate, frames, peak, rms, wav}` (base64 16-bit stereo) | `null` without a listen hook or before anything rendered |
| `memory` | — | `{host, linear, resident, heap: {live, peak, allocations}, world: {entities}, stream: {budget, used, peak}, audio}`, bytes (IDL `ProbeMemory`; og-runtime's `memory.rs`) | `null` without a memory hook |

Errors: `-32700` unparsable JSON; `-32600` a batch, no numeric or string id,
`jsonrpc` not `"2.0"`, a non-string method, a binary frame; `-32602`
params not an object or a param of the wrong shape (each listed above);
`-32601` an unknown method, including every member a `publish` build drops;
`-32603` a fault: a system that failed during `advance`, `run` or `sweep`
(the message names the tick and the system), or a panic. Every call is
answered, with its own id.

Notes: `dump_world` reports `reads`, `writes` and `matched` (entities its
queries match now) only for systems the host declared, `null` otherwise;
`ms` is `null` (the probe reads no clock). Archetypes are the non-empty
tables in creation order. An entity dump has every field of every component;
its transform is `components["og.Transform"]`.

## Input

`WorldInput`, the default `InputSink`, writes the reflected `og.Input`
resource: pointer, wheel, button and 128-bit key sets over
`input::KEY_CODES`, with one-tick edges (`press` and `click` release after the
next tick). Injected input is therefore world state: in snapshots, in the
world hash, replayed. The input module replaces it by implementing
`InputSink` over its own resource and the shell's ring (`Probe::with_input`).

## Builds

- Features: `ws` (default) the native WebSocket server, ignored on wasm32;
  `publish` keeps `hello`, `tick`, `state`, `pick`, `entity`, `input`,
  `capture` and answers `-32601` for the rest, whose code is compiled out.
  Its command channel still runs what og.ai's commands and a timeline's
  event keys reach (the input actions, `set`, `teleport`, `frame_entity`,
  `seed`, the clock, registered commands); the actions that only observe
  the world for a tool (`screenshot`, `listen`, `describe`, `expect`,
  `dump_world`, `dump_ui`, `dump_entity`, `get`, `help`) are
  not built in and log a warning, and `register_dump`, `set_listen`,
  `set_memory` and `set_reader` keep nothing. `hello.build` is `publish`,
  `dev` (debug assertions) or `release`.
- `cargo check -p og-probe --target wasm32-unknown-unknown` builds with or
  without default features.

## Tests

`cargo test -p og-probe`:

- `tests/conformance.rs`: every member, refusal and error code through the
  JSON entry (writes `$CARGO_TARGET_TMPDIR/conformance-transcript.json`); a
  sweep of 8 values whose world hash is unchanged afterwards; a failing
  system as `-32603`; reload with the same bundle, a dropped component, a
  changed layout and a bundle that fails to load.
- `tests/commands.rs`: the scripted run
  `0.5:seed:7;1.0:advance:30;1.5:dump_world;2.0:quit` (writes
  `scripted-run-dump-world.json`), `help`, unknown actions, the grammar,
  steps inside `advance`, pointer and key actions, `teleport`/`set`/
  `frame_entity`/`screenshot`.
- `tests/websocket.rs`: a real tungstenite client against `ProbeServer`.
- `tests/publish.rs` (`--features publish`): the trim: the members, and
  the command channel's world actions running while the tools' are
  refused.

The world they drive is `tests/support/mod.rs`.
