<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`table`](../table.md) · [index](../index.md)

<a id="fn-name"></a>

### `og.table.name`

Which table and id a row's handle names.

```ts
og.table.name(world: World, row: TableRow): Result<TableRowName>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `row` | `TableRow` | no | The row. |

**Returns** `Result<TableRowName>`: Refused for a row no loaded table has.

Binding symbol `og_table_name` · publish builds: kept

```rust
/// Which table and id a row's handle names.
#[og::returns("Refused for a row no loaded table has.")]
pub fn name(
    /// The world.
    world: World,
    /// The row.
    row: TableRow,
) -> Result<TableRowName> {
}
```

<sub>Module `table` line 111</sub>
