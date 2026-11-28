<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `stream` module

Named groups load one pack each, by priority within a memory budget (256 MiB by default). Resident means pack readiness. Models stay hidden until textures are prepared; StreamStatus.ready is presentation-only and nondeterministic. Physics keeps proxy meshes, independent of texture progress.

World cells (og.StreamCell) stream entities: a cell's sub-scene spawns while an og.StreamAnchor is near and despawns when none is, decided from world state as each tick starts; its state is world state.

- **TypeScript**: functions are the namespace `og.stream`; components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! Named groups load one pack each, by priority within a memory budget (256 MiB by default). Resident means pack readiness. Models stay hidden until textures are prepared; StreamStatus.ready is presentation-only and nondeterministic. Physics keeps proxy meshes, independent of texture progress.
//! World cells (og.StreamCell) stream entities: a cell's sub-scene spawns while an og.StreamAnchor is near and despawns when none is, decided from world state as each tick starts; its state is world state.
#![og::module(stream)]
  // declarations follow, each on its own page
```

<sub>Module `stream` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`og.StreamCell`](stream/record-StreamCell.md) | component |  | A world cell: loads its sub-scene's entities while an og.StreamAnchor is near its box, and despawns them when none is (the module's doc). |
| [`og.StreamAnchor`](stream/record-StreamAnchor.md) | component |  | What loads cells: every entity with one (the player, a vehicle, each player of a networked game) loads the cells within their StreamCell.load of it, from its world position. |
| [`og.CellMember`](stream/record-CellMember.md) | component |  | Which cell an entity came from: every entity a cell's sub-scene spawns carries one, and when the cell unloads every entity naming it, with its descendants, is despawned, wherever it has moved. |
| [`og.CellEvent`](stream/record-CellEvent.md) | event |  | A cell loaded or unloaded: sent in the tick it happened, before any system runs, so the tick's systems read it with the cell's entities already spawned (or despawned). |
| [`StreamState`](stream/type-StreamState.md) | enum |  | Where a streaming group is. |
| [`STREAM_UNLOADED`](#const-STREAM_UNLOADED) | constant |  | `StreamEvent.state`: the group is unloaded (StreamState unloaded). |
| [`STREAM_QUEUED`](#const-STREAM_QUEUED) | constant |  | `StreamEvent.state`: the group waits for room in the budget (StreamState queued). |
| [`STREAM_LOADING`](#const-STREAM_LOADING) | constant |  | `StreamEvent.state`: the group's pack is being read (StreamState loading). |
| [`STREAM_RESIDENT`](#const-STREAM_RESIDENT) | constant |  | `StreamEvent.state`: the group's pack is available (StreamState resident), independently of texture worker progress. |
| [`STREAM_FAILED`](#const-STREAM_FAILED) | constant |  | `StreamEvent.state`: the group failed (StreamState failed; og.stream.status says why). |
| [`og.StreamEvent`](stream/record-StreamEvent.md) | event |  | A group changed state: sent by og.stream at the start of the tick after the change. |
| [`StreamStatus`](stream/type-StreamStatus.md) | struct |  | One streaming group. |
| [`StreamBudget`](stream/type-StreamBudget.md) | struct |  | The streaming memory budget and every group. |
| [`og.stream.status`](stream/fn-status.md) | function | `(world: World, group: string): Result<StreamStatus>` | One streaming group's state. |
| [`og.stream.request`](stream/fn-request.md) | function | `(world: World, group: string): Result<void>` | Ask for a group (any trigger) until og.stream.release: it loads from the next tick boundary, within the budget by its priority. |
| [`og.stream.release`](stream/fn-release.md) | function | `(world: World, group: string): Result<void>` | Stop asking for a group; it unloads at the next tick boundary unless its trigger still wants it. |
| [`og.stream.budget`](stream/fn-budget.md) | function | `(world: World): Result<StreamBudget>` | The memory budget, what the groups take now, the peak and every group. |
| [`og.stream.setBudget`](stream/fn-setBudget.md) | function | `(world: World, bytes: number): Result<void>` | Set the memory budget from the next tick boundary; a lower one evicts the lowest-priority groups until the rest fit. |

## Constants

| Constant | Type | Value | Doc |
|---|---|---|---|
| <a id="const-STREAM_UNLOADED"></a>`STREAM_UNLOADED` | `number` | `0` | `StreamEvent.state`: the group is unloaded (StreamState unloaded). |
| <a id="const-STREAM_QUEUED"></a>`STREAM_QUEUED` | `number` | `1` | `StreamEvent.state`: the group waits for room in the budget (StreamState queued). |
| <a id="const-STREAM_LOADING"></a>`STREAM_LOADING` | `number` | `2` | `StreamEvent.state`: the group's pack is being read (StreamState loading). |
| <a id="const-STREAM_RESIDENT"></a>`STREAM_RESIDENT` | `number` | `3` | `StreamEvent.state`: the group's pack is available (StreamState resident), independently of texture worker progress. |
| <a id="const-STREAM_FAILED"></a>`STREAM_FAILED` | `number` | `4` | `StreamEvent.state`: the group failed (StreamState failed; og.stream.status says why). |

```rust
/// `StreamEvent.state`: the group is unloaded (StreamState unloaded).
pub const STREAM_UNLOADED: u32 = 0;
```

<sub>Module `stream` line 78</sub>

```rust
/// `StreamEvent.state`: the group waits for room in the budget (StreamState queued).
pub const STREAM_QUEUED: u32 = 1;
```

<sub>Module `stream` line 81</sub>

```rust
/// `StreamEvent.state`: the group's pack is being read (StreamState loading).
pub const STREAM_LOADING: u32 = 2;
```

<sub>Module `stream` line 84</sub>

```rust
/// `StreamEvent.state`: the group's pack is available (StreamState resident), independently of texture worker progress.
pub const STREAM_RESIDENT: u32 = 3;
```

<sub>Module `stream` line 87</sub>

```rust
/// `StreamEvent.state`: the group failed (StreamState failed; og.stream.status says why).
pub const STREAM_FAILED: u32 = 4;
```

<sub>Module `stream` line 90</sub>
