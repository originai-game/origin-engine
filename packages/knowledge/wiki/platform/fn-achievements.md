<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-achievements"></a>

### `og.platform.achievements`

The player's achievements in this game.

```ts
og.platform.achievements(world: World): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `number`: The answer's data is `{ achievements: [{ id, percent, unlocked, time }] }`, time the unlock's UTC milliseconds or null.

Binding symbol `og_platform_achievements` · publish builds: kept

```rust
/// The player's achievements in this game.
#[og::returns(
    "The answer's data is `{ achievements: [{ id, percent, unlocked, time }] }`, time the unlock's UTC milliseconds or null."
)]
pub fn achievements(
    /// The world.
    world: World,
) -> u32 {
}
```

<sub>Module `platform` line 572</sub>
