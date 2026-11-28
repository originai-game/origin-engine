<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`table`](../table.md) · [index](../index.md)

<a id="fn-row"></a>

### `og.table.row`

The handle of a row by its table and id.

```ts
og.table.row(world: World, table: string, id: string): Result<TableRow>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `table` | `string` | no | The table's path. |
| `id` | `string` | no | The row's id. |

**Returns** `Result<TableRow>`: Refused for a table not loaded or an id it lacks.

Binding symbol `og_table_row` · publish builds: kept

```rust
/// The handle of a row by its table and id.
#[og::returns("Refused for a table not loaded or an id it lacks.")]
pub fn row(
    /// The world.
    world: World,
    /// The table's path.
    table: String,
    /// The row's id.
    id: String,
) -> Result<TableRow> {
}
```

<sub>Module `table` line 77</sub>
