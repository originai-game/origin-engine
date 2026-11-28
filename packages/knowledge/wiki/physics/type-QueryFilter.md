<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-QueryFilter"></a>

### `QueryFilter` (desc struct)

Which colliders a scene query considers. The zero value considers every solid collider on every layer.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mask` | `number` | `0` | — | — | — | Layers to consider: a collider counts when its layers meet this; 0 means every layer. |
| `includeSensors` | `boolean` | `false` | — | — | — | Also report sensors. |
| `exclude` | `Entity \| null` | `null` | — | — | — | An entity to ignore, such as the caster itself. |
| `kindFlags` | `number` | `0` | — | — | — | Body kinds to consider (QUERY_DYNAMIC \| QUERY_FIXED \| QUERY_KINEMATIC); 0 means all. |

```rust
/// Which colliders a scene query considers. The zero value considers every solid collider on every layer.
#[og::desc]
pub struct QueryFilter {
    /// Layers to consider: a collider counts when its layers meet this; 0 means every layer.
    pub mask: u32,
    /// Also report sensors.
    pub includeSensors: bool,
    /// An entity to ignore, such as the caster itself.
    pub exclude: Option<Entity>,
    /// Body kinds to consider (QUERY_DYNAMIC | QUERY_FIXED | QUERY_KINEMATIC); 0 means all.
    pub kindFlags: u32,
}
```

<sub>Module `physics` line 2366</sub>
