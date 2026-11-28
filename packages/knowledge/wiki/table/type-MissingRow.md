<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`table`](../table.md) · [index](../index.md)

<a id="type-MissingRow"></a>

### `MissingRow` (struct)

A field that holds a TableRow handle no loaded table has (og.table.missing): a row deleted since a save, or a table not loaded yet.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity whose component holds it; null for a resource. |
| `record` | `string` | `""` | — | — | — | The component or resource. |
| `field` | `string` | `""` | — | — | — | The field. |
| `row` | `TableRow` | `0` | — | — | — | The handle it holds. |

```rust
/// A field that holds a TableRow handle no loaded table has (og.table.missing): a row deleted since a save, or a table not loaded yet.
pub struct MissingRow {
    /// The entity whose component holds it; null for a resource.
    pub entity: Entity,
    /// The component or resource.
    pub record: String,
    /// The field.
    pub field: String,
    /// The handle it holds.
    pub row: TableRow,
}
```

<sub>Module `table` line 34</sub>
