<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeRestartDiff"></a>

### `NativeRestartDiff` (struct)

Structural restart comparison; record and module details carry reflected values.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `differs` | `boolean` | `false` | — | — | — | At least one compared part differs. |
| `hash` | `string` | `""` | — | — | — | The restarted world's structural hash, as sixteen hexadecimal digits. |
| `startHash` | `string` | `""` | — | — | — | The fresh-start world's structural hash, as sixteen hexadecimal digits. |
| `components` | `readonly WireValue[]` | `[]` | — | — | — | Component changes with reflected field values. |
| `names` | `readonly WireValue[]` | `[]` | — | — | — | Name changes for paired entities. |
| `entities` | `NativeRestartEntities` | `{ missing: [], extra: [] }` | — | — | — | Entities that could not be paired. |
| `resources` | `readonly WireValue[]` | `[]` | — | — | — | Resource changes with reflected field values. |
| `events` | `readonly WireValue[]` | `[]` | — | — | — | Event queue changes, including the first differing payload. |
| `blocks` | `readonly WireValue[]` | `[]` | — | — | — | Module block changes not reported by entity. |
| `records` | `readonly WireValue[]` | `[]` | — | — | — | Module-owned per-entity and global record changes. |
| `unchecked` | `readonly string[]` | `[]` | — | — | — | Module blocks not compared, each with its reason. |
| `truncated` | `number` | `0` | — | — | — | Changes omitted after the report's limit. |
| `kept` | `readonly WireValue[]` | `[]` | — | — | — | Authored kept fields and their fresh-start and restarted values. |

```rust
/// Structural restart comparison; record and module details carry reflected values.
pub struct NativeRestartDiff {
    /// At least one compared part differs.
    pub differs: bool,
    /// The restarted world's structural hash, as sixteen hexadecimal digits.
    pub hash: String,
    /// The fresh-start world's structural hash, as sixteen hexadecimal digits.
    pub startHash: String,
    /// Component changes with reflected field values.
    pub components: List<WireValue>,
    /// Name changes for paired entities.
    pub names: List<WireValue>,
    /// Entities that could not be paired.
    pub entities: NativeRestartEntities,
    /// Resource changes with reflected field values.
    pub resources: List<WireValue>,
    /// Event queue changes, including the first differing payload.
    pub events: List<WireValue>,
    /// Module block changes not reported by entity.
    pub blocks: List<WireValue>,
    /// Module-owned per-entity and global record changes.
    pub records: List<WireValue>,
    /// Module blocks not compared, each with its reason.
    pub unchecked: List<String>,
    /// Changes omitted after the report's limit.
    pub truncated: u32,
    /// Authored kept fields and their fresh-start and restarted values.
    pub kept: List<WireValue>,
}
```

<sub>Module `nativehost` line 50</sub>
