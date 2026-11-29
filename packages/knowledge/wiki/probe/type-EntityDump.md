<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-EntityDump"></a>

### `EntityDump` (struct)

One entity.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Its probe id. |
| `name` | `string \| null` | `null` | — | — | — | Its name. |
| `components` | `Readonly<Record<string, WireValue>>` | `{}` | — | — | — | Each component's field values, by component name. |
| `render` | `WireValue` | `null` | — | — | optional | Renderer-owned state for this entity (mesh/sprite bounds, LOD, active clip); absent without a renderer. |
| `prefab` | `EntityPrefab` | `{ prefab: "", node: "", root: "", overrides: [] }` | — | — | optional | Where it came from, for an entity placed from a prefab; absent otherwise. |
| `visible` | `Visibility` | `{ visible: null, reason: "drawn", drawn: 0, culled: 0 }` | — | — | optional | Whether the main camera draws it at this tick, and why; absent from a host without a scene view. |

```rust
/// One entity.
pub struct EntityDump {
    /// Its probe id.
    pub id: String,
    /// Its name.
    pub name: Option<String>,
    /// Each component's field values, by component name.
    pub components: Map<WireValue>,
    /// Renderer-owned state for this entity (mesh/sprite bounds, LOD, active clip); absent without a renderer.
    #[og::optional]
    pub render: WireValue,
    /// Where it came from, for an entity placed from a prefab; absent otherwise.
    #[og::optional]
    pub prefab: EntityPrefab,
    /// Whether the main camera draws it at this tick, and why; absent from a host without a scene view.
    #[og::optional]
    pub visible: Visibility,
}
```

<sub>Module `probe` line 793</sub>
