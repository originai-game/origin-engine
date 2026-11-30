<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="fn-punch"></a>

### `og.camera.punch`

A zoom punch: the view narrows by `amount` and springs back by Camera.punchDecay. Visual only.

```ts
og.camera.punch(world: World, amount: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `amount` | `number` | no | The fraction to zoom in (negative zooms out), -0.9 to 4. |

**Returns** `Result<void>`.

Binding symbol `og_camera_punch` · publish builds: kept

```rust
/// A zoom punch: the view narrows by `amount` and springs back by Camera.punchDecay. Visual only.
pub fn punch(
    /// The world.
    world: World,
    /// The fraction to zoom in (negative zooms out), -0.9 to 4.
    amount: f32,
) -> Result<Void> {
}
```

<sub>Module `camera` line 1077</sub>
