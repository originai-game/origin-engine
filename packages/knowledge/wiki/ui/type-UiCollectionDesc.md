<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiCollectionDesc"></a>

### `UiCollectionDesc` (struct)

A keyed collection's identity rule. The key is data, never the row index.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `key` | `string` | `""` | — | — | optional | The row field containing a nonempty string key; empty means id. |

```rust
/// A keyed collection's identity rule. The key is data, never the row index.
pub struct UiCollectionDesc {
    /// The row field containing a nonempty string key; empty means id.
    #[og::optional]
    pub key: String,
}
```

<sub>Module `ui` line 620</sub>
