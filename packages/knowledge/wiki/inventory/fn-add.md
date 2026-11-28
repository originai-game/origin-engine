<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="fn-add"></a>

### `og.inventory.add`

Put `count` of a row in a container: onto its stacks of that row in slot order up to the stack limit, then into its empty slots in order. All or nothing.

Also known as: give item, add to inventory, grant item

```ts
og.inventory.add(world: World, container: Entity, item: TableRow, count: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `container` | `Entity` | no | The og.Container. |
| `item` | `TableRow` | no | The row. |
| `count` | `number` | no | How many; 0 adds nothing. |

**Returns** `Result<void>`: Refused, changing nothing, when they do not fit, for a row no loaded table has, or inside a system for a container whose slots are not placed yet (the tick it appeared), naming why.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Put `count` of a row in a container: onto its stacks of that row in slot order up to the stack limit, then into its empty slots in order. All or nothing.
#[og::aliases("give item, add to inventory, grant item")]
#[og::host(false)]
#[og::returns(
    "Refused, changing nothing, when they do not fit, for a row no loaded table has, or inside a system for a container whose slots are not placed yet (the tick it appeared), naming why."
)]
pub fn add(
    /// The world.
    world: World,
    /// The og.Container.
    container: Entity,
    /// The row.
    item: TableRow,
    /// How many; 0 adds nothing.
    count: u32,
) -> Result<Void> {
}
```

<sub>Module `inventory` line 147</sub>
