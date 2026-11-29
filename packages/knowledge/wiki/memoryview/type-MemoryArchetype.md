<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`memoryview`](../memoryview.md) · [index](../index.md)

<a id="type-MemoryArchetype"></a>

### `MemoryArchetype` (struct)

One archetype's shared-memory views.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `view` | `number` | `0` | — | — | — | The engine's view handle. |
| `count` | `number` | `0` | — | — | — | Live rows. |
| `types` | `readonly number[]` | `[]` | — | — | — | Registered component ids in this archetype. |

```rust
/// One archetype's shared-memory views.
pub struct MemoryArchetype {
    /// The engine's view handle.
    pub view: u32,
    /// Live rows.
    pub count: u32,
    /// Registered component ids in this archetype.
    pub types: List<u32>,
}
```

<sub>Module `memoryview` line 17</sub>
