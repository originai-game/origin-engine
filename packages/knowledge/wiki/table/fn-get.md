<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`table`](../table.md) · [index](../index.md)

<a id="fn-get"></a>

### `og.table.get`

A row's values, as the component its table was loaded as.

```ts
og.table.get<C extends AnyComponent>(world: World, row: TableRow, schema: C): Result<Value<C>>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `row` | `TableRow` | no | The row. |
| `schema` | `C` | no | The component its table was loaded as. |

**Returns** `Result<Value<C>>`: Refused for a row no loaded table has, or a table loaded as another component.

Binding symbol `og_table_get` · publish builds: kept

```rust
/// A row's values, as the component its table was loaded as.
#[og::returns("Refused for a row no loaded table has, or a table loaded as another component.")]
pub fn get<C: AnyComponent>(
    /// The world.
    world: World,
    /// The row.
    row: TableRow,
    /// The component its table was loaded as.
    schema: C,
) -> Result<Value<C>> {
}
```

<sub>Module `table` line 99</sub>
