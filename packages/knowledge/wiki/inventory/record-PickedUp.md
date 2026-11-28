<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="record-PickedUp"></a>

### `og.PickedUp` (event)

An og.Collector took some of an og.Pickup: sent by og.systems.inventory the tick it was moved.

Also known as: on pickup, item collected, loot taken

Token `og.PickedUp`, registered under the schema name `og.PickedUp`; its value type is `PickedUp`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `collector` | `Entity` | `0` | — | — | — | The og.Collector. |
| `pickup` | `Entity` | `0` | — | — | — | The og.Pickup; despawned when og.inventory returns once it is empty. |
| `item` | `TableRow` | `0` | — | — | — | The row taken. |
| `count` | `number` | `0` | — | — | — | How many were moved. |

```rust
/// An og.Collector took some of an og.Pickup: sent by og.systems.inventory the tick it was moved.
#[og::aliases("on pickup, item collected, loot taken")]
#[og::event]
pub struct PickedUp {
    /// The og.Collector.
    pub collector: Entity,
    /// The og.Pickup; despawned when og.inventory returns once it is empty.
    pub pickup: Entity,
    /// The row taken.
    pub item: TableRow,
    /// How many were moved.
    pub count: u32,
}
```

<sub>Module `inventory` line 51</sub>
