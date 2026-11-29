<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="record-PointerMove"></a>

### `og.PointerMove` (event)

A pointer moved.

Token `og.PointerMove`, registered under the schema name `og.PointerMove`; its value type is `PointerMove`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | `cssPx` | — | Horizontal position in CSS pixels. |
| `y` | `number` | `0` | — | `cssPx` | — | Vertical position in CSS pixels. |
| `id` | `number` | `0` | — | — | — | Which pointer: 0 the primary one, 1 to 4 further touches. |
| `movementX` | `number` | `0` | — | `cssPx` | — | The relative movement this event carried (movementX), CSS pixels; 0 when the host gave none. While the pointer is locked x and y stand still and only this moves. |
| `movementY` | `number` | `0` | — | `cssPx` | — | The relative vertical movement (movementY, down positive), CSS pixels. |

```rust
/// A pointer moved.
#[og::event]
pub struct PointerMove {
    /// Horizontal position in CSS pixels.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position in CSS pixels.
    #[og::unit(cssPx)]
    pub y: f32,
    /// Which pointer: 0 the primary one, 1 to 4 further touches.
    pub id: u32,
    /// The relative movement this event carried (movementX), CSS pixels; 0 when the host gave none. While the pointer is locked x and y stand still and only this moves.
    #[og::unit(cssPx)]
    pub movementX: f32,
    /// The relative vertical movement (movementY, down positive), CSS pixels.
    #[og::unit(cssPx)]
    pub movementY: f32,
}
```

<sub>Module `input` line 1583</sub>
