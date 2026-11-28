<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="fn-merge"></a>

### `og.inventory.merge`

Move as much of one slot into another as fits: into an empty slot, or onto a stack of the same row up to its limit; the rest stays. The two may be in different containers.

Also known as: stack items, combine stacks, drop onto slot

```ts
og.inventory.merge(world: World, from: Entity, into: Entity): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `from` | `Entity` | no | The og.ItemStack slot taken from. |
| `into` | `Entity` | no | The og.ItemStack slot put into. |

**Returns** `Result<number>`: How many moved (0 when the other slot is full or holds another row); refused for an entity that is not a slot.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Move as much of one slot into another as fits: into an empty slot, or onto a stack of the same row up to its limit; the rest stays. The two may be in different containers.
#[og::aliases("stack items, combine stacks, drop onto slot")]
#[og::host(false)]
#[og::returns(
    "How many moved (0 when the other slot is full or holds another row); refused for an entity that is not a slot."
)]
pub fn merge(
    /// The world.
    world: World,
    /// The og.ItemStack slot taken from.
    from: Entity,
    /// The og.ItemStack slot put into.
    into: Entity,
) -> Result<u32> {
}
```

<sub>Module `inventory` line 213</sub>
