<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-castRayAll"></a>

### `og.physics.castRayAll`

Every collider along a ray within its reach, one hit each at its first crossing, nearest first (ties in collider entity order, so every host and run list them alike), at most `maxHits`: what a piercing shot passes through, everything under a cursor. The same view of the colliders as og.physics.castRay; its first hit is castRay's.

```ts
og.physics.castRayAll(world: World, desc?: RaycastAllDesc): Result<readonly RaycastHit[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `RaycastAllDesc` | yes | The ray, the filter and the cap. |

**Returns** `Result<readonly RaycastHit[]>`: The hits, nearest first; empty when nothing is hit; refused for a zero direction.

Binding symbol `og_physics_cast_ray_all` · publish builds: kept

```rust
/// Every collider along a ray within its reach, one hit each at its first crossing, nearest first (ties in collider entity order, so every host and run list them alike), at most `maxHits`: what a piercing shot passes through, everything under a cursor. The same view of the colliders as og.physics.castRay; its first hit is castRay's.
#[og::returns("The hits, nearest first; empty when nothing is hit; refused for a zero direction.")]
pub fn castRayAll(
    /// The world.
    world: World,
    /// The ray, the filter and the cap.
    desc: RaycastAllDesc,
) -> Result<List<RaycastHit>> {
}
```

<sub>Module `physics` line 2626</sub>
