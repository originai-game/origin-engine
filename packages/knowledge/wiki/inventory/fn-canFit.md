<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="fn-canFit"></a>

### `og.inventory.canFit`

Whether `count` of a row fit in a container now: onto its stacks of that row up to the row's stack limit, then into its empty slots.

```ts
og.inventory.canFit(world: World, container: Entity, item: TableRow, count: number): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `container` | `Entity` | no | The og.Container. |
| `item` | `TableRow` | no | The row. |
| `count` | `number` | no | How many. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether `count` of a row fit in a container now: onto its stacks of that row up to the row's stack limit, then into its empty slots.
#[og::host(false)]
pub fn canFit(
    /// The world.
    world: World,
    /// The og.Container.
    container: Entity,
    /// The row.
    item: TableRow,
    /// How many.
    count: u32,
) -> bool {
}
```

<sub>Module `inventory` line 133</sub>
