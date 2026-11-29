<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-setMesh"></a>

### `og.physics.setMesh`

Register (or replace) the geometry a convex or triangle-mesh Collider names by its mesh handle. Loaded glTF geometries are registered under their own handles already; meshes are assets, not world state: world.snapshot carries a mesh, convex-hull or height-field collider by its handle and scale, not its triangles, and world.restore rebuilds the collider from the geometry registered then (so load or register it before restoring; a save naming one that is not is refused).

```ts
og.physics.setMesh(world: World, mesh: Geometry, desc?: MeshDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `mesh` | `Geometry` | no | The handle colliders name in Collider.mesh. |
| `desc` | `MeshDesc` | yes | Positions and triangles. |

**Returns** `Result<void>`: Refused for an empty, non-finite or out-of-range mesh.

Binding symbol `og_physics_set_mesh` · publish builds: kept

```rust
/// Register (or replace) the geometry a convex or triangle-mesh Collider names by its mesh handle. Loaded glTF geometries are registered under their own handles already; meshes are assets, not world state: world.snapshot carries a mesh, convex-hull or height-field collider by its handle and scale, not its triangles, and world.restore rebuilds the collider from the geometry registered then (so load or register it before restoring; a save naming one that is not is refused).
#[og::returns("Refused for an empty, non-finite or out-of-range mesh.")]
pub fn setMesh(
    /// The world.
    world: World,
    /// The handle colliders name in Collider.mesh.
    mesh: Geometry,
    /// Positions and triangles.
    desc: MeshDesc,
) -> Result<Void> {
}
```

<sub>Module `physics` line 2778</sub>
