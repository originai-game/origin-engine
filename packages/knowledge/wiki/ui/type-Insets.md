<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-Insets"></a>

### `Insets` (struct)

Padding or margins on four sides.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `left` | `number` | `0` | — | `cssPx` | — | The left side. |
| `top` | `number` | `0` | — | `cssPx` | — | The top side. |
| `right` | `number` | `0` | — | `cssPx` | — | The right side. |
| `bottom` | `number` | `0` | — | `cssPx` | — | The bottom side. |

```rust
/// Padding or margins on four sides.
pub struct Insets {
    /// The left side.
    #[og::unit(cssPx)]
    pub left: f32,
    /// The top side.
    #[og::unit(cssPx)]
    pub top: f32,
    /// The right side.
    #[og::unit(cssPx)]
    pub right: f32,
    /// The bottom side.
    #[og::unit(cssPx)]
    pub bottom: f32,
}
```

<sub>Module `ui` line 23</sub>
