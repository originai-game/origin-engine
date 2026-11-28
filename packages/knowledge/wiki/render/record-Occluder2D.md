<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Occluder2D"></a>

### `og.Occluder2D` (component)

A shape that blocks 2D light (walls, crates, characters), centred on the entity's position and turned and scaled with it about z: a width by height rectangle, or the polygon `points` gives. Pixels inside it are not shadowed by it. At most 128 are drawn.

Token `og.Occluder2D`, registered under the schema name `og.Occluder2D`; its value type is `Occluder2D`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `1` | ≥ 0 | `m` | — | Its width in world units (without points). |
| `height` | `number` | `1` | ≥ 0 | `m` | — | Its height in world units (without points). |
| `points` | `readonly number[]` | `[]` | — | — | a list of at most 32 `f32` (`List.f32.32`): reads a frozen copy, writes a whole array | A polygon instead of the rectangle: up to 16 vertices as x, y pairs in the entity's frame, in order around it; concave is fine. Fewer than three vertices keeps the rectangle. |
| `layers` | `number` | `4294967295` | — | — | — | The light layers whose lights it blocks (a bit per layer, as Light2D.layers). |

```rust
/// A shape that blocks 2D light (walls, crates, characters), centred on the entity's position and turned and scaled with it about z: a width by height rectangle, or the polygon `points` gives. Pixels inside it are not shadowed by it. At most 128 are drawn.
#[og::component]
pub struct Occluder2D {
    /// Its width in world units (without points).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// Its height in world units (without points).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// A polygon instead of the rectangle: up to 16 vertices as x, y pairs in the entity's frame, in order around it; concave is fine. Fewer than three vertices keeps the rectangle.
    pub points: List<f32, 32>,
    /// The light layers whose lights it blocks (a bit per layer, as Light2D.layers).
    #[og::default(4294967295)]
    pub layers: u32,
}
```

<sub>Module `render` line 2464</sub>
