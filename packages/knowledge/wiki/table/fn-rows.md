<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`table`](../table.md) · [index](../index.md)

<a id="fn-rows"></a>

### `og.table.rows`

Every row of a loaded table, in file order.

```ts
og.table.rows(world: World, table: string): Result<readonly TableRow[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `table` | `string` | no | The table's path. |

**Returns** `Result<readonly TableRow[]>`: Refused for a table not loaded.

Binding symbol `og_table_rows` · publish builds: kept

```rust
/// Every row of a loaded table, in file order.
#[og::returns("Refused for a table not loaded.")]
pub fn rows(
    /// The world.
    world: World,
    /// The table's path.
    table: String,
) -> Result<List<TableRow>> {
}
```

<sub>Module `table` line 89</sub>
