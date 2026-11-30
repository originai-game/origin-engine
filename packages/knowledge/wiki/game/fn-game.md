<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="fn-game"></a>

### `og.game`

Declare the game. The bundle's default export is its result.

```ts
og.game(desc?: GameDesc): Game
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `GameDesc` | yes | Tick, scenes, systems and commands. |

**Returns** `Game`.

Binding symbol `og_game_game` · publish builds: kept

```rust
/// Declare the game. The bundle's default export is its result.
#[og::custom]
pub fn game(
    /// Tick, scenes, systems and commands.
    desc: GameDesc,
) -> Game {
}
```

<sub>Module `game` line 604</sub>
