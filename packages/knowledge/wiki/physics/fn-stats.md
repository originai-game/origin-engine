<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-stats"></a>

### `og.physics.stats`

What the last physics step cost: each phase's time and whether it ran on the lanes pool. All zero before the first step.

```ts
og.physics.stats(world: World): Result<PhysicsStats>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `Result<PhysicsStats>`: Refused for an engine without physics.

Binding symbol `og_physics_stats` · publish builds: kept

```rust
/// What the last physics step cost: each phase's time and whether it ran on the lanes pool. All zero before the first step.
#[og::returns("Refused for an engine without physics.")]
pub fn stats(
    /// The world.
    world: World,
) -> Result<PhysicsStats> {
}
```

<sub>Module `physics` line 3055</sub>
