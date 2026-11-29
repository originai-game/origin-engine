<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ScreenBox"></a>

### `ScreenBox` (struct)

A box on the play surface.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | `cssPx` | — | Left edge. |
| `y` | `number` | `0` | — | `cssPx` | — | Top edge. |
| `width` | `number` | `0` | — | `cssPx` | — | Width. |
| `height` | `number` | `0` | — | `cssPx` | — | Height. |

```rust
/// A box on the play surface.
pub struct ScreenBox {
    /// Left edge.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Top edge.
    #[og::unit(cssPx)]
    pub y: f32,
    /// Width.
    #[og::unit(cssPx)]
    pub width: f32,
    /// Height.
    #[og::unit(cssPx)]
    pub height: f32,
}
```

<sub>Module `probe` line 1006</sub>
