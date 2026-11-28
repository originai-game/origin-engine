<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="type-NoiseDesc"></a>

### `NoiseDesc` (desc struct)

A noise agents may hear next tick.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it is. |
| `loudness` | `number` | `1` | 0 … 100 | — | — | How loud: heard within Perception.hearing times this. |
| `source` | `Entity` | `0` | — | — | — | Who makes it (0: nobody): that entity, and the agents it is under (og.Parent), do not hear it. |

```rust
/// A noise agents may hear next tick.
#[og::desc]
pub struct NoiseDesc {
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// How loud: heard within Perception.hearing times this.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(100)]
    pub loudness: f32,
    /// Who makes it (0: nobody): that entity, and the agents it is under (og.Parent), do not hear it.
    pub source: Entity,
}
```

<sub>Module `ai` line 202</sub>
