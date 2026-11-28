<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="fn-explode2d"></a>

### `og.destruction.explode2d`

A blast on every og.PixelTerrain in reach, this tick, as carve2d: a hole of `radius`, the ring of ground `debris` wide round it cut into Voronoi pieces and thrown outwards, the islands it cuts loose and the pieces already in reach pushed outwards. Push other bodies with og.physics.applyImpulse.

Also known as: 2D explosion, worms explosion, blast terrain

```ts
og.destruction.explode2d(world: World, desc?: Explosion2dDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `Explosion2dDesc` | yes | Its centre, reach and push. |

**Returns** `Result<void>`: Refused for a point or a size that is not finite.

Binding symbol `og_destruction_explode2d` · publish builds: kept

```rust
/// A blast on every og.PixelTerrain in reach, this tick, as carve2d: a hole of `radius`, the ring of ground `debris` wide round it cut into Voronoi pieces and thrown outwards, the islands it cuts loose and the pieces already in reach pushed outwards. Push other bodies with og.physics.applyImpulse.
#[og::aliases("2D explosion, worms explosion, blast terrain")]
#[og::returns("Refused for a point or a size that is not finite.")]
pub fn explode2d(
    /// The world.
    world: World,
    /// Its centre, reach and push.
    desc: Explosion2dDesc,
) -> Result<Void> {
}
```

<sub>Module `destruction` line 617</sub>
