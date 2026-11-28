<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`table`](../table.md) · [index](../index.md)

<a id="fn-load"></a>

### `og.table.load`

Read a cooked table as `schema`'s rows: each field of a row is checked against the component's field of that name (its kind, a str's capacity, an enum's variants, a list's length), a field left out takes its default, and a row field holds a TableRow. All or nothing: a table with one bad field is refused, and one loaded before stays as it was. Loading a path again replaces its rows; handles stay valid for the ids it still has. Its `text` fields' base text joins og.i18n. Load tables in setup: a hot reload runs setup again.

Also known as: data table, item database, spreadsheet, ScriptableObject, DataTable, CSV rows, game data, load items, json data

```ts
og.table.load<C extends AnyComponent>(world: World, path: string, schema: C): Result<TableInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `path` | `string` | no | The table's path. |
| `schema` | `C` | no | The game component each row is read as. |

**Returns** `Result<TableInfo>`: Refused for a path that is not a cooked table, a different or undeclared component, colliding row handles, or incompatible values.

Binding symbol `og_table_load` · publish builds: kept

```rust
/// Read a cooked table as `schema`'s rows: each field of a row is checked against the component's field of that name (its kind, a str's capacity, an enum's variants, a list's length), a field left out takes its default, and a row field holds a TableRow. All or nothing: a table with one bad field is refused, and one loaded before stays as it was. Loading a path again replaces its rows; handles stay valid for the ids it still has. Its `text` fields' base text joins og.i18n. Load tables in setup: a hot reload runs setup again.
#[og::aliases(
    "data table, item database, spreadsheet, ScriptableObject, DataTable, CSV rows, game data, load items, json data"
)]
#[og::returns(
    "Refused for a path that is not a cooked table, a different or undeclared component, colliding row handles, or incompatible values."
)]
pub fn load<C: AnyComponent>(
    /// The world.
    world: World,
    /// The table's path.
    path: String,
    /// The game component each row is read as.
    schema: C,
) -> Result<TableInfo> {
}
```

<sub>Module `table` line 46</sub>
