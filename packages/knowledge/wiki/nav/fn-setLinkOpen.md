<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-setLinkOpen"></a>

### `og.nav.setLinkOpen`

Open or close an off-mesh link (a door): a closed one is never planned across, and agents on the mesh re-plan. World state.

Also known as: door, gate, open or close a passage, off-mesh link, Unity NavMeshLink, Godot NavigationLink

```ts
og.nav.setLinkOpen(world: World, mesh: Navigation, id: number, open: boolean): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `mesh` | `Navigation` | no | The navmesh. |
| `id` | `number` | no | The link's id. |
| `open` | `boolean` | no | Open. |

**Returns** `Result<void>`: Refused for an unknown navmesh or link.

Binding symbol `og_nav_set_link_open` · publish builds: kept

```rust
/// Open or close an off-mesh link (a door): a closed one is never planned across, and agents on the mesh re-plan. World state.
#[og::aliases(
    "door, gate, open or close a passage, off-mesh link, Unity NavMeshLink, Godot NavigationLink"
)]
#[og::returns("Refused for an unknown navmesh or link.")]
pub fn setLinkOpen(
    /// The world.
    world: World,
    /// The navmesh.
    mesh: Navigation,
    /// The link's id.
    id: u32,
    /// Open.
    open: bool,
) -> Result<Void> {
}
```

<sub>Module `nav` line 756</sub>
