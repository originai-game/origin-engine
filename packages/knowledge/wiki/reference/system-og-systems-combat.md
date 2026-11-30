<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="system-og-systems-combat"></a>
### `og.systems.combat`

Combat systems in order: og.combatIndex (lists og.Attack), og.combat (applies HitEvents and steps attacks), and og.projectiles (integrates Projectile velocity, gravity and lifetimeTicks). Usage: `systems: [...og.systems.combat, ...yours]`.

```ts
const combat: readonly System[]
```

```rust
/// Combat systems in order: og.combatIndex (lists og.Attack), og.combat (applies HitEvents and steps attacks), and og.projectiles (integrates Projectile velocity, gravity and lifetimeTicks). Usage: `systems: [...og.systems.combat, ...yours]`.
#[og::value]
pub const combat: List<System> = value;
```

<sub>Module `systems` line 8</sub>
