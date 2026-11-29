<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-PointerInput"></a>

### `PointerInput` (struct)

A pointer event at a point in CSS pixels of the play surface.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `action` | `PointerAction` | `"click"` | — | — | — | Click, move, down or up. |
| `x` | `number` | `0` | — | `cssPx` | — | Horizontal position. |
| `y` | `number` | `0` | — | `cssPx` | — | Vertical position. |
| `button` | `PointerButton` | `"none"` | — | — | — | The button; `none` for a hover move. |
| `id` | `number` | `0` | ≤ 4 | — | optional | Which pointer: 0 the primary one (the mouse, the first touch), 1 to 4 further touches held at the same time. Omitted is 0. |
| `at` | `number` | `0` | -1 … 1 | — | optional | When it happened, in ticks from the start of the tick that reads it (-1 to 1; omitted is 0): the KeyDown, KeyUp, PointerDown or PointerUp it raises carry it. |
| `movementX` | `number` | `0` | — | `cssPx` | optional | The mouse's relative movement since its last event (the browser's movementX), which keeps coming while the pointer is locked and x, y stand still: og.Pointers.movement sums pointer 0's over the tick for mouse-look. Omitted is 0. |
| `movementY` | `number` | `0` | — | `cssPx` | optional | The relative vertical movement (movementY, down positive). Omitted is 0. |

```rust
/// A pointer event at a point in CSS pixels of the play surface.
pub struct PointerInput {
    /// Click, move, down or up.
    pub action: PointerAction,
    /// Horizontal position.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position.
    #[og::unit(cssPx)]
    pub y: f32,
    /// The button; `none` for a hover move.
    pub button: PointerButton,
    /// Which pointer: 0 the primary one (the mouse, the first touch), 1 to 4 further touches held at the same time. Omitted is 0.
    #[og::max(4)]
    #[og::optional]
    pub id: u32,
    /// When it happened, in ticks from the start of the tick that reads it (-1 to 1; omitted is 0): the KeyDown, KeyUp, PointerDown or PointerUp it raises carry it.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::optional]
    pub at: f32,
    /// The mouse's relative movement since its last event (the browser's movementX), which keeps coming while the pointer is locked and x, y stand still: og.Pointers.movement sums pointer 0's over the tick for mouse-look. Omitted is 0.
    #[og::unit(cssPx)]
    #[og::optional]
    pub movementX: f32,
    /// The relative vertical movement (movementY, down positive). Omitted is 0.
    #[og::unit(cssPx)]
    #[og::optional]
    pub movementY: f32,
}
```

<sub>Module `input` line 887</sub>
