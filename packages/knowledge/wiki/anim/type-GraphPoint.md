<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphPoint"></a>

### `GraphPoint` (struct)

One child of a Cartesian blend.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `motion` | `string` | `""` | — | — | — | A key in GraphDesc.motions. |
| `point` | `[number, number]` | `[0, 0]` | — | — | — | The child's x and y parameter values. |

```rust
/// One child of a Cartesian blend.
pub struct GraphPoint {
    /// A key in GraphDesc.motions.
    pub motion: String,
    /// The child's x and y parameter values.
    pub point: Array<f32, 2>,
}
```

<sub>Module `anim` line 818</sub>
