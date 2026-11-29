<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="record-Pointers"></a>

### `og.Pointers` (resource)

Every pointer on the play surface at once, at the start of this tick (og-input's og.Pointers): a touch stick and a touch button can be held together. Pointer 0 is og.Input's pointer; ids 1 to 4 are further touches, in the order they landed (the lowest free id).

Edges last exactly one tick, as og.Input's do. Masks are bit `id`; read them through the methods.

Token `og.Pointers`, registered under the schema name `og.Pointers`; its value type is `Pointers`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `heldMask` | `number` | `0` | — | — | read only | Pointers held down, as a mask. |
| `justPressedMask` | `number` | `0` | — | — | read only | Pointers that went down this tick. |
| `justReleasedMask` | `number` | `0` | — | — | read only | Pointers that went up this tick. |
| `releaseNextMask` | `number` | `0` | — | — | read only | Pointers a click releases at the end of the next tick. |
| `position0` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 0 is. |
| `position1` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 1 is. |
| `position2` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 2 is. |
| `position3` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 3 is. |
| `position4` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 4 is. |
| `start0` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 0 went down. |
| `start1` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 1 went down. |
| `start2` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 2 went down. |
| `start3` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 3 went down. |
| `start4` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Where pointer 4 went down. |
| `movement` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only | The mouse's relative movement this tick: the sum of pointer 0's movementX, movementY since the last tick (y down), zero again when the tick ends. It keeps coming while the pointer is locked (og.PointerLock) and the position stands still; headless, only injected movementX/Y moves it. |

```rust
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
```

<sub>Module `input` line 1158</sub>

<a id="member-Pointers-down"></a>

#### `Pointers.down`

Whether a pointer is down.

```ts
Pointers.down(id: number): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `number` | no | The pointer, 0 to 4. |

**Returns** `boolean`.

Binding symbol `og_pointers_down` · publish builds: kept

```rust
/// Whether a pointer is down.
pub fn down(
    /// The pointer, 0 to 4.
    id: u32,
) -> bool {
}
```

<sub>Module `input` line 1231</sub>

<a id="member-Pointers-justPressed"></a>

#### `Pointers.justPressed`

Whether a pointer went down this tick.

```ts
Pointers.justPressed(id: number): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `number` | no | The pointer, 0 to 4. |

**Returns** `boolean`.

Binding symbol `og_pointers_just_pressed` · publish builds: kept

```rust
/// Whether a pointer went down this tick.
pub fn justPressed(
    /// The pointer, 0 to 4.
    id: u32,
) -> bool {
}
```

<sub>Module `input` line 1237</sub>

<a id="member-Pointers-justReleased"></a>

#### `Pointers.justReleased`

Whether a pointer went up this tick.

```ts
Pointers.justReleased(id: number): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `number` | no | The pointer, 0 to 4. |

**Returns** `boolean`.

Binding symbol `og_pointers_just_released` · publish builds: kept

```rust
/// Whether a pointer went up this tick.
pub fn justReleased(
    /// The pointer, 0 to 4.
    id: u32,
) -> bool {
}
```

<sub>Module `input` line 1243</sub>

<a id="member-Pointers-position"></a>

#### `Pointers.position`

Where a pointer is, in CSS pixels.

```ts
Pointers.position(id: number): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `number` | no | The pointer, 0 to 4. |

**Returns** `Vector2`.

Binding symbol `og_pointers_position` · publish builds: kept

```rust
/// Where a pointer is, in CSS pixels.
pub fn position(
    /// The pointer, 0 to 4.
    id: u32,
) -> Vector2 {
}
```

<sub>Module `input` line 1249</sub>

<a id="member-Pointers-start"></a>

#### `Pointers.start`

Where a pointer went down, in CSS pixels: a touch control claims the pointers that started on it.

```ts
Pointers.start(id: number): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `number` | no | The pointer, 0 to 4. |

**Returns** `Vector2`.

Binding symbol `og_pointers_start` · publish builds: kept

```rust
/// Where a pointer went down, in CSS pixels: a touch control claims the pointers that started on it.
pub fn start(
    /// The pointer, 0 to 4.
    id: u32,
) -> Vector2 {
}
```

<sub>Module `input` line 1255</sub>

<a id="member-Pointers-count"></a>

#### `Pointers.count`

How many pointers are held.

```ts
Pointers.count(): number
```

**Returns** `number`.

Binding symbol `og_pointers_count` · publish builds: kept

```rust
/// How many pointers are held.
pub fn count() -> u32 {}
```

<sub>Module `input` line 1261</sub>
