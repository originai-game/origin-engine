<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-BundleInfo"></a>

### `BundleInfo` (struct)

An open cooked bundle.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `string` | `""` | — | — | — | The cooked directory it was opened from. |
| `assets` | `number` | `0` | — | — | — | Source assets it holds. |
| `outputs` | `number` | `0` | — | — | — | Cooked outputs (blobs) it holds. |

```rust
/// An open cooked bundle.
pub struct BundleInfo {
    /// The cooked directory it was opened from.
    pub path: String,
    /// Source assets it holds.
    pub assets: u32,
    /// Cooked outputs (blobs) it holds.
    pub outputs: u32,
}
```

<sub>Module `load` line 141</sub>
