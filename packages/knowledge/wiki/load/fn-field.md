<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-field"></a>

### `og.load.field`

Read a cooked file.field lattice by its canonical module/content ID without allocating world or GPU handles.

```ts
og.load.field(world: World, path: string): Result<FieldData>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose bundle holds the field. |
| `path` | `string` | no | The field's canonical module/content ID, such as base/fields/wind. |

**Returns** `Result<FieldData>`: Refused if missing, not resident, not a field, stale or invalid.

Binding symbol `og_load_field` · publish builds: kept

```rust
/// Read a cooked file.field lattice by its canonical module/content ID without allocating world or GPU handles.
#[og::returns("Refused if missing, not resident, not a field, stale or invalid.")]
pub fn field(
    /// The world whose bundle holds the field.
    world: World,
    /// The field's canonical module/content ID, such as base/fields/wind.
    path: String,
) -> Result<FieldData> {
}
```

<sub>Module `load` line 23</sub>
