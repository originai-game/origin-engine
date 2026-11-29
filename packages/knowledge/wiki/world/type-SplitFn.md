<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-SplitFn"></a>

### `SplitFn` (callback)

Where one saved value goes when its type splits.

Game code supplies this function.

```ts
type SplitFn = (value: WireValue, entity: Entity | null) => WireValue
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `value` | `WireValue` | no | The old record. |
| `entity` | `Entity \| null` | no | Its entity, or null for the resource. |

```rust
/// Where one saved value goes when its type splits.
#[og::callback]
pub fn SplitFn(
    /// The old record.
    value: WireValue,
    /// Its entity, or null for the resource.
    entity: Option<Entity>,
) -> WireValue {
}
```

<sub>Module `world` line 102</sub>
