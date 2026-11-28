<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphLayer"></a>

### `GraphLayer` (struct)

A named state machine. The first layer supplies root motion and AnimationGraph.state.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Unique layer name. |
| `mode` | `GraphLayerMode` | `"override"` | — | — | optional | Pose combination; omitted is override. |
| `weight` | `number` | `0` | — | — | optional | Fixed weight in 0..1; omitted is one. Exclusive with weightParam. |
| `weightParam` | `string` | `""` | — | — | optional | Parameter-driven weight, clamped to 0..1 at playback. |
| `states` | `readonly GraphState[]` | `[]` | — | — | — | At least one state, in state-index order. |
| `entry` | `string` | `""` | — | — | — | Initial state name. |
| `transitions` | `readonly GraphTransition[]` | `[]` | — | — | optional | Priority order; first eligible transition fires. |
| `mask` | `Readonly<Record<string, number>>` | `{}` | — | — | optional | Skeleton node names to subtree weights in 0..1; omitted means all joints. |

```rust
/// A named state machine. The first layer supplies root motion and AnimationGraph.state.
pub struct GraphLayer {
    /// Unique layer name.
    pub name: String,
    /// Pose combination; omitted is override.
    #[og::optional]
    pub mode: GraphLayerMode,
    /// Fixed weight in 0..1; omitted is one. Exclusive with weightParam.
    #[og::optional]
    pub weight: f32,
    /// Parameter-driven weight, clamped to 0..1 at playback.
    #[og::optional]
    pub weightParam: String,
    /// At least one state, in state-index order.
    pub states: List<GraphState>,
    /// Initial state name.
    pub entry: String,
    /// Priority order; first eligible transition fires.
    #[og::optional]
    pub transitions: List<GraphTransition>,
    /// Skeleton node names to subtree weights in 0..1; omitted means all joints.
    #[og::optional]
    pub mask: Map<f32>,
}
```

<sub>Module `anim` line 889</sub>
