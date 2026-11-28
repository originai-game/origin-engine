<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`table`](../table.md) · [index](../index.md)

<a id="type-TableInfo"></a>

### `TableInfo` (struct)

A loaded table.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `string` | `""` | — | — | — | Its asset id, which og.table.row and og.table.rows take. |
| `schema` | `string` | `""` | — | — | — | The component its rows are read as. |
| `locale` | `string` | `""` | — | — | — | The language of its `text` fields' base text. |
| `rows` | `readonly string[]` | `[]` | — | — | — | Its row ids, in file order. |

```rust
/// A loaded table.
pub struct TableInfo {
    /// Its asset id, which og.table.row and og.table.rows take.
    pub path: String,
    /// The component its rows are read as.
    pub schema: String,
    /// The language of its `text` fields' base text.
    pub locale: String,
    /// Its row ids, in file order.
    pub rows: List<String>,
}
```

<sub>Module `table` line 12</sub>
