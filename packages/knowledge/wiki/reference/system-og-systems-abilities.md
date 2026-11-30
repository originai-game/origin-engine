<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="system-og-systems-abilities"></a>
### `og.systems.abilities`

The ability systems, in order: og.abilityList, og.statList, og.statusList, og.modifierList, then og.abilities (charges, locks and presses, then statuses merged and counted down, then stats' values). Idle without those records. Usage: `systems: [...og.systems.abilities, ...yours]`.

```ts
const abilities: readonly System[]
```

```rust
/// The ability systems, in order: og.abilityList, og.statList, og.statusList, og.modifierList, then og.abilities (charges, locks and presses, then statuses merged and counted down, then stats' values). Idle without those records. Usage: `systems: [...og.systems.abilities, ...yours]`.
#[og::value]
pub const abilities: List<System> = value;
```

<sub>Module `systems` line 20</sub>
