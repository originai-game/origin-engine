<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="system-og-systems-combat"></a>
### `og.systems.combat`

The combat systems, in order: og.combatIndex (lists every og.Attack) and og.combat (last tick's hits as damage, then each og.Attack's move, links and hit volumes). They do nothing until an entity carries og.Attack or og.Health. Usage: `systems: [...og.systems.combat, ...yours]`.

```ts
const combat: readonly System[]
```

```rust
/// The combat systems, in order: og.combatIndex (lists every og.Attack) and og.combat (last tick's hits as damage, then each og.Attack's move, links and hit volumes). They do nothing until an entity carries og.Attack or og.Health. Usage: `systems: [...og.systems.combat, ...yours]`.
#[og::value]
pub const combat: List<System> = value;
```

<sub>Module `systems` line 8</sub>
