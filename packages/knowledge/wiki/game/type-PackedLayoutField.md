<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-PackedLayoutField"></a>

### `PackedLayoutField` (struct)

One field of a reflected record's packed layout, in byte offsets.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Registered field name. |
| `kind` | `string` | `""` | — | — | — | Stored field kind. |
| `offset` | `number` | `0` | — | — | — | Byte offset from the start of the packed record. |
| `size` | `number` | `0` | — | — | — | Field storage size in bytes. |
| `readonly` | `boolean` | `false` | — | — | — | The host must not write this field. |
| `element` | `string` | `""` | — | — | optional | A list's element kind; absent for scalar fields. |
| `capacity` | `number` | `0` | — | — | optional | A list's capacity in elements. |
| `variants` | `readonly string[]` | `[]` | — | — | optional | Enum cases, in stored index order. |

```rust
/// One field of a reflected record's packed layout, in byte offsets.
pub struct PackedLayoutField {
    /// Registered field name.
    pub name: String,
    /// Stored field kind.
    pub kind: String,
    /// Byte offset from the start of the packed record.
    pub offset: u32,
    /// Field storage size in bytes.
    pub size: u32,
    /// The host must not write this field.
    pub readonly: bool,
    /// A list's element kind; absent for scalar fields.
    #[og::optional]
    pub element: String,
    /// A list's capacity in elements.
    #[og::optional]
    pub capacity: u32,
    /// Enum cases, in stored index order.
    #[og::optional]
    pub variants: List<String>,
}
```

<sub>Module `game` line 612</sub>
