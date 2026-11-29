<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`memoryview`](../memoryview.md) · [index](../index.md)

<a id="type-MemoryQueryPage"></a>

### `MemoryQueryPage` (struct)

A page of query metadata written to the shared buffer as OGWire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `total` | `number` | `0` | — | — | — | Total archetypes; request another page when more remain. |
| `tick` | `number` | `0` | — | — | — | Simulation tick these views belong to. |
| `epoch` | `number` | `0` | — | — | — | Live layout mutation counter. |
| `archetypes` | `readonly MemoryArchetype[]` | `[]` | — | — | — | Views fitting in this page. |

```rust
/// A page of query metadata written to the shared buffer as OGWire.
pub struct MemoryQueryPage {
    /// Total archetypes; request another page when more remain.
    pub total: u32,
    /// Simulation tick these views belong to.
    pub tick: u32,
    /// Live layout mutation counter.
    pub epoch: u32,
    /// Views fitting in this page.
    pub archetypes: List<MemoryArchetype>,
}
```

<sub>Module `memoryview` line 27</sub>
