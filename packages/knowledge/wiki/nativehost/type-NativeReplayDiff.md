<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeReplayDiff"></a>

### `NativeReplayDiff` (struct)

Replay comparison. Record changes contain reflected game fields and values;

module changes contain the owning module's report.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `differs` | `boolean` | `false` | — | — | — | At least one compared part differs. |
| `components` | `readonly WireValue[]` | `[]` | — | — | — | Component changes with reflected field values. |
| `entities` | `NativeReplayEntities` | `{ onlyLocal: [], onlyRemote: [] }` | — | — | — | Entities absent from one side of the comparison. |
| `resources` | `readonly WireValue[]` | `[]` | — | — | — | Resource changes with reflected field values. |
| `events` | `readonly WireValue[]` | `[]` | — | — | — | Event queue changes. |
| `blocks` | `readonly WireValue[]` | `[]` | — | — | — | Module-owned snapshot block changes. |
| `allocator` | `boolean` | `false` | — | — | — | Entity allocator slots or free lists differ. |
| `truncated` | `number` | `0` | — | — | — | Changes omitted after the report's limit. |

```rust
/// Replay comparison. Record changes contain reflected game fields and values;
/// module changes contain the owning module's report.
pub struct NativeReplayDiff {
    /// At least one compared part differs.
    pub differs: bool,
    /// Component changes with reflected field values.
    pub components: List<WireValue>,
    /// Entities absent from one side of the comparison.
    pub entities: NativeReplayEntities,
    /// Resource changes with reflected field values.
    pub resources: List<WireValue>,
    /// Event queue changes.
    pub events: List<WireValue>,
    /// Module-owned snapshot block changes.
    pub blocks: List<WireValue>,
    /// Entity allocator slots or free lists differ.
    pub allocator: bool,
    /// Changes omitted after the report's limit.
    pub truncated: u32,
}
```

<sub>Module `nativehost` line 21</sub>
