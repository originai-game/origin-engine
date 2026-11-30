<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiStoreValue"></a>

### `UiStoreValue` (struct)

One named source value; derived values are recomputed, not checkpointed.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `scope` | `string` | `""` | — | — | — | Stable scope ID. |
| `id` | `string` | `""` | — | — | — | Stable store ID. |
| `value` | `WireValue` | `null` | — | — | — | Serializable source data. |

```rust
/// One named source value; derived values are recomputed, not checkpointed.
pub struct UiStoreValue {
    /// Stable scope ID.
    pub scope: String,
    /// Stable store ID.
    pub id: String,
    /// Serializable source data.
    pub value: WireValue,
}
```

<sub>Module `ui` line 1129</sub>
