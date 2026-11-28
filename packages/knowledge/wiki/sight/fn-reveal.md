<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`sight`](../sight.md) · [index](../index.md)

<a id="fn-reveal"></a>

### `og.sight.reveal`

Mark the ground within a radius of a point as explored by a team without anyone seeing it: a map bought, a scout's report, the start area. Lasts until og.sight.forget.

Also known as: reveal map, uncover fog, explore area, show map, remove fog of war

```ts
og.sight.reveal(world: World, team: number, point: Vector3, radius: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `team` | `number` | no | The team (0 to 31). |
| `point` | `Vector3` | no | The centre, in world space. |
| `radius` | `number` | no | How far around it, in metres. |

**Returns** `Result<void>`: Refused for a world without an og.SightMap, a team over 31, or a point or radius that is not finite.

Binding symbol `og_sight_reveal` · publish builds: kept

```rust
/// Mark the ground within a radius of a point as explored by a team without anyone seeing it: a map bought, a scout's report, the start area. Lasts until og.sight.forget.
#[og::aliases("reveal map, uncover fog, explore area, show map, remove fog of war")]
#[og::returns(
    "Refused for a world without an og.SightMap, a team over 31, or a point or radius that is not finite."
)]
pub fn reveal(
    /// The world.
    world: World,
    /// The team (0 to 31).
    team: u32,
    /// The centre, in world space.
    point: Vector3,
    /// How far around it, in metres.
    radius: f32,
) -> Result<Void> {
}
```

<sub>Module `sight` line 106</sub>
