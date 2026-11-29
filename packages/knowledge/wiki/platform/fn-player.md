<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-player"></a>

### `og.platform.player`

Who is playing: an id scoped to this game (the same player has another id in another game) and the name to show.

```ts
og.platform.player(world: World): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `number`: The answer's data is `{ player, name, guest }`, guest true for a player without an account.

Binding symbol `og_platform_player` · publish builds: kept

```rust
/// Who is playing: an id scoped to this game (the same player has another id in another game) and the name to show.
#[og::returns(
    "The answer's data is `{ player, name, guest }`, guest true for a player without an account."
)]
pub fn player(
    /// The world.
    world: World,
) -> u32 {
}
```

<sub>Module `platform` line 657</sub>
