<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`table`](../table.md) · [index](../index.md)

<a id="type-TableRowName"></a>

### `TableRowName` (struct)

Which row a handle names.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `table` | `string` | `""` | — | — | — | The table's asset id. |
| `id` | `string` | `""` | — | — | — | The row's id. |
| `schema` | `string` | `""` | — | — | — | The component its table was loaded as, which og.table.get takes. |

```rust
/// Which row a handle names.
pub struct TableRowName {
    /// The table's asset id.
    pub table: String,
    /// The row's id.
    pub id: String,
    /// The component its table was loaded as, which og.table.get takes.
    pub schema: String,
}
```

<sub>Module `table` line 24</sub>
