<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="fn-presentation"></a>

### `og.motion.presentation`

Presentation-only readiness on both hosts, for a host's cover: ready once generated frames and their palette exist for the current rendered frame (authored fallback does not count), or failed with a reason. Game logic must not branch on it: it depends on GPU timing and is outside snapshots and hashes; a development build warns when a system reads it on the gpu backend.

```ts
og.motion.presentation(world: World, entity: Entity): Result<MotionPresentationStatus>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with an og.MotionAgent. |

**Returns** `Result<MotionPresentationStatus>`: Refused for an entity without og.MotionAgent.

Binding symbol `og_motion_presentation` · publish builds: kept

```rust
/// Presentation-only readiness on both hosts, for a host's cover: ready once generated frames and their palette exist for the current rendered frame (authored fallback does not count), or failed with a reason. Game logic must not branch on it: it depends on GPU timing and is outside snapshots and hashes; a development build warns when a system reads it on the gpu backend.
#[og::returns("Refused for an entity without og.MotionAgent.")]
pub fn presentation(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
) -> Result<MotionPresentationStatus> {
}
```

<sub>Module `motion` line 426</sub>
