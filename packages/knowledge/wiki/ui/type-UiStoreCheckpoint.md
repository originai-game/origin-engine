<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiStoreCheckpoint"></a>

### `UiStoreCheckpoint` (struct)

Presentation source values, encoded and restored by the TS signals graph.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `values` | `readonly UiStoreValue[]` | `[]` | — | — | — | Named source values in stable identity order. |

```rust
/// Presentation source values, encoded and restored by the TS signals graph.
pub struct UiStoreCheckpoint {
    /// Named source values in stable identity order.
    pub values: List<UiStoreValue>,
}
```

<sub>Module `ui` line 1139</sub>
