<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `probe` module

The probe: the current RuntimeProbe contract (origin/packages/contracts/src/probe.ts) served natively, plus the engine's wire members.

In a page it is published on globalThis.__runtime_probe__; on native, `og` serves it as JSON-RPC 2.0 over a loopback WebSocket at /probe.

A refusal is false or null exactly as the current probe contract; a JSON-RPC error is only for a malformed call or an unknown method.

Probe entity ids are entity names; an unnamed entity is `#<index>.<generation>`.

- **TypeScript**: functions are none at module level (its members live on the types below); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! The probe: the current RuntimeProbe contract (origin/packages/contracts/src/probe.ts) served natively, plus the engine's wire members.
//! In a page it is published on globalThis.__runtime_probe__; on native, `og` serves it as JSON-RPC 2.0 over a loopback WebSocket at /probe.
//! A refusal is false or null exactly as the current probe contract; a JSON-RPC error is only for a malformed call or an unknown method.
//! Probe entity ids are entity names; an unnamed entity is `#<index>.<generation>`.
#![og::module(probe)]
  // declarations follow, each on its own page
```

<sub>Module `probe` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`PROBE_GLOBAL`](#const-PROBE_GLOBAL) | constant |  | The global the page publishes the probe on. |
| [`REPLAY_SEED_PARAM`](#const-REPLAY_SEED_PARAM) | constant |  | The page query parameter that starts a deterministic replay from a uint32 seed. |
| [`PLAYTEST_MAX_TICKS`](#const-PLAYTEST_MAX_TICKS) | constant |  | The longest playtest one request may advance, in fixed steps. |
| [`PROBE_PROGRAM_MAX_OPERATIONS`](#const-PROBE_PROGRAM_MAX_OPERATIONS) | constant |  | The most operations one probe program may carry. |
| [`PickResult`](probe/type-PickResult.md) | struct |  | What a screen point resolved to in the scene. |
| [`UiPickRule`](probe/type-UiPickRule.md) | struct |  | A style rule that dresses a picked element's part. |
| [`UiPickElement`](probe/type-UiPickElement.md) | struct |  | The UI element under a point (docs/ui.md §6): the topmost one that shows something or takes input; a layout container that draws nothing lets the point through. |
| [`AuthoredTarget`](probe/type-AuthoredTarget.md) | struct |  | A development source-edit target accepted by og set and Stage. |
| [`ProbeTunable`](probe/type-ProbeTunable.md) | struct |  | One published tunable parameter and the range it means something over. |
| [`ProbeEntityRef`](probe/type-ProbeEntityRef.md) | struct |  | One entity the probe publishes in state(). |
| [`ProbeTimings`](probe/type-ProbeTimings.md) | struct |  | The fixed timings head of state(). |
| [`ProbeTiming`](probe/type-ProbeTiming.md) | struct |  | One named span of the last tick or frame. |
| [`ProbeState`](probe/type-ProbeState.md) | struct |  | The probe's state(): a fixed head, then the game's own facts. |
| [`AdvanceOperation`](probe/type-AdvanceOperation.md) | struct |  | The advance operation's payload. |
| [`InputOperation`](probe/type-InputOperation.md) | struct |  | The input operation's payload. |
| [`PickOperation`](probe/type-PickOperation.md) | struct |  | The pick operation's payload. |
| [`EntityOperation`](probe/type-EntityOperation.md) | struct |  | The entity operation's payload. |
| [`ExpectOperation`](probe/type-ExpectOperation.md) | struct |  | The expect operation's payload. |
| [`ProbeOperation`](probe/type-ProbeOperation.md) | union |  | One operation of a probe program, which runs in one evaluation so a scripted segment costs one round trip. |
| [`UiOperation`](probe/type-UiOperation.md) | struct |  | The ui operation's payload. |
| [`UiVerb`](probe/type-UiVerb.md) | enum |  | What uiAct may do to a node: each is injected input a screen reader's request, typed text or the wheel is made of, applied at the start of the next frame. |
| [`UiActRequest`](probe/type-UiActRequest.md) | struct |  | One semantic UI action (uiAct, the run op ui_act, the command channel's `ui:` step). |
| [`UiCandidate`](probe/type-UiCandidate.md) | struct |  | A node a selector could mean, when it named none or several. |
| [`UiHoldState`](probe/type-UiHoldState.md) | struct |  | A control's hold-to-confirm timing, in UI presentation time. |
| [`UiNode`](probe/type-UiNode.md) | struct |  | One node of the UI's accessibility tree, as ui lists it. |
| [`UiTreeResult`](probe/type-UiTreeResult.md) | struct |  | The UI's accessibility tree as a screen reader walks it. |
| [`UiActResult`](probe/type-UiActResult.md) | struct |  | What uiAct did. |
| [`ProbeProgramResult`](probe/type-ProbeProgramResult.md) | struct |  | What a program observed: one answer per operation that ran. |
| [`Hello`](probe/type-Hello.md) | struct |  | The wire's hello: who is speaking. |
| [`BuildProfile`](probe/type-BuildProfile.md) | enum |  | The build configuration; publish builds keep only the player-facing probe members. |
| [`CAPTURE_FIT`](#const-CAPTURE_FIT) | constant |  | The long side capture, marks and key frames fit an image to unless asked otherwise: a whole frame a model reads in few tokens; a detail is cut at full resolution as its own image (capture's region). |
| [`Capture`](probe/type-Capture.md) | struct |  | A captured frame. |
| [`Viewpoint`](probe/type-Viewpoint.md) | struct |  | A camera to capture from (captureViews), in world units. |
| [`ViewFrame`](probe/type-ViewFrame.md) | struct |  | One viewpoint's frame of captureViews. |
| [`ViewFrames`](probe/type-ViewFrames.md) | struct |  | The frames of one tick from several viewpoints. |
| [`MarkRect`](probe/type-MarkRect.md) | struct |  | A mark's box in the PNG's pixels. |
| [`Mark`](probe/type-Mark.md) | struct |  | One numbered box of a marked capture (Set-of-Mark): what it is and where a person would change it. |
| [`MarksDesc`](probe/type-MarksDesc.md) | desc struct |  | What marks draws: the capture's size and fit, which kinds it marks and how many. |
| [`MarkedCapture`](probe/type-MarkedCapture.md) | struct |  | A capture with numbered boxes drawn over its UI elements and entities, and what each number is. |
| [`RunEvent`](probe/type-RunEvent.md) | struct |  | One thing that happened in a run, at its tick. |
| [`RunTimeline`](probe/type-RunTimeline.md) | struct |  | What happened since the last timeline call, in order. |
| [`Heard`](probe/type-Heard.md) | struct |  | What the host's mixer rendered last: the audio up to the current tick. |
| [`ProbeHeap`](probe/type-ProbeHeap.md) | struct |  | The engine's allocator, counted (both hosts install a counting global allocator). |
| [`ProbeWorldMemory`](probe/type-ProbeWorldMemory.md) | struct |  | The world's size. |
| [`ProbeStreamMemory`](probe/type-ProbeStreamMemory.md) | struct |  | The streaming memory budget (og.stream.budget): what the admitted groups' assets take. |
| [`ProbeMemory`](probe/type-ProbeMemory.md) | struct |  | What the engine holds, in one shape on both hosts; a figure a host cannot read is null. |
| [`SweepDesc`](probe/type-SweepDesc.md) | desc struct |  | A parameter sweep: for each value, restore the snapshot taken at the call, patch, advance and capture. |
| [`SweepFrame`](probe/type-SweepFrame.md) | struct |  | One frame of a sweep. |
| [`SweepResult`](probe/type-SweepResult.md) | struct |  | A sweep's frames, one per value. |
| [`ReloadReport`](probe/type-ReloadReport.md) | struct |  | What a hot reload did. |
| [`SnapshotInfo`](probe/type-SnapshotInfo.md) | struct |  | A snapshot of the whole world (components, resources, Rng states, pending events) kept in the running process. |
| [`DumpKind`](probe/type-DumpKind.md) | enum |  | What dump() reports. |
| [`DumpDesc`](probe/type-DumpDesc.md) | desc struct |  | What to dump. |
| [`ArchetypeDump`](probe/type-ArchetypeDump.md) | struct |  | One archetype table. |
| [`SystemDump`](probe/type-SystemDump.md) | struct |  | One system: declared access, matched count, and timing (ms, totalMs, runs) when the host supplies a clock. |
| [`WorldDump`](probe/type-WorldDump.md) | struct |  | The world: tables, systems, resources. |
| [`EntityDump`](probe/type-EntityDump.md) | struct |  | One entity. |
| [`DrawReason`](probe/type-DrawReason.md) | enum |  | Why the main camera draws an entity or not, the first that holds. |
| [`Visibility`](probe/type-Visibility.md) | struct |  | One entity's verdict in the main camera's cull of the last frame drawn, as the culls that drew it decided (the GPU's with occlusion, or the CPU's). |
| [`DrawnEntity`](probe/type-DrawnEntity.md) | struct |  | One entity of dump_drawn. |
| [`DrawnDump`](probe/type-DrawnDump.md) | struct |  | What the main camera's cull kept of the last frame drawn (dump_drawn, as Visibility): every entity with something to draw, in entity order. |
| [`EntityPrefab`](probe/type-EntityPrefab.md) | struct |  | Where an entity placed from a prefab came from (its og.PrefabLink, resolved) and what its instance overrides. |
| [`DescribedPrefab`](probe/type-DescribedPrefab.md) | struct |  | The instances of one prefab in the world. |
| [`UiElement`](probe/type-UiElement.md) | struct |  | One UI element with its bounds. |
| [`UiSurface`](probe/type-UiSurface.md) | struct |  | The surface UI bounds are laid out on. |
| [`UiDump`](probe/type-UiDump.md) | struct |  | The UI tree, flattened in draw order. |
| [`DesyncDump`](probe/type-DesyncDump.md) | struct |  | The first desync of this peer's lockstep session (og.net), as `dump_desync` writes it. |
| [`LayersDump`](probe/type-LayersDump.md) | struct |  | The UI layer stack alone (docs/ui.md §6). |
| [`MotionDump`](probe/type-MotionDump.md) | struct |  | The UI motion alone (docs/ui.md §6): each element in a visual state or animating, with its states, what is moving, what plays and whether it is leaving. |
| [`SubsystemDump`](probe/type-SubsystemDump.md) | struct |  | A dump a subsystem registered (`physics`, `render`, `audio`, ...), as its `dump_<name>` command writes it. |
| [`DumpResult`](probe/type-DumpResult.md) | union |  | A dump, tagged by its kind. |
| [`ScreenBox`](probe/type-ScreenBox.md) | struct |  | A box on the play surface. |
| [`ScreenPoint`](probe/type-ScreenPoint.md) | struct |  | A point on the play surface. |
| [`DescribedEntity`](probe/type-DescribedEntity.md) | struct |  | One entity the frame shows, from the entity-id pass (a CPU rasterisation of the frame's meshes, skinned meshes and world sprites at a quarter of its pixels). |
| [`DescribedJoint`](probe/type-DescribedJoint.md) | struct |  | One joint of a described skeleton, projected from its posed node through the frame's camera. |
| [`DescribedView`](probe/type-DescribedView.md) | struct |  | A secondary camera (og.CameraView, og.Mirror) and what its image shows: its own entity-id pass, from its eye and on its layers, at a quarter of its image's pixels, whatever its `every`. |
| [`DescribedUi`](probe/type-DescribedUi.md) | struct |  | One UI element as describe lists it (the tree dump_ui writes). |
| [`DescribedCamera`](probe/type-DescribedCamera.md) | struct |  | The camera as drawn, with its shake. |
| [`PassSize`](probe/type-PassSize.md) | struct |  | The entity-id pass's size. |
| [`Description`](probe/type-Description.md) | struct |  | The frame as data: deterministic, the same JSON on every host and backend for the same world. |
| [`ExpectStatus`](probe/type-ExpectStatus.md) | enum |  | How an expectation came out. |
| [`ExpectResult`](probe/type-ExpectResult.md) | struct |  | One evaluated expectation. |
| [`ExpectReport`](probe/type-ExpectReport.md) | struct |  | The expectations evaluated since the last call. |
| [`ProbeLogEntry`](probe/type-ProbeLogEntry.md) | struct |  | One probe log or warning entry. |
| [`ProbeLogs`](probe/type-ProbeLogs.md) | struct |  | Recent probe logs and warnings (up to 512 entries). |
| [`ProbeSetResult`](probe/type-ProbeSetResult.md) | struct |  | Outcome of a synchronous probe set call. |
| [`ProbeGetResult`](probe/type-ProbeGetResult.md) | struct |  | Outcome of a synchronous probe get call. |
| [`RuntimeProbe`](probe/type-RuntimeProbe.md) | interface |  | the current RuntimeProbe contract, member for member. |
| [`EngineProbe`](probe/type-EngineProbe.md) | interface |  | The engine's current probe shape and wire members of the loopback WebSocket and the in-page request ring; peers must share the exact engine build identity. |

## Constants

| Constant | Type | Value | Doc |
|---|---|---|---|
| <a id="const-PROBE_GLOBAL"></a>`PROBE_GLOBAL` | `string` | `"__runtime_probe__"` | The global the page publishes the probe on. |
| <a id="const-REPLAY_SEED_PARAM"></a>`REPLAY_SEED_PARAM` | `string` | `"replay-seed"` | The page query parameter that starts a deterministic replay from a uint32 seed. |
| <a id="const-PLAYTEST_MAX_TICKS"></a>`PLAYTEST_MAX_TICKS` | `number` | `3600` | The longest playtest one request may advance, in fixed steps. |
| <a id="const-PROBE_PROGRAM_MAX_OPERATIONS"></a>`PROBE_PROGRAM_MAX_OPERATIONS` | `number` | `256` | The most operations one probe program may carry. |
| <a id="const-CAPTURE_FIT"></a>`CAPTURE_FIT` | `number` | `1280` | The long side capture, marks and key frames fit an image to unless asked otherwise: a whole frame a model reads in few tokens; a detail is cut at full resolution as its own image (capture's region). |

```rust
/// The global the page publishes the probe on.
pub const PROBE_GLOBAL: String = "__runtime_probe__";
```

<sub>Module `probe` line 7</sub>

```rust
/// The page query parameter that starts a deterministic replay from a uint32 seed.
pub const REPLAY_SEED_PARAM: String = "replay-seed";
```

<sub>Module `probe` line 10</sub>

```rust
/// The longest playtest one request may advance, in fixed steps.
pub const PLAYTEST_MAX_TICKS: u32 = 3600;
```

<sub>Module `probe` line 13</sub>

```rust
/// The most operations one probe program may carry.
pub const PROBE_PROGRAM_MAX_OPERATIONS: u32 = 256;
```

<sub>Module `probe` line 16</sub>

```rust
/// The long side capture, marks and key frames fit an image to unless asked otherwise: a whole frame a model reads in few tokens; a detail is cut at full resolution as its own image (capture's region).
pub const CAPTURE_FIT: u32 = 1280;
```

<sub>Module `probe` line 411</sub>
