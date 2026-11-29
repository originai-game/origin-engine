<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeReplayEntities"></a>

### `NativeReplayEntities` (struct)

Entities present on only one side of a replay comparison.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `onlyLocal` | `readonly string[]` | `[]` | — | — | — | Entity ids present only in the recorded snapshot. |
| `onlyRemote` | `readonly string[]` | `[]` | — | — | — | Entity ids present only in the current world. |

```rust
/// Entities present on only one side of a replay comparison.
pub struct NativeReplayEntities {
    /// Entity ids present only in the recorded snapshot.
    pub onlyLocal: List<String>,
    /// Entity ids present only in the current world.
    pub onlyRemote: List<String>,
}
```

<sub>Module `nativehost` line 13</sub>
