<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-findPath"></a>

### `og.nav.findPath`

A path between two points on a grid or a navmesh, now: corners, length and whether it reaches the end.

Also known as: pathfinding, A*, route, shortest path, Unity NavMesh.CalculatePath, Godot get_simple_path

```ts
og.nav.findPath(world: World, desc?: PathDesc): Result<NavPath>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `PathDesc` | yes | The grid or navmesh and the two points. |

**Returns** `Result<NavPath>`: Refused for an unknown grid or navmesh, or when no path starts (an end off the grid or mesh).

Binding symbol `og_nav_find_path` · publish builds: kept

```rust
/// A path between two points on a grid or a navmesh, now: corners, length and whether it reaches the end.
#[og::aliases(
    "pathfinding, A*, route, shortest path, Unity NavMesh.CalculatePath, Godot get_simple_path"
)]
#[og::returns(
    "Refused for an unknown grid or navmesh, or when no path starts (an end off the grid or mesh)."
)]
pub fn findPath(
    /// The world.
    world: World,
    /// The grid or navmesh and the two points.
    desc: PathDesc,
) -> Result<NavPath> {
}
```

<sub>Module `nav` line 620</sub>
