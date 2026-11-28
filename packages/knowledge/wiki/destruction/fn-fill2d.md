<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="fn-fill2d"></a>

### `og.destruction.fill2d`

Make a round patch of an og.PixelTerrain solid (ground, or bedrock), this tick, as carve2d. Bedrock stays bedrock.

Also known as: build terrain, add ground, paint terrain

```ts
og.destruction.fill2d(world: World, entity: Entity, desc?: Fill2dDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with og.PixelTerrain. |
| `desc` | `Fill2dDesc` | yes | Where, how big and what with. |

**Returns** `Result<void>`: Refused for an entity without og.PixelTerrain, or a point or radius that is not finite.

Binding symbol `og_destruction_fill2d` · publish builds: kept

```rust
/// Make a round patch of an og.PixelTerrain solid (ground, or bedrock), this tick, as carve2d. Bedrock stays bedrock.
#[og::aliases("build terrain, add ground, paint terrain")]
#[og::returns(
    "Refused for an entity without og.PixelTerrain, or a point or radius that is not finite."
)]
pub fn fill2d(
    /// The world.
    world: World,
    /// An entity with og.PixelTerrain.
    entity: Entity,
    /// Where, how big and what with.
    desc: Fill2dDesc,
) -> Result<Void> {
}
```

<sub>Module `destruction` line 602</sub>
