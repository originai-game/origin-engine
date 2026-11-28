<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-setObstacle"></a>

### `og.nav.setObstacle`

Set, move or (with no box) remove an obstacle on a navmesh: the spans under the box (grown by the agent radius) are blocked and only the tiles it touches, and their neighbours, are rebuilt. Agents on the mesh re-plan. World state.

```ts
og.nav.setObstacle(world: World, mesh: Navigation, id: number, obstacle?: NavBox): Result<NavRebuild>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `mesh` | `Navigation` | no | The navmesh. |
| `id` | `number` | no | The obstacle's id, the game's own (a door's number). |
| `obstacle` | `NavBox` | yes | The box; omitted removes the obstacle. |

**Returns** `Result<NavRebuild>`: Refused for an unknown navmesh.

Binding symbol `og_nav_set_obstacle` · publish builds: kept

```rust
/// Set, move or (with no box) remove an obstacle on a navmesh: the spans under the box (grown by the agent radius) are blocked and only the tiles it touches, and their neighbours, are rebuilt. Agents on the mesh re-plan. World state.
#[og::returns("Refused for an unknown navmesh.")]
pub fn setObstacle(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// The obstacle's id, the game's own (a door's number).
    id: u32,
    /// The box; omitted removes the obstacle.
    #[og::optional]
    obstacle: NavBox,
) -> Result<NavRebuild> {
}
```

<sub>Module `nav` line 694</sub>
