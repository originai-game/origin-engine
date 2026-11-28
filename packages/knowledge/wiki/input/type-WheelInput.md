<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-WheelInput"></a>

### `WheelInput` (struct)

A wheel or trackpad scroll at a point.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | `cssPx` | — | Horizontal position. |
| `y` | `number` | `0` | — | `cssPx` | — | Vertical position. |
| `deltaX` | `number` | `0` | — | `cssPx` | — | Horizontal scroll amount, as the browser's deltaX: positive scrolls right. |
| `deltaY` | `number` | `0` | — | `cssPx` | — | Vertical scroll amount, as the browser's deltaY: positive scrolls down (the wheel rolled towards the player). |

```rust
/// A wheel or trackpad scroll at a point.
pub struct WheelInput {
    /// Horizontal position.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position.
    #[og::unit(cssPx)]
    pub y: f32,
    /// Horizontal scroll amount, as the browser's deltaX: positive scrolls right.
    #[og::unit(cssPx)]
    pub deltaX: f32,
    /// Vertical scroll amount, as the browser's deltaY: positive scrolls down (the wheel rolled towards the player).
    #[og::unit(cssPx)]
    pub deltaY: f32,
}
```

<sub>Module `input` line 942</sub>
