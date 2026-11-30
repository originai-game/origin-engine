<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="fn-kick"></a>

### `og.camera.kick`

A directional nudge of the view (recoil, an impact from one side): offset by `distance` along `direction`, returning by Camera.kickDecay. Visual only.

```ts
og.camera.kick(world: World, direction: Vector3, distance: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `direction` | `Vector3` | no | The direction to push the view (normalised here; zero does nothing). |
| `distance` | `number` | no | How far, in world units. |

**Returns** `Result<void>`.

Binding symbol `og_camera_kick` · publish builds: kept

```rust
/// A directional nudge of the view (recoil, an impact from one side): offset by `distance` along `direction`, returning by Camera.kickDecay. Visual only.
pub fn kick(
    /// The world.
    world: World,
    /// The direction to push the view (normalised here; zero does nothing).
    direction: Vector3,
    /// How far, in world units.
    distance: f32,
) -> Result<Void> {
}
```

<sub>Module `camera` line 1086</sub>
