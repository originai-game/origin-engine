<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DescribedPrefab"></a>

### `DescribedPrefab` (struct)

The instances of one prefab in the world.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `prefab` | `string` | `""` | — | — | — | The prefab's asset id. |
| `instances` | `readonly string[]` | `[]` | — | — | — | Each instance root's probe id, in entity order. |

```rust
/// The instances of one prefab in the world.
pub struct DescribedPrefab {
    /// The prefab's asset id.
    pub prefab: String,
    /// Each instance root's probe id, in entity order.
    pub instances: List<String>,
}
```

<sub>Module `probe` line 875</sub>
