<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-leaderboardTop"></a>

### `og.platform.leaderboardTop`

The best entries of a board, and the player's own.

Also known as: high scores, leaderboard, ranking, top players

```ts
og.platform.leaderboardTop(world: World, desc?: LeaderboardQueryDesc): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `LeaderboardQueryDesc` | yes | The board and how many. |

**Returns** `number`: The answer's data is `{ board, order, entries: [{ rank, name, score, me }], me }`.

Binding symbol `og_platform_leaderboard_top` · publish builds: kept

```rust
/// The best entries of a board, and the player's own.
#[og::aliases("high scores, leaderboard, ranking, top players")]
#[og::returns("The answer's data is `{ board, order, entries: [{ rank, name, score, me }], me }`.")]
pub fn leaderboardTop(
    /// The world.
    world: World,
    /// The board and how many.
    desc: LeaderboardQueryDesc,
) -> u32 {
}
```

<sub>Module `platform` line 224</sub>
