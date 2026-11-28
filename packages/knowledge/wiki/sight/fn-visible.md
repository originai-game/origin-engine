<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`sight`](../sight.md) · [index](../index.md)

<a id="fn-visible"></a>

### `og.sight.visible`

Whether a team sees a point this tick: the point's cell of the og.SightMap is within one of the team's og.Sight and not hidden. Use it to hide what stands in the fog (an enemy unit is drawn while `visible` holds for the player's team) and for what an AI may know.

Also known as: is visible to team, can see position, in fog of war, is in line of sight, unit visible, is revealed

```ts
og.sight.visible(world: World, team: number, point: Vector3): Result<boolean>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `team` | `number` | no | The team (0 to 31). |
| `point` | `Vector3` | no | The point, in world space (its x and z on the ground plane, x and y on the flat plane). |

**Returns** `Result<boolean>`: False outside the map, and in a world without an og.SightMap. Refused for a point that is not finite.

Binding symbol `og_sight_visible` · publish builds: kept

```rust
/// Whether a team sees a point this tick: the point's cell of the og.SightMap is within one of the team's og.Sight and not hidden. Use it to hide what stands in the fog (an enemy unit is drawn while `visible` holds for the player's team) and for what an AI may know.
#[og::aliases(
    "is visible to team, can see position, in fog of war, is in line of sight, unit visible, is revealed"
)]
#[og::returns(
    "False outside the map, and in a world without an og.SightMap. Refused for a point that is not finite."
)]
pub fn visible(
    /// The world.
    world: World,
    /// The team (0 to 31).
    team: u32,
    /// The point, in world space (its x and z on the ground plane, x and y on the flat plane).
    point: Vector3,
) -> Result<bool> {
}
```

<sub>Module `sight` line 74</sub>
