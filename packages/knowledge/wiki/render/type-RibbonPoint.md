<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RibbonPoint"></a>

### `RibbonPoint` (desc struct)

One point of a ribbon.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it is. |
| `width` | `number` | `0.1` | ≥ 0 | `m` | — | The width there. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The linear colour there. |
| `opacity` | `number` | `1` | 0 … 1 | — | — | The alpha there. |

```rust
/// One point of a ribbon.
#[og::desc]
pub struct RibbonPoint {
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// The width there.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// The linear colour there.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha there.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
}
```

<sub>Module `render` line 2747</sub>
