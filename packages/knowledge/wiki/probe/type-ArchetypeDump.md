<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ArchetypeDump"></a>

### `ArchetypeDump` (struct)

One archetype table.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `components` | `readonly string[]` | `[]` | — | — | — | Its components, by name. |
| `count` | `number` | `0` | — | — | — | Entities in it. |

```rust
/// One archetype table.
pub struct ArchetypeDump {
    /// Its components, by name.
    pub components: List<String>,
    /// Entities in it.
    pub count: u32,
}
```

<sub>Module `probe` line 725</sub>
