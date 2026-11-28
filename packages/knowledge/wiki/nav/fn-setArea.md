<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-setArea"></a>

### `og.nav.setArea`

Set, move or (with no desc) remove a run-time area on a navmesh (water, mud, a road): its tiles rebuild so no polygon mixes areas, and agents re-plan, weighing it by their og.NavFilter. World state.

```ts
og.nav.setArea(world: World, mesh: Navigation, id: number, desc?: NavAreaDesc): Result<NavRebuild>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `mesh` | `Navigation` | no | The navmesh. |
| `id` | `number` | no | The area's id, the game's own. |
| `desc` | `NavAreaDesc` | yes | The shape and the area; omitted removes it. |

**Returns** `Result<NavRebuild>`: Refused for an unknown navmesh or an area past 63.

Binding symbol `og_nav_set_area` · publish builds: kept

```rust
/// Set, move or (with no desc) remove a run-time area on a navmesh (water, mud, a road): its tiles rebuild so no polygon mixes areas, and agents re-plan, weighing it by their og.NavFilter. World state.
#[og::returns("Refused for an unknown navmesh or an area past 63.")]
pub fn setArea(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// The area's id, the game's own.
    id: u32,
    /// The shape and the area; omitted removes it.
    #[og::optional]
    desc: NavAreaDesc,
) -> Result<NavRebuild> {
}
```

<sub>Module `nav` line 724</sub>
