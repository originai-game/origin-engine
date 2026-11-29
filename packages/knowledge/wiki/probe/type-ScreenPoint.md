<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ScreenPoint"></a>

### `ScreenPoint` (struct)

A point on the play surface.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | `cssPx` | — | Horizontal position. |
| `y` | `number` | `0` | — | `cssPx` | — | Vertical position. |

```rust
/// A point on the play surface.
pub struct ScreenPoint {
    /// Horizontal position.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position.
    #[og::unit(cssPx)]
    pub y: f32,
}
```

<sub>Module `probe` line 1026</sub>
