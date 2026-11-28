<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-leaderboardAround"></a>

### `og.platform.leaderboardAround`

The entries around the player's rank.

```ts
og.platform.leaderboardAround(world: World, desc?: LeaderboardQueryDesc): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `LeaderboardQueryDesc` | yes | The board and how many around the player. |

**Returns** `number`: The answer's data is the leaderboardTop shape with the entries around the player's rank.

Binding symbol `og_platform_leaderboard_around` · publish builds: kept

```rust
/// The entries around the player's rank.
#[og::returns(
    "The answer's data is the leaderboardTop shape with the entries around the player's rank."
)]
pub fn leaderboardAround(
    /// The world.
    world: World,
    /// The board and how many around the player.
    desc: LeaderboardQueryDesc,
) -> u32 {
}
```

<sub>Module `platform` line 235</sub>
