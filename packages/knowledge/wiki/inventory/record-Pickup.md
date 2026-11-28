<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="record-Pickup"></a>

### `og.Pickup` (component)

An og.ItemStack lying in the world, with a sensor og.Collider on its entity: og.systems.inventory moves it into the og.Container of an og.Collector inside the sensor, in entity order, and despawns it once it is empty.

Also known as: pickup, loot drop, collectible, coin, item on the ground, auto pickup

Token `og.Pickup`, registered under the schema name `og.Pickup`; its value type is `Pickup`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `partial` | `boolean` | `false` | — | — | — | Take what fits and leave the rest lying; otherwise it is taken whole or not at all. |

```rust
/// An og.ItemStack lying in the world, with a sensor og.Collider on its entity: og.systems.inventory moves it into the og.Container of an og.Collector inside the sensor, in entity order, and despawns it once it is empty.
#[og::aliases("pickup, loot drop, collectible, coin, item on the ground, auto pickup")]
#[og::component]
pub struct Pickup {
    /// Take what fits and leave the rest lying; otherwise it is taken whole or not at all.
    pub partial: bool,
}
```

<sub>Module `inventory` line 35</sub>
