<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-RuntimeProbe"></a>

### `RuntimeProbe` (interface)

the current RuntimeProbe contract, member for member. Every member answers synchronously with JSON-serialisable values.

```rust
/// the current RuntimeProbe contract, member for member. Every member answers synchronously with JSON-serialisable values.
#[og::publish(false)]
pub trait RuntimeProbe {
  // members follow, each quoted below
```

<sub>Module `probe` line 1269</sub>

<a id="member-RuntimeProbe-engineBuild"></a>

#### `RuntimeProbe.engineBuild` (property)

Exact source-derived engine build identity (SHA-256), shared by native and web. No layout or protocol revision.

```ts
readonly engineBuild: string
```

Binding symbol `og_runtime_probe_get_engine_build` · publish builds: kept

```rust
/// Exact source-derived engine build identity (SHA-256), shared by native and web. No layout or protocol revision.
#[og::prop]
#[og::publish(true)]
const engineBuild: String;
```

<sub>Module `probe` line 1272</sub>

<a id="member-RuntimeProbe-tick"></a>

#### `RuntimeProbe.tick`

Fixed steps the world has taken since load.

```ts
RuntimeProbe.tick(): number
```

**Returns** `number`.

Binding symbol `og_runtime_probe_tick` · publish builds: kept

```rust
/// Fixed steps the world has taken since load.
#[og::publish(true)]
fn tick() -> u32;
```

<sub>Module `probe` line 1276</sub>

<a id="member-RuntimeProbe-state"></a>

#### `RuntimeProbe.state`

A JSON snapshot: the fixed timings head, then the game's own facts.

```ts
RuntimeProbe.state(): ProbeState
```

**Returns** `ProbeState`.

Binding symbol `og_runtime_probe_state` · publish builds: kept

```rust
/// A JSON snapshot: the fixed timings head, then the game's own facts.
#[og::publish(true)]
fn state() -> ProbeState;
```

<sub>Module `probe` line 1279</sub>

<a id="member-RuntimeProbe-advance"></a>

#### `RuntimeProbe.advance`

Take whole fixed steps regardless of the wall clock.

```ts
RuntimeProbe.advance(steps: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `steps` | `number` | no | Fixed steps, at most PLAYTEST_MAX_TICKS. |

**Returns** `number`: The tick after the steps.

Binding symbol `og_runtime_probe_advance` · publish builds: dropped

```rust
/// Take whole fixed steps regardless of the wall clock.
#[og::custom]
#[og::returns("The tick after the steps.")]
fn advance(
    /// Fixed steps, at most PLAYTEST_MAX_TICKS.
    steps: u32,
) -> u32;
```

<sub>Module `probe` line 1282</sub>

<a id="member-RuntimeProbe-pause"></a>

#### `RuntimeProbe.pause`

Hold the wall-clock loop; advance still steps.

```ts
RuntimeProbe.pause(): boolean
```

**Returns** `boolean`.

Binding symbol `og_runtime_probe_pause` · publish builds: dropped

```rust
/// Hold the wall-clock loop; advance still steps.
fn pause() -> bool;
```

<sub>Module `probe` line 1289</sub>

<a id="member-RuntimeProbe-resume"></a>

#### `RuntimeProbe.resume`

Release the wall-clock loop.

```ts
RuntimeProbe.resume(): boolean
```

**Returns** `boolean`.

Binding symbol `og_runtime_probe_resume` · publish builds: dropped

```rust
/// Release the wall-clock loop.
fn resume() -> bool;
```

<sub>Module `probe` line 1291</sub>

<a id="member-RuntimeProbe-input"></a>

#### `RuntimeProbe.input`

One event through the input layer's own path.

```ts
RuntimeProbe.input(event: InjectedInput): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `event` | `InjectedInput` | no | The event. |

**Returns** `boolean`: False is a refusal.

Binding symbol `og_runtime_probe_input` · publish builds: kept

```rust
/// One event through the input layer's own path.
#[og::publish(true)]
#[og::returns("False is a refusal.")]
fn input(
    /// The event.
    event: InjectedInput,
) -> bool;
```

<sub>Module `probe` line 1293</sub>

<a id="member-RuntimeProbe-accepted"></a>

#### `RuntimeProbe.accepted`

Page events (keyboard, pointer, wheel) the input layer accepted since load.

```ts
RuntimeProbe.accepted(): number
```

**Returns** `number`.

Binding symbol `og_runtime_probe_accepted` · publish builds: dropped

```rust
/// Page events (keyboard, pointer, wheel) the input layer accepted since load.
fn accepted() -> u32;
```

<sub>Module `probe` line 1300</sub>

<a id="member-RuntimeProbe-pick"></a>

#### `RuntimeProbe.pick`

The scene entity under a point of the play surface, and the UI element over it (pickUi's answer) outside a publish build.

```ts
RuntimeProbe.pick(x: number, y: number): PickResult | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | Horizontal position in CSS pixels. |
| `y` | `number` | no | Vertical position in CSS pixels. |

**Returns** `PickResult | null`: Null when nothing is under the point.

Binding symbol `og_runtime_probe_pick` · publish builds: kept

```rust
/// The scene entity under a point of the play surface, and the UI element over it (pickUi's answer) outside a publish build.
#[og::publish(true)]
#[og::returns("Null when nothing is under the point.")]
fn pick(
    /// Horizontal position in CSS pixels.
    x: f32,
    /// Vertical position in CSS pixels.
    y: f32,
) -> Option<PickResult>;
```

<sub>Module `probe` line 1302</sub>

<a id="member-RuntimeProbe-entity"></a>

#### `RuntimeProbe.entity`

One entity's published parameters: its tunable fields as `Component.field` keys.

```ts
RuntimeProbe.entity(id: string): Readonly<Record<string, WireValue>> | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `string` | no | The probe id. |

**Returns** `Readonly<Record<string, WireValue>> | null`: Null for an unknown entity.

Binding symbol `og_runtime_probe_entity` · publish builds: kept

```rust
/// One entity's published parameters: its tunable fields as `Component.field` keys.
#[og::publish(true)]
#[og::returns("Null for an unknown entity.")]
fn entity(
    /// The probe id.
    id: String,
) -> Option<Map<WireValue>>;
```

<sub>Module `probe` line 1311</sub>

<a id="member-RuntimeProbe-bounds"></a>

#### `RuntimeProbe.bounds`

The ranges and authored source-edit targets of one entity's tunable fields. Targets are development-only; the probe never writes source.

```ts
RuntimeProbe.bounds(id: string): Readonly<Record<string, ProbeTunable>> | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `string` | no | The probe id. |

**Returns** `Readonly<Record<string, ProbeTunable>> | null`: Null for an unknown entity.

Binding symbol `og_runtime_probe_bounds` · publish builds: dropped

```rust
/// The ranges and authored source-edit targets of one entity's tunable fields. Targets are development-only; the probe never writes source.
#[og::returns("Null for an unknown entity.")]
fn bounds(
    /// The probe id.
    id: String,
) -> Option<Map<ProbeTunable>>;
```

<sub>Module `probe` line 1318</sub>

<a id="member-RuntimeProbe-patch"></a>

#### `RuntimeProbe.patch`

Move one tunable field for this run only; it applies within one frame. The probe never writes project files.

```ts
RuntimeProbe.patch(id: string, parameter: string, value: WireValue): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `string` | no | The probe id. |
| `parameter` | `string` | no | The field, as `Health.hp`. |
| `value` | `WireValue` | no | The new value. |

**Returns** `boolean`: False is a refusal.

Binding symbol `og_runtime_probe_patch` · publish builds: dropped

```rust
/// Move one tunable field for this run only; it applies within one frame. The probe never writes project files.
#[og::returns("False is a refusal.")]
fn patch(
    /// The probe id.
    id: String,
    /// The field, as `Health.hp`.
    parameter: String,
    /// The new value.
    value: WireValue,
) -> bool;
```

<sub>Module `probe` line 1324</sub>

<a id="member-RuntimeProbe-run"></a>

#### `RuntimeProbe.run`

Run a program of the members above in order, stopping at the first refusal.

```ts
RuntimeProbe.run(program: readonly ProbeOperation[]): ProbeProgramResult
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `program` | `readonly ProbeOperation[]` | no | At most PROBE_PROGRAM_MAX_OPERATIONS operations. |

**Returns** `ProbeProgramResult`.

Binding symbol `og_runtime_probe_run` · publish builds: dropped

```rust
/// Run a program of the members above in order, stopping at the first refusal.
#[og::custom]
fn run(
    /// At most PROBE_PROGRAM_MAX_OPERATIONS operations.
    program: List<ProbeOperation>,
) -> ProbeProgramResult;
```

<sub>Module `probe` line 1334</sub>
