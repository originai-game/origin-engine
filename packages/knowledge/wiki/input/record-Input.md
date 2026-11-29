<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="record-Input"></a>

### `og.Input` (resource)

The input state at the start of this tick (og-input's og.Input). Edges (justPressed, justReleased) last exactly one tick; read the state through the methods.

Key sets are 128 bits over og-input's KEY_CODES (KeyboardEvent.code names): code i is bit i % 32 of word i / 32. Button masks: left 1, middle 2, right 4.

Token `og.Input`, registered under the schema name `og.Input`; its value type is `Input`.

#### Pointer

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pointer` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | The pointer position. |
| `pointerInside` | `boolean` | `false` | — | — | read only | Whether a pointer event has placed the pointer over the play surface. |
| `wheel` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only | Scroll accumulated during this tick, the browser's wheel deltas summed: x positive scrolls right, y positive scrolls down (the wheel rolled towards the player). An action's `wheel.y` control reads it the other way up, in notches. |
| `buttons` | `number` | `0` | — | — | read only | Held pointer buttons, as a mask. |
| `buttonsJustPressed` | `number` | `0` | — | — | read only | Buttons that went down this tick. |
| `buttonsJustReleased` | `number` | `0` | — | — | read only | Buttons that went up this tick. |
| `buttonsReleaseNext` | `number` | `0` | — | — | read only | Buttons a click releases at the end of the next tick. |

#### Keys held

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `keys0` | `number` | `0` | — | — | read only | Held keys, word 0: codes 0 to 31 of KEY_CODES. |
| `keys1` | `number` | `0` | — | — | read only | Held keys, word 1: codes 32 to 63 of KEY_CODES. |
| `keys2` | `number` | `0` | — | — | read only | Held keys, word 2: codes 64 to 95 of KEY_CODES. |
| `keys3` | `number` | `0` | — | — | read only | Held keys, word 3: codes 96 to 127 of KEY_CODES. |

#### Keys that went down this tick

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `justPressed0` | `number` | `0` | — | — | read only | Keys that went down this tick, word 0: codes 0 to 31 of KEY_CODES. |
| `justPressed1` | `number` | `0` | — | — | read only | Keys that went down this tick, word 1: codes 32 to 63 of KEY_CODES. |
| `justPressed2` | `number` | `0` | — | — | read only | Keys that went down this tick, word 2: codes 64 to 95 of KEY_CODES. |
| `justPressed3` | `number` | `0` | — | — | read only | Keys that went down this tick, word 3: codes 96 to 127 of KEY_CODES. |

#### Keys that went up this tick

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `justReleased0` | `number` | `0` | — | — | read only | Keys that went up this tick, word 0: codes 0 to 31 of KEY_CODES. |
| `justReleased1` | `number` | `0` | — | — | read only | Keys that went up this tick, word 1: codes 32 to 63 of KEY_CODES. |
| `justReleased2` | `number` | `0` | — | — | read only | Keys that went up this tick, word 2: codes 64 to 95 of KEY_CODES. |
| `justReleased3` | `number` | `0` | — | — | read only | Keys that went up this tick, word 3: codes 96 to 127 of KEY_CODES. |

#### Keys a press releases next tick

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `releaseNext0` | `number` | `0` | — | — | read only | Keys a press releases at the end of the next tick, word 0: codes 0 to 31 of KEY_CODES. |
| `releaseNext1` | `number` | `0` | — | — | read only | Keys a press releases at the end of the next tick, word 1: codes 32 to 63 of KEY_CODES. |
| `releaseNext2` | `number` | `0` | — | — | read only | Keys a press releases at the end of the next tick, word 2: codes 64 to 95 of KEY_CODES. |
| `releaseNext3` | `number` | `0` | — | — | read only | Keys a press releases at the end of the next tick, word 3: codes 96 to 127 of KEY_CODES. |

```rust
/// The input state at the start of this tick (og-input's og.Input). Edges (justPressed, justReleased) last exactly one tick; read the state through the methods.
/// Key sets are 128 bits over og-input's KEY_CODES (KeyboardEvent.code names): code i is bit i % 32 of word i / 32. Button masks: left 1, middle 2, right 4.
#[og::resource]
pub struct Input {
    #[og::group("Pointer")]
    /// The pointer position.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub pointer: Vector2,
    /// Whether a pointer event has placed the pointer over the play surface.
    #[og::readonly]
    pub pointerInside: bool,
    /// Scroll accumulated during this tick, the browser's wheel deltas summed: x positive scrolls right, y positive scrolls down (the wheel rolled towards the player). An action's `wheel.y` control reads it the other way up, in notches.
    #[og::unit(cssPx)]
    #[og::readonly]
    pub wheel: Vector2,
    /// Held pointer buttons, as a mask.
    #[og::readonly]
    pub buttons: u32,
    /// Buttons that went down this tick.
    #[og::readonly]
    pub buttonsJustPressed: u32,
    /// Buttons that went up this tick.
    #[og::readonly]
    pub buttonsJustReleased: u32,
    /// Buttons a click releases at the end of the next tick.
    #[og::readonly]
    pub buttonsReleaseNext: u32,
    #[og::group("Keys held")]
    /// Held keys, word 0: codes 0 to 31 of KEY_CODES.
    #[og::readonly]
    pub keys0: u32,
    /// Held keys, word 1: codes 32 to 63 of KEY_CODES.
    #[og::readonly]
    pub keys1: u32,
    /// Held keys, word 2: codes 64 to 95 of KEY_CODES.
    #[og::readonly]
    pub keys2: u32,
    /// Held keys, word 3: codes 96 to 127 of KEY_CODES.
    #[og::readonly]
    pub keys3: u32,
    #[og::group("Keys that went down this tick")]
    /// Keys that went down this tick, word 0: codes 0 to 31 of KEY_CODES.
    #[og::readonly]
    pub justPressed0: u32,
    /// Keys that went down this tick, word 1: codes 32 to 63 of KEY_CODES.
    #[og::readonly]
    pub justPressed1: u32,
    /// Keys that went down this tick, word 2: codes 64 to 95 of KEY_CODES.
    #[og::readonly]
    pub justPressed2: u32,
    /// Keys that went down this tick, word 3: codes 96 to 127 of KEY_CODES.
    #[og::readonly]
    pub justPressed3: u32,
    #[og::group("Keys that went up this tick")]
    /// Keys that went up this tick, word 0: codes 0 to 31 of KEY_CODES.
    #[og::readonly]
    pub justReleased0: u32,
    /// Keys that went up this tick, word 1: codes 32 to 63 of KEY_CODES.
    #[og::readonly]
    pub justReleased1: u32,
    /// Keys that went up this tick, word 2: codes 64 to 95 of KEY_CODES.
    #[og::readonly]
    pub justReleased2: u32,
    /// Keys that went up this tick, word 3: codes 96 to 127 of KEY_CODES.
    #[og::readonly]
    pub justReleased3: u32,
    #[og::group("Keys a press releases next tick")]
    /// Keys a press releases at the end of the next tick, word 0: codes 0 to 31 of KEY_CODES.
    #[og::readonly]
    pub releaseNext0: u32,
    /// Keys a press releases at the end of the next tick, word 1: codes 32 to 63 of KEY_CODES.
    #[og::readonly]
    pub releaseNext1: u32,
    /// Keys a press releases at the end of the next tick, word 2: codes 64 to 95 of KEY_CODES.
    #[og::readonly]
    pub releaseNext2: u32,
    /// Keys a press releases at the end of the next tick, word 3: codes 96 to 127 of KEY_CODES.
    #[og::readonly]
    pub releaseNext3: u32,
}
```

<sub>Module `input` line 1014</sub>

<a id="member-Input-down"></a>

#### `Input.down`

Whether a key is down.

```ts
Input.down(key: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `key` | `string` | no | A KeyboardEvent.code name, such as KeyW or Space. |

**Returns** `boolean`.

Binding symbol `og_input_down` · publish builds: kept

```rust
/// Whether a key is down.
pub fn down(
    /// A KeyboardEvent.code name, such as KeyW or Space.
    key: String,
) -> bool {
}
```

<sub>Module `input` line 1098</sub>

<a id="member-Input-justPressed"></a>

#### `Input.justPressed`

Whether a key went down this tick.

```ts
Input.justPressed(key: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `key` | `string` | no | A KeyboardEvent.code name. |

**Returns** `boolean`.

Binding symbol `og_input_just_pressed` · publish builds: kept

```rust
/// Whether a key went down this tick.
pub fn justPressed(
    /// A KeyboardEvent.code name.
    key: String,
) -> bool {
}
```

<sub>Module `input` line 1104</sub>

<a id="member-Input-justReleased"></a>

#### `Input.justReleased`

Whether a key went up this tick.

```ts
Input.justReleased(key: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `key` | `string` | no | A KeyboardEvent.code name. |

**Returns** `boolean`.

Binding symbol `og_input_just_released` · publish builds: kept

```rust
/// Whether a key went up this tick.
pub fn justReleased(
    /// A KeyboardEvent.code name.
    key: String,
) -> bool {
}
```

<sub>Module `input` line 1110</sub>

<a id="member-Input-axis"></a>

#### `Input.axis`

-1, 0 or 1 from two keys, such as `axis("KeyA", "KeyD")`.

```ts
Input.axis(negative: string, positive: string): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `negative` | `string` | no | The key for -1. |
| `positive` | `string` | no | The key for +1. |

**Returns** `number`.

Binding symbol `og_input_axis` · publish builds: kept

```rust
/// -1, 0 or 1 from two keys, such as `axis("KeyA", "KeyD")`.
pub fn axis(
    /// The key for -1.
    negative: String,
    /// The key for +1.
    positive: String,
) -> f32 {
}
```

<sub>Module `input` line 1116</sub>

<a id="member-Input-axis2"></a>

#### `Input.axis2`

A 2D axis from four keys, such as `axis2("KeyA", "KeyD", "KeyS", "KeyW")`: each component -1, 0 or 1.

```ts
Input.axis2(left: string, right: string, down: string, up: string): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `left` | `string` | no | The key for x = -1. |
| `right` | `string` | no | The key for x = +1. |
| `down` | `string` | no | The key for y = -1. |
| `up` | `string` | no | The key for y = +1. |

**Returns** `Vector2`.

Binding symbol `og_input_axis2` · publish builds: kept

```rust
/// A 2D axis from four keys, such as `axis2("KeyA", "KeyD", "KeyS", "KeyW")`: each component -1, 0 or 1.
pub fn axis2(
    /// The key for x = -1.
    left: String,
    /// The key for x = +1.
    right: String,
    /// The key for y = -1.
    down: String,
    /// The key for y = +1.
    up: String,
) -> Vector2 {
}
```

<sub>Module `input` line 1124</sub>

<a id="member-Input-buttonDown"></a>

#### `Input.buttonDown`

Whether a pointer button is down.

```ts
Input.buttonDown(button: PointerButton): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `button` | `PointerButton` | no | The button. |

**Returns** `boolean`.

Binding symbol `og_input_button_down` · publish builds: kept

```rust
/// Whether a pointer button is down.
pub fn buttonDown(
    /// The button.
    button: PointerButton,
) -> bool {
}
```

<sub>Module `input` line 1136</sub>

<a id="member-Input-buttonJustPressed"></a>

#### `Input.buttonJustPressed`

Whether a pointer button went down this tick.

```ts
Input.buttonJustPressed(button: PointerButton): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `button` | `PointerButton` | no | The button. |

**Returns** `boolean`.

Binding symbol `og_input_button_just_pressed` · publish builds: kept

```rust
/// Whether a pointer button went down this tick.
pub fn buttonJustPressed(
    /// The button.
    button: PointerButton,
) -> bool {
}
```

<sub>Module `input` line 1142</sub>

<a id="member-Input-buttonJustReleased"></a>

#### `Input.buttonJustReleased`

Whether a pointer button went up this tick.

```ts
Input.buttonJustReleased(button: PointerButton): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `button` | `PointerButton` | no | The button. |

**Returns** `boolean`.

Binding symbol `og_input_button_just_released` · publish builds: kept

```rust
/// Whether a pointer button went up this tick.
pub fn buttonJustReleased(
    /// The button.
    button: PointerButton,
) -> bool {
}
```

<sub>Module `input` line 1148</sub>
