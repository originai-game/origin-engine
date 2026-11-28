<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="fn-teleport"></a>

### `og.shared.teleport`

Move this avatar anywhere at once (a map click, a portal): its og.Transform is set and the next proposal is a teleport, which the server takes past the speed rule when its policy allows, and remote clients draw at once instead of moving it across.

```ts
og.shared.teleport(world: World, position: Vector3): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `position` | `Vector3` | no | Where, in world space. |

**Returns** `Result<void>`: Refused without an og.SharedAvatar entity or for a position that is not finite.

Binding symbol `og_shared_teleport` · publish builds: kept

```rust
/// Move this avatar anywhere at once (a map click, a portal): its og.Transform is set and the next proposal is a teleport, which the server takes past the speed rule when its policy allows, and remote clients draw at once instead of moving it across.
#[og::returns("Refused without an og.SharedAvatar entity or for a position that is not finite.")]
pub fn teleport(
    /// The world.
    world: World,
    /// Where, in world space.
    position: Vector3,
) -> Result<Void> {
}
```

<sub>Module `shared` line 295</sub>
