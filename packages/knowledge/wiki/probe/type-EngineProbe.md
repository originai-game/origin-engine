<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-EngineProbe"></a>

### `EngineProbe` (interface)

The engine's current probe shape and wire members of the loopback WebSocket and the in-page request ring; peers must share the exact engine build identity.

Extends [`RuntimeProbe`](../probe/type-RuntimeProbe.md#type-RuntimeProbe): every member of it is a member here.

```rust
/// The engine's current probe shape and wire members of the loopback WebSocket and the in-page request ring; peers must share the exact engine build identity.
#[og::publish(false)]
pub trait EngineProbe: RuntimeProbe {
  // members follow, each quoted below
```

<sub>Module `probe` line 1342</sub>

<a id="member-EngineProbe-hello"></a>

#### `EngineProbe.hello`

Who is speaking: exact engine build identity, engine release, tick rate, renderer tier and build kind.

```ts
EngineProbe.hello(): Hello
```

**Returns** `Hello`.

Binding symbol `og_engine_probe_hello` · publish builds: kept

```rust
/// Who is speaking: exact engine build identity, engine release, tick rate, renderer tier and build kind.
#[og::publish(true)]
fn hello() -> Hello;
```

<sub>Module `probe` line 1345</sub>

<a id="member-EngineProbe-capture"></a>

#### `EngineProbe.capture`

The frame of the current tick, rendered offscreen and read back as a PNG; null without a renderer (hello's tier `none`).

Size: width and height both 0 (or absent) is the render target's size; both 1 to 4096 renders that size with the same camera; one zero and one not is malformed. On the web the readback is asynchronous: requested on tick N, answered on N + 1.

Fit: a long side past `fit` (CAPTURE_FIT, 1280, by default; 0 keeps the size) is downscaled by area mean. Region: a box of the surface (CSS px) cut before fitting.

Also known as: screenshot, take a screenshot, grab the screen, frame capture, crop, zoom

```ts
EngineProbe.capture(width?: number, height?: number, fit?: number, region?: ScreenBox | null): Capture | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `width` | `number` | yes | Width in pixels; 0 is the render target's. Default `0`. |
| `height` | `number` | yes | Height in pixels; 0 is the render target's. Default `0`. |
| `fit` | `number` | yes | The longest side the PNG may have; 0 keeps the rendered size. Default `1280`. |
| `region` | `ScreenBox \| null` | yes | A box of the play surface to cut out (CSS px); null is the whole frame. |

**Returns** `Capture | null`: Null without a renderer, or for a region outside the surface.

Binding symbol `og_engine_probe_capture` · publish builds: kept

```rust
/// The frame of the current tick, rendered offscreen and read back as a PNG; null without a renderer (hello's tier `none`).
/// Size: width and height both 0 (or absent) is the render target's size; both 1 to 4096 renders that size with the same camera; one zero and one not is malformed. On the web the readback is asynchronous: requested on tick N, answered on N + 1.
/// Fit: a long side past `fit` (CAPTURE_FIT, 1280, by default; 0 keeps the size) is downscaled by area mean. Region: a box of the surface (CSS px) cut before fitting.
#[og::aliases("screenshot, take a screenshot, grab the screen, frame capture, crop, zoom")]
#[og::publish(true)]
#[og::returns("Null without a renderer, or for a region outside the surface.")]
fn capture(
    /// Width in pixels; 0 is the render target's.
    #[og::default(0)]
    width: u32,
    /// Height in pixels; 0 is the render target's.
    #[og::default(0)]
    height: u32,
    /// The longest side the PNG may have; 0 keeps the rendered size.
    #[og::default(1280)]
    fit: u32,
    /// A box of the play surface to cut out (CSS px); null is the whole frame.
    #[og::optional]
    region: Option<ScreenBox>,
) -> Option<Capture>;
```

<sub>Module `probe` line 1348</sub>

<a id="member-EngineProbe-captureViews"></a>

#### `EngineProbe.captureViews`

The frame of the current tick from each of several viewpoints (1 to 16), all of the same tick, in one call; og.Camera is never written. What each frame extracts (levels of detail, streaming) is the main camera's. Size and fit as capture's; on the web it waits for each readback as capture does.

Also known as: multiple viewpoints, several cameras, views, angles, front side top, multi-view capture

```ts
EngineProbe.captureViews(views: readonly Viewpoint[], width?: number, height?: number, fit?: number): ViewFrames | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `views` | `readonly Viewpoint[]` | no | The cameras. |
| `width` | `number` | yes | Width in pixels; 0 is the render target's. Default `0`. |
| `height` | `number` | yes | Height in pixels; 0 is the render target's. Default `0`. |
| `fit` | `number` | yes | The longest side a PNG may have; 0 keeps the rendered size. Default `1280`. |

**Returns** `ViewFrames | null`: Null without a renderer.

Binding symbol `og_engine_probe_capture_views` · publish builds: dropped

```rust
/// The frame of the current tick from each of several viewpoints (1 to 16), all of the same tick, in one call; og.Camera is never written. What each frame extracts (levels of detail, streaming) is the main camera's. Size and fit as capture's; on the web it waits for each readback as capture does.
#[og::aliases(
    "multiple viewpoints, several cameras, views, angles, front side top, multi-view capture"
)]
#[og::returns("Null without a renderer.")]
fn captureViews(
    /// The cameras.
    views: List<Viewpoint>,
    /// Width in pixels; 0 is the render target's.
    #[og::default(0)]
    width: u32,
    /// Height in pixels; 0 is the render target's.
    #[og::default(0)]
    height: u32,
    /// The longest side a PNG may have; 0 keeps the rendered size.
    #[og::default(1280)]
    fit: u32,
) -> Option<ViewFrames>;
```

<sub>Module `probe` line 1368</sub>

<a id="member-EngineProbe-visible"></a>

#### `EngineProbe.visible`

Whether the main camera drew an entity in the last frame drawn and why: a reason code (DrawReason) with what it names, and its drawables drawn and culled, as the frame's own culls decided (occlusion included). Without a renderer nothing is culled: drawables answer untracked.

Also known as: why is it not drawn, invisible, not showing, culled, frustum, hidden

```ts
EngineProbe.visible(id: string): Visibility | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `string` | no | The probe id. |

**Returns** `Visibility | null`: Null for an unknown entity, or a host without a scene view.

Binding symbol `og_engine_probe_visible` · publish builds: dropped

```rust
/// Whether the main camera drew an entity in the last frame drawn and why: a reason code (DrawReason) with what it names, and its drawables drawn and culled, as the frame's own culls decided (occlusion included). Without a renderer nothing is culled: drawables answer untracked.
#[og::aliases("why is it not drawn, invisible, not showing, culled, frustum, hidden")]
#[og::returns("Null for an unknown entity, or a host without a scene view.")]
fn visible(
    /// The probe id.
    id: String,
) -> Option<Visibility>;
```

<sub>Module `probe` line 1386</sub>

<a id="member-EngineProbe-marks"></a>

#### `EngineProbe.marks`

The frame of the current tick with a numbered box over each UI element and each scene entity it shows (Set-of-Mark), and what each number is: its path, kind, text, box, a point to pick it at, and the document or scene line that made it.

The elements are those pickUi answers inside the surface, an element and a same-box ancestor marked once (the one that takes input, else the topmost); the entities are describe's, nearest first. Size and fit as capture's, the marks drawn at the fitted size; on the web it waits for its readback as capture does.

Also known as: set of mark, set-of-mark, som, annotated screenshot, labelled screenshot, numbered boxes

```ts
EngineProbe.marks(desc?: MarksDesc): MarkedCapture | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `MarksDesc` | yes | The size, the fit, what to mark and how many. Its fields travel as the call's own parameters on the wire. |

**Returns** `MarkedCapture | null`: Null without a renderer.

Binding symbol `og_engine_probe_marks` · publish builds: dropped

```rust
/// The frame of the current tick with a numbered box over each UI element and each scene entity it shows (Set-of-Mark), and what each number is: its path, kind, text, box, a point to pick it at, and the document or scene line that made it.
/// The elements are those pickUi answers inside the surface, an element and a same-box ancestor marked once (the one that takes input, else the topmost); the entities are describe's, nearest first. Size and fit as capture's, the marks drawn at the fitted size; on the web it waits for its readback as capture does.
#[og::aliases(
    "set of mark, set-of-mark, som, annotated screenshot, labelled screenshot, numbered boxes"
)]
#[og::returns("Null without a renderer.")]
fn marks(
    /// The size, the fit, what to mark and how many.
    #[og::flatten]
    desc: MarksDesc,
) -> Option<MarkedCapture>;
```

<sub>Module `probe` line 1393</sub>

<a id="member-EngineProbe-timeline"></a>

#### `EngineProbe.timeline`

What happened in the run since the last call, each with its tick: inputs, command steps, screen changes, assertion firings and expectations. A tool that records or steps a run reads it to pick the frames where something happened (og render --keyframes) and to sync them to ticks.

```ts
EngineProbe.timeline(): RunTimeline
```

**Returns** `RunTimeline`.

Binding symbol `og_engine_probe_timeline` · publish builds: dropped

```rust
/// What happened in the run since the last call, each with its tick: inputs, command steps, screen changes, assertion firings and expectations. A tool that records or steps a run reads it to pick the frames where something happened (og render --keyframes) and to sync them to ticks.
fn timeline() -> RunTimeline;
```

<sub>Module `probe` line 1404</sub>

<a id="member-EngineProbe-sweep"></a>

#### `EngineProbe.sweep`

A filmstrip over one tunable: per value, restore, patch, advance, capture.

```ts
EngineProbe.sweep(desc?: SweepDesc): SweepResult | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `SweepDesc` | yes | The parameter, values, steps and size. Its fields travel as the call's own parameters on the wire. |

**Returns** `SweepResult | null`: Null for an unknown entity or parameter, or without a renderer.

Binding symbol `og_engine_probe_sweep` · publish builds: dropped

```rust
/// A filmstrip over one tunable: per value, restore, patch, advance, capture.
#[og::returns("Null for an unknown entity or parameter, or without a renderer.")]
fn sweep(
    /// The parameter, values, steps and size.
    #[og::flatten]
    desc: SweepDesc,
) -> Option<SweepResult>;
```

<sub>Module `probe` line 1406</sub>

<a id="member-EngineProbe-reload"></a>

#### `EngineProbe.reload`

Hot reload: snapshot, swap the game bundle, re-register components by name, restore.

```ts
EngineProbe.reload(): ReloadReport | null
```

**Returns** `ReloadReport | null`: Null when the new bundle fails to load; the old one keeps running.

Binding symbol `og_engine_probe_reload` · publish builds: dropped

```rust
/// Hot reload: snapshot, swap the game bundle, re-register components by name, restore.
#[og::returns("Null when the new bundle fails to load; the old one keeps running.")]
fn reload() -> Option<ReloadReport>;
```

<sub>Module `probe` line 1413</sub>

<a id="member-EngineProbe-snapshot"></a>

#### `EngineProbe.snapshot`

Snapshot the whole world in the running process.

```ts
EngineProbe.snapshot(): SnapshotInfo | null
```

**Returns** `SnapshotInfo | null`.

Binding symbol `og_engine_probe_snapshot` · publish builds: dropped

```rust
/// Snapshot the whole world in the running process.
#[og::custom]
fn snapshot() -> Option<SnapshotInfo>;
```

<sub>Module `probe` line 1416</sub>

<a id="member-EngineProbe-restore"></a>

#### `EngineProbe.restore`

Restore a snapshot taken by this process.

```ts
EngineProbe.restore(id: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `string` | no | The snapshot id. |

**Returns** `boolean`: False for an unknown id.

Binding symbol `og_engine_probe_restore` · publish builds: dropped

```rust
/// Restore a snapshot taken by this process.
#[og::custom]
#[og::returns("False for an unknown id.")]
fn restore(
    /// The snapshot id.
    id: String,
) -> bool;
```

<sub>Module `probe` line 1419</sub>

<a id="member-EngineProbe-dump"></a>

#### `EngineProbe.dump`

A world, entity, UI (`ui`, `ui:layers`, `ui:motion`), drawn, desync, or registered subsystem dump (`physics`, `render`, `audio`, `ai`, `nav`, `flow`, `story`, `motion`, `stream`, `platform`, `pulse`, `lanes`, `room`, `memory`, `determinism`, `inspector`).

```ts
EngineProbe.dump(desc?: DumpDesc): DumpResult | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `DumpDesc` | yes | What to dump. Its fields travel as the call's own parameters on the wire. |

**Returns** `DumpResult | null`: Null for an unknown entity, or a desync dump without a lockstep session. An unknown name, or a subsystem dump that fails, is an error naming why.

Binding symbol `og_engine_probe_dump` · publish builds: dropped

```rust
/// A world, entity, UI (`ui`, `ui:layers`, `ui:motion`), drawn, desync, or registered subsystem dump (`physics`, `render`, `audio`, `ai`, `nav`, `flow`, `story`, `motion`, `stream`, `platform`, `pulse`, `lanes`, `room`, `memory`, `determinism`, `inspector`).
#[og::returns(
    "Null for an unknown entity, or a desync dump without a lockstep session. An unknown name, or a subsystem dump that fails, is an error naming why."
)]
fn dump(
    /// What to dump.
    #[og::flatten]
    desc: DumpDesc,
) -> Option<DumpResult>;
```

<sub>Module `probe` line 1426</sub>

<a id="member-EngineProbe-commands"></a>

#### `EngineProbe.commands`

Schedule a command script on simulation time, as `og run --commands`.

```ts
EngineProbe.commands(script: string): CommandsReport | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `script` | `string` | no | `t:action[:args];...`. |

**Returns** `CommandsReport | null`: Null for a malformed script.

Binding symbol `og_engine_probe_commands` · publish builds: dropped

```rust
/// Schedule a command script on simulation time, as `og run --commands`.
#[og::returns("Null for a malformed script.")]
fn commands(
    /// `t:action[:args];...`.
    script: String,
) -> Option<CommandsReport>;
```

<sub>Module `probe` line 1435</sub>

<a id="member-EngineProbe-listen"></a>

#### `EngineProbe.listen`

The last seconds of audio the host's mixer rendered (a null sink renders too, into a two-second ring), as a WAV with its peak and RMS: what a person would have heard.

```ts
EngineProbe.listen(seconds?: number): Heard | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `seconds` | `number` | yes | How many seconds, 0 to 2. Default `1`. |

**Returns** `Heard | null`: Null without audio, or before anything was rendered.

Binding symbol `og_engine_probe_listen` · publish builds: dropped

```rust
/// The last seconds of audio the host's mixer rendered (a null sink renders too, into a two-second ring), as a WAV with its peak and RMS: what a person would have heard.
#[og::returns("Null without audio, or before anything was rendered.")]
fn listen(
    /// How many seconds, 0 to 2.
    #[og::default(1)]
    seconds: f32,
) -> Option<Heard>;
```

<sub>Module `probe` line 1441</sub>

<a id="member-EngineProbe-memory"></a>

#### `EngineProbe.memory`

What the engine holds: the wasm linear memory on the web or the process's resident memory natively, the engine's counted heap, the world's entities, the streaming budget and the audio bank, in the same shape on both hosts.

```ts
EngineProbe.memory(): ProbeMemory | null
```

**Returns** `ProbeMemory | null`: Null from a host that gives no figures.

Binding symbol `og_engine_probe_memory` · publish builds: dropped

```rust
/// What the engine holds: the wasm linear memory on the web or the process's resident memory natively, the engine's counted heap, the world's entities, the streaming budget and the audio bank, in the same shape on both hosts.
#[og::returns("Null from a host that gives no figures.")]
fn memory() -> Option<ProbeMemory>;
```

<sub>Module `probe` line 1448</sub>

<a id="member-EngineProbe-describe"></a>

#### `EngineProbe.describe`

The frame of the current tick as data: the visible entities with screen boxes, depth order and occlusion from the entity-id pass, their names, archetypes and labels, and a skeleton's joints; the UI elements with rects and text; the camera. Answers without a renderer too (the pass runs on the CPU).

```ts
EngineProbe.describe(joints?: string): Description
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `joints` | `string` | yes | Which joints a skeleton lists: `all`, `humanoid` (only those with a humanoid role) or `none`. Default `"all"`. |

**Returns** `Description`.

Binding symbol `og_engine_probe_describe` · publish builds: dropped

```rust
/// The frame of the current tick as data: the visible entities with screen boxes, depth order and occlusion from the entity-id pass, their names, archetypes and labels, and a skeleton's joints; the UI elements with rects and text; the camera. Answers without a renderer too (the pass runs on the CPU).
fn describe(
    /// Which joints a skeleton lists: `all`, `humanoid` (only those with a humanoid role) or `none`.
    #[og::default("all")]
    joints: String,
) -> Description;
```

<sub>Module `probe` line 1451</sub>

<a id="member-EngineProbe-expect"></a>

#### `EngineProbe.expect`

Evaluate one expectation now (the forms of the command channel's `expect:`); the result is also kept for expectations().

```ts
EngineProbe.expect(what: string): ExpectResult
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `what` | `string` | no | The expectation, such as `entity:crate:within:0,0.4,-1,1,0.6,1`. |

**Returns** `ExpectResult`: A malformed expectation is a malformed call.

Binding symbol `og_engine_probe_expect` · publish builds: dropped

```rust
/// Evaluate one expectation now (the forms of the command channel's `expect:`); the result is also kept for expectations().
#[og::returns("A malformed expectation is a malformed call.")]
fn expect(
    /// The expectation, such as `entity:crate:within:0,0.4,-1,1,0.6,1`.
    what: String,
) -> ExpectResult;
```

<sub>Module `probe` line 1457</sub>

<a id="member-EngineProbe-expectations"></a>

#### `EngineProbe.expectations`

Every expectation evaluated since the last call (scripts' `expect:` steps, programs, expect()), and the counts.

```ts
EngineProbe.expectations(): ExpectReport
```

**Returns** `ExpectReport`.

Binding symbol `og_engine_probe_expectations` · publish builds: dropped

```rust
/// Every expectation evaluated since the last call (scripts' `expect:` steps, programs, expect()), and the counts.
fn expectations() -> ExpectReport;
```

<sub>Module `probe` line 1463</sub>

<a id="member-EngineProbe-assertions"></a>

#### `EngineProbe.assertions`

The run's assertions (og.assert, the default invariants, `invariant:` steps): every site with whether it fired, each violated one's first violation with its tick, entity, record, field and value, each's buckets, and what never fired. With take, the report is answered and a new one starts: the sites stay listed, unfired, so an independent run (another playtest, a sibling fork) inherits none of this one's violations or coverage.

```ts
EngineProbe.assertions(take?: boolean): AssertReport
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `take` | `boolean` | yes | Start a new report after answering this one. Default `false`. |

**Returns** `AssertReport`.

Binding symbol `og_engine_probe_assertions` · publish builds: dropped

```rust
/// The run's assertions (og.assert, the default invariants, `invariant:` steps): every site with whether it fired, each violated one's first violation with its tick, entity, record, field and value, each's buckets, and what never fired. With take, the report is answered and a new one starts: the sites stay listed, unfired, so an independent run (another playtest, a sibling fork) inherits none of this one's violations or coverage.
fn assertions(
    /// Start a new report after answering this one.
    #[og::default(false)]
    take: bool,
) -> AssertReport;
```

<sub>Module `probe` line 1465</sub>

<a id="member-EngineProbe-assertionEvents"></a>

#### `EngineProbe.assertionEvents`

The assertions' stream since the last call: each site's first firing, each each-bucket's first holding and each site's first violation, with its tick, in the order they happened (at most 4,096 between calls; more are counted in dropped). A tool that steps a run reads it after each advance and stops at the first violation, instead of reading the whole report.

```ts
EngineProbe.assertionEvents(): AssertEvents
```

**Returns** `AssertEvents`.

Binding symbol `og_engine_probe_assertion_events` · publish builds: dropped

```rust
/// The assertions' stream since the last call: each site's first firing, each each-bucket's first holding and each site's first violation, with its tick, in the order they happened (at most 4,096 between calls; more are counted in dropped). A tool that steps a run reads it after each advance and stops at the first violation, instead of reading the whole report.
fn assertionEvents() -> AssertEvents;
```

<sub>Module `probe` line 1471</sub>

<a id="member-EngineProbe-observe"></a>

#### `EngineProbe.observe`

The game's reflected state as values: each of its resources' fields, and each of its components' fields on up to 256 entities by probe id (`{ tick, resources: { Score: { value } }, components: { Health: { hero: { hp } } } }`). Records names which (engine records too, `og.Transform`); empty is every record the game declared. What a search of the game's states abstracts its cells from (og explore).

```ts
EngineProbe.observe(records?: readonly string[] | null, types?: boolean): WireValue
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `records` | `readonly string[] \| null` | yes | The records to read; null or empty: the game's own. |
| `types` | `boolean` | yes | Also answer `types`: each of those records' kind (component, resource or event) and fields with their type, min, max and variants, the events among them. Default `false`. |

**Returns** `WireValue`.

Binding symbol `og_engine_probe_observe` · publish builds: dropped

```rust
/// The game's reflected state as values: each of its resources' fields, and each of its components' fields on up to 256 entities by probe id (`{ tick, resources: { Score: { value } }, components: { Health: { hero: { hp } } } }`). Records names which (engine records too, `og.Transform`); empty is every record the game declared. What a search of the game's states abstracts its cells from (og explore).
fn observe(
    /// The records to read; null or empty: the game's own.
    #[og::optional]
    records: Option<List<String>>,
    /// Also answer `types`: each of those records' kind (component, resource or event) and fields with their type, min, max and variants, the events among them.
    #[og::default(false)]
    types: bool,
) -> WireValue;
```

<sub>Module `probe` line 1473</sub>

<a id="member-EngineProbe-pickUi"></a>

#### `EngineProbe.pickUi`

The UI element under a point of the play surface: what pick names in the UI, with the document line that built it and the style rules that dress it. A tool asks it first, then pick for the scene.

```ts
EngineProbe.pickUi(x: number, y: number): UiPickElement | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | Horizontal position in CSS pixels. |
| `y` | `number` | no | Vertical position in CSS pixels. |

**Returns** `UiPickElement | null`: Null when no UI element that shows something or takes input is under the point.

Binding symbol `og_engine_probe_pick_ui` · publish builds: dropped

```rust
/// The UI element under a point of the play surface: what pick names in the UI, with the document line that built it and the style rules that dress it. A tool asks it first, then pick for the scene.
#[og::returns(
    "Null when no UI element that shows something or takes input is under the point."
)]
fn pickUi(
    /// Horizontal position in CSS pixels.
    x: f32,
    /// Vertical position in CSS pixels.
    y: f32,
) -> Option<UiPickElement>;
```

<sub>Module `probe` line 1482</sub>

<a id="member-EngineProbe-ui"></a>

#### `EngineProbe.ui`

The UI's accessibility tree as data, without a frame or coordinates: each node's ref, role, name, value, states and the actions uiAct takes on it. An agent reads it, then acts by role and name.

Also known as: ui tree, accessibility tree, semantic ui, roles and names, what can I press, list buttons

```ts
EngineProbe.ui(within?: string | null): UiTreeResult
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `within` | `string \| null` | yes | A selector whose subtree alone is listed (uiAct's target form). |

**Returns** `UiTreeResult`: `{ok: false, error}` without a UI, or when `within` names no node.

Binding symbol `og_engine_probe_ui` · publish builds: dropped

```rust
/// The UI's accessibility tree as data, without a frame or coordinates: each node's ref, role, name, value, states and the actions uiAct takes on it. An agent reads it, then acts by role and name.
#[og::aliases(
    "ui tree, accessibility tree, semantic ui, roles and names, what can I press, list buttons"
)]
#[og::returns("`{ok: false, error}` without a UI, or when `within` names no node.")]
fn ui(
    /// A selector whose subtree alone is listed (uiAct's target form).
    #[og::optional]
    within: Option<String>,
) -> UiTreeResult;
```

<sub>Module `probe` line 1492</sub>

<a id="member-EngineProbe-uiAct"></a>

#### `EngineProbe.uiAct`

Act on the UI node a selector names (`button/Resume`, `#loadout`, `dialog/Settings > slider/Music volume`) by role and name, never by coordinates: focus, activate, step, set, type, select, expand, collapse, scroll, drag or a primitive's agent action. It is injected input (a screen reader's requests, typed text, the wheel), recorded and replayed as any; it applies at the start of the next frame, so advance then ui reads what it did.

Also known as: click button, press by name, semantic action, set slider, choose option, drag item, agent action

```ts
EngineProbe.uiAct(request: UiActRequest): UiActResult
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `request` | `UiActRequest` | no | The target (required), the action (`focus` when left out) and its arguments. |

**Returns** `UiActResult`.

Binding symbol `og_engine_probe_ui_act` · publish builds: dropped

```rust
/// Act on the UI node a selector names (`button/Resume`, `#loadout`, `dialog/Settings > slider/Music volume`) by role and name, never by coordinates: focus, activate, step, set, type, select, expand, collapse, scroll, drag or a primitive's agent action. It is injected input (a screen reader's requests, typed text, the wheel), recorded and replayed as any; it applies at the start of the next frame, so advance then ui reads what it did.
#[og::aliases(
    "click button, press by name, semantic action, set slider, choose option, drag item, agent action"
)]
fn uiAct(
    /// The target (required), the action (`focus` when left out) and its arguments.
    request: UiActRequest,
) -> UiActResult;
```

<sub>Module `probe` line 1502</sub>

<a id="member-EngineProbe-logs"></a>

#### `EngineProbe.logs`

Recent probe log and warning entries (including refusal reasons from patch, reload and commands).

```ts
EngineProbe.logs(take?: boolean): ProbeLogs
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `take` | `boolean` | yes | Clear the log ring after answering. Default `false`. |

**Returns** `ProbeLogs`.

Binding symbol `og_engine_probe_logs` · publish builds: dropped

```rust
/// Recent probe log and warning entries (including refusal reasons from patch, reload and commands).
fn logs(
    /// Clear the log ring after answering.
    #[og::default(false)]
    take: bool,
) -> ProbeLogs;
```

<sub>Module `probe` line 1510</sub>

<a id="member-EngineProbe-set"></a>

#### `EngineProbe.set`

Synchronously write any reflected component or resource field (`<entity>.<Component>.<field>` or `<Resource>.<field>`) in memory using an open OGWire value. No source files change; use og set for explicit checked TS literal edits.

```ts
EngineProbe.set(target: string, value: WireValue): ProbeSetResult
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `target` | `string` | no | Target path (`<entity>.<Component>.<field>` or `<Resource>.<field>`). |
| `value` | `WireValue` | no | New reflected value. |

**Returns** `ProbeSetResult`.

Binding symbol `og_engine_probe_set` · publish builds: dropped

```rust
/// Synchronously write any reflected component or resource field (`<entity>.<Component>.<field>` or `<Resource>.<field>`) in memory using an open OGWire value. No source files change; use og set for explicit checked TS literal edits.
fn set(
    /// Target path (`<entity>.<Component>.<field>` or `<Resource>.<field>`).
    target: String,
    /// New reflected value.
    value: WireValue,
) -> ProbeSetResult;
```

<sub>Module `probe` line 1516</sub>

<a id="member-EngineProbe-get"></a>

#### `EngineProbe.get`

Synchronously read any reflected resource, resource field, entity, component, or component field.

```ts
EngineProbe.get(target: string): ProbeGetResult
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `target` | `string` | no | Target path (`<Resource>[.<field>]` or `<entity>[.<Component>[.<field>]]`). |

**Returns** `ProbeGetResult`.

Binding symbol `og_engine_probe_get` · publish builds: dropped

```rust
/// Synchronously read any reflected resource, resource field, entity, component, or component field.
fn get(
    /// Target path (`<Resource>[.<field>]` or `<entity>[.<Component>[.<field>]]`).
    target: String,
) -> ProbeGetResult;
```

<sub>Module `probe` line 1523</sub>
