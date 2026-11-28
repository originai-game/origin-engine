<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="fn-slots"></a>

### `og.inventory.slots`

A container's slots in slot order (og.ItemStack entities, empty ones too): what a backpack screen lists. A system that calls this or another og.inventory function lists og.Container and og.ItemStack in its writes.

```ts
og.inventory.slots(world: World, container: Entity): readonly Entity[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `container` | `Entity` | no | The og.Container. |

**Returns** `readonly Entity[]`: Empty for an entity without og.Container, or before its slots are placed.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A container's slots in slot order (og.ItemStack entities, empty ones too): what a backpack screen lists. A system that calls this or another og.inventory function lists og.Container and og.ItemStack in its writes.
#[og::host(false)]
#[og::returns("Empty for an entity without og.Container, or before its slots are placed.")]
pub fn slots(
    /// The world.
    world: World,
    /// The og.Container.
    container: Entity,
) -> List<Entity> {
}
```

<sub>Module `inventory` line 110</sub>
