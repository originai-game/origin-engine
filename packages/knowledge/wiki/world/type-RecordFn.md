<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-RecordFn"></a>

### `RecordFn` (callback)

A value's new form: called once per saved value of the type, in storage order.

Game code supplies this function.

```ts
type RecordFn = (value: unknown, entity: Entity | null) => unknown
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `value` | `unknown` | no | The old record: its fields by name, as saved. |
| `entity` | `Entity \| null` | no | Its entity, or null for the type's resource. |

```rust
/// A value's new form: called once per saved value of the type, in storage order.
#[og::callback]
pub fn RecordFn(
    /// The old record: its fields by name, as saved.
    value: Json,
    /// Its entity, or null for the type's resource.
    entity: Option<Entity>,
) -> Json {
}
```

<sub>Module `world` line 92</sub>
