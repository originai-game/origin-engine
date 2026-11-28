<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphState"></a>

### `GraphState` (struct)

A state in a graph layer.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Unique within the layer. |
| `motion` | `string` | `""` | — | — | — | A key in GraphDesc.motions. |
| `speed` | `number` | `0` | — | — | optional | Nonnegative playback multiplier; omitted is one. |
| `sync` | `string` | `""` | — | — | optional | Phase synchronization group; omitted means independent. |

```rust
/// A state in a graph layer.
pub struct GraphState {
    /// Unique within the layer.
    pub name: String,
    /// A key in GraphDesc.motions.
    pub motion: String,
    /// Nonnegative playback multiplier; omitted is one.
    #[og::optional]
    pub speed: f32,
    /// Phase synchronization group; omitted means independent.
    #[og::optional]
    pub sync: String,
}
```

<sub>Module `anim` line 844</sub>
