<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-leaderboardSubmit"></a>

### `og.platform.leaderboardSubmit`

Submit a score; the board keeps the player's best.

```ts
og.platform.leaderboardSubmit(world: World, desc?: LeaderboardSubmitDesc): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `LeaderboardSubmitDesc` | yes | The board, the score and its order. |

**Returns** `Result<number>`: Refused for a score that is not finite. The answer's data is `{ board, rank, best }`, or `{ board, rank: null, queued: true }` while offline.

Binding symbol `og_platform_leaderboard_submit` · publish builds: kept

```rust
/// Submit a score; the board keeps the player's best.
#[og::returns(
    "Refused for a score that is not finite. The answer's data is `{ board, rank, best }`, or `{ board, rank: null, queued: true }` while offline."
)]
pub fn leaderboardSubmit(
    /// The world.
    world: World,
    /// The board, the score and its order.
    desc: LeaderboardSubmitDesc,
) -> Result<u32> {
}
```

<sub>Module `platform` line 212</sub>
