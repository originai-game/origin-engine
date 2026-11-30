<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="system-og-systems-inventory"></a>
### `og.systems.inventory`

The inventory systems, in order: og.containers and og.pickups (list each kind) and og.inventory (places each container's missing slots, then each og.Pickup into the og.Collector inside its sensor). Idle without those records. Usage: `systems: [...og.systems.inventory, ...yours]`.

```ts
const inventory: readonly System[]
```

```rust
/// The inventory systems, in order: og.containers and og.pickups (list each kind) and og.inventory (places each container's missing slots, then each og.Pickup into the og.Collector inside its sensor). Idle without those records. Usage: `systems: [...og.systems.inventory, ...yours]`.
#[og::value]
pub const inventory: List<System> = value;
```

<sub>Module `systems` line 16</sub>
