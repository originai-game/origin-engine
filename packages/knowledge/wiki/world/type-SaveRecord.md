<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-SaveRecord"></a>

### `SaveRecord` (struct)

One saved value of a type: a component of an entity, or (entity null) the type's resource.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity \| null` | `null` | — | — | — | The saved entity, or null for the resource. |
| `value` | `WireValue` | `null` | — | — | — | The value's fields by name, as saved. |

```rust
/// One saved value of a type: a component of an entity, or (entity null) the type's resource.
pub struct SaveRecord {
    /// The saved entity, or null for the resource.
    pub entity: Option<Entity>,
    /// The value's fields by name, as saved.
    pub value: WireValue,
}
```

<sub>Module `world` line 59</sub>
