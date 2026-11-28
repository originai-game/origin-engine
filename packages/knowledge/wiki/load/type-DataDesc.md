<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-DataDesc"></a>

### `DataDesc` (desc struct)

Which catalog file og.load.data reads, and how.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entry` | `CatalogEntry` | `{}` | — | — | — | The file. |
| `format` | `DataFormat` | `"json"` | — | — | — | How to read it. |
| `budget` | `LoadBudget` | `{}` | — | — | — | The limits it is held to: bytes alone. |

```rust
/// Which catalog file og.load.data reads, and how.
#[og::desc]
pub struct DataDesc {
    /// The file.
    pub entry: CatalogEntry,
    /// How to read it.
    pub format: DataFormat,
    /// The limits it is held to: bytes alone.
    pub budget: LoadBudget,
}
```

<sub>Module `load` line 820</sub>
