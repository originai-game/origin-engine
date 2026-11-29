<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`reflect`](../reflect.md) · [index](../index.md)

<a id="type-ReflectedField"></a>

### `ReflectedField` (struct)

One declared column transported to the runtime.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Declared field name. |
| `kind` | `string` | `""` | — | — | — | Scalar, handle, text or list element kind named by its field factory. |
| `default` | `WireValue` | `null` | — | — | — | Initial field value, encoded directly as open OGWire data. |
| `options` | `FieldOptions` | `{}` | — | — | — | Authored bounds, units and inspector metadata. |
| `capacity` | `number \| null` | `null` | — | — | — | Text capacity, or null for a field without a text capacity. |
| `list` | `number \| null` | `null` | — | — | — | List capacity in elements, or null for a scalar field. |

```rust
/// One declared column transported to the runtime.
pub struct ReflectedField {
    /// Declared field name.
    pub name: String,
    /// Scalar, handle, text or list element kind named by its field factory.
    pub kind: String,
    /// Initial field value, encoded directly as open OGWire data.
    pub default: WireValue,
    /// Authored bounds, units and inspector metadata.
    pub options: FieldOptions,
    /// Text capacity, or null for a field without a text capacity.
    pub capacity: Option<u32>,
    /// List capacity in elements, or null for a scalar field.
    pub list: Option<u32>,
}
```

<sub>Module `reflect` line 24</sub>
