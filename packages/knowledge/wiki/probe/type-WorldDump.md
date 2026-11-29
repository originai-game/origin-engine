<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-WorldDump"></a>

### `WorldDump` (struct)

The world: tables, systems, resources.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick. |
| `hash` | `string` | `""` | — | — | — | The world hash, hex. |
| `entities` | `number` | `0` | — | — | — | Live entities. |
| `archetypes` | `readonly ArchetypeDump[]` | `[]` | — | — | — | The archetype tables. |
| `systems` | `readonly SystemDump[]` | `[]` | — | — | — | The systems in run order. |
| `resources` | `readonly string[]` | `[]` | — | — | — | The registered resources. |

```rust
/// The world: tables, systems, resources.
pub struct WorldDump {
    /// The tick.
    pub tick: u32,
    /// The world hash, hex.
    pub hash: String,
    /// Live entities.
    pub entities: u32,
    /// The archetype tables.
    pub archetypes: List<ArchetypeDump>,
    /// The systems in run order.
    pub systems: List<SystemDump>,
    /// The registered resources.
    pub resources: List<String>,
}
```

<sub>Module `probe` line 762</sub>
