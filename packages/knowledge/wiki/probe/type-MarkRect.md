<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-MarkRect"></a>

### `MarkRect` (struct)

A mark's box in the PNG's pixels.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | `px` | — | Left edge. |
| `y` | `number` | `0` | — | `px` | — | Top edge. |
| `width` | `number` | `0` | — | `px` | — | Width. |
| `height` | `number` | `0` | — | `px` | — | Height. |

```rust
/// A mark's box in the PNG's pixels.
pub struct MarkRect {
    /// Left edge.
    #[og::unit(px)]
    pub x: u32,
    /// Top edge.
    #[og::unit(px)]
    pub y: u32,
    /// Width.
    #[og::unit(px)]
    pub width: u32,
    /// Height.
    #[og::unit(px)]
    pub height: u32,
}
```

<sub>Module `probe` line 462</sub>
