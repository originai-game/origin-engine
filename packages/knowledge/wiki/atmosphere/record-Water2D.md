<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-Water2D"></a>

### `og.Water2D` (component)

Draws the og.WaterLine on the same entity in the sprite order: the body from its surface down, a gradient from the top colour to the bottom one, and a bright lip along the surface.

Token `og.Water2D`, registered under the schema name `og.Water2D`; its value type is `Water2D`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `top` | `Color` | `{ r: 0.16, g: 0.5, b: 0.72 }` | — | — | — | The body's colour at the surface. |
| `topOpacity` | `number` | `0.72` | 0 … 1 | `ratio` | — | Its opacity there. |
| `bottom` | `Color` | `{ r: 0.02, g: 0.1, b: 0.25 }` | — | — | — | The colour at the bottom. |
| `bottomOpacity` | `number` | `0.92` | 0 … 1 | `ratio` | — | Its opacity there. |
| `lip` | `Color` | `{ r: 0.8, g: 0.95, b: 1 }` | — | — | — | The lip along the surface. |
| `lipWidth` | `number` | `0.06` | ≥ 0 | `m` | tunable | How thick the lip is (0: none). |
| `layer` | `number` | `0` | — | — | — | The sprite layer it is drawn in. |

```rust
/// Draws the og.WaterLine on the same entity in the sprite order: the body from its surface down, a gradient from the top colour to the bottom one, and a bright lip along the surface.
#[og::component]
pub struct Water2D {
    /// The body's colour at the surface.
    #[og::default(0.16, 0.5, 0.72)]
    pub top: Color,
    /// Its opacity there.
    #[og::default(0.72)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub topOpacity: f32,
    /// The colour at the bottom.
    #[og::default(0.02, 0.1, 0.25)]
    pub bottom: Color,
    /// Its opacity there.
    #[og::default(0.92)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub bottomOpacity: f32,
    /// The lip along the surface.
    #[og::default(0.8, 0.95, 1)]
    pub lip: Color,
    /// How thick the lip is (0: none).
    #[og::default(0.06)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub lipWidth: f32,
    /// The sprite layer it is drawn in.
    pub layer: i32,
}
```

<sub>Module `atmosphere` line 1098</sub>
