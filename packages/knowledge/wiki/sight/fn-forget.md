<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`sight`](../sight.md) · [index](../index.md)

<a id="fn-forget"></a>

### `og.sight.forget`

Forget what a team explored: its map is unexplored again but for what it sees this tick (a new round, a memory wipe).

Also known as: reset fog of war, clear explored, hide map again, unexplore

```ts
og.sight.forget(world: World, team: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `team` | `number` | no | The team (0 to 31). |

**Returns** `Result<void>`: Refused for a world without an og.SightMap or a team over 31.

Binding symbol `og_sight_forget` · publish builds: kept

```rust
/// Forget what a team explored: its map is unexplored again but for what it sees this tick (a new round, a memory wipe).
#[og::aliases("reset fog of war, clear explored, hide map again, unexplore")]
#[og::returns("Refused for a world without an og.SightMap or a team over 31.")]
pub fn forget(
    /// The world.
    world: World,
    /// The team (0 to 31).
    team: u32,
) -> Result<Void> {
}
```

<sub>Module `sight` line 123</sub>
