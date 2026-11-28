<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`sight`](../sight.md) · [index](../index.md)

<a id="fn-explored"></a>

### `og.sight.explored`

Whether a team has ever seen a point (or had it revealed): its cell of the og.SightMap is explored.

Also known as: has seen, was explored, discovered area, map revealed at

```ts
og.sight.explored(world: World, team: number, point: Vector3): Result<boolean>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `team` | `number` | no | The team (0 to 31). |
| `point` | `Vector3` | no | The point, in world space. |

**Returns** `Result<boolean>`: False outside the map, and in a world without an og.SightMap. Refused for a point that is not finite.

Binding symbol `og_sight_explored` · publish builds: kept

```rust
/// Whether a team has ever seen a point (or had it revealed): its cell of the og.SightMap is explored.
#[og::aliases("has seen, was explored, discovered area, map revealed at")]
#[og::returns(
    "False outside the map, and in a world without an og.SightMap. Refused for a point that is not finite."
)]
pub fn explored(
    /// The world.
    world: World,
    /// The team (0 to 31).
    team: u32,
    /// The point, in world space.
    point: Vector3,
) -> Result<bool> {
}
```

<sub>Module `sight` line 91</sub>
