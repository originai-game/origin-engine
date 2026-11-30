<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="fn-shake"></a>

### `og.camera.shake`

Add screen shake: trauma, clamped to 1, which og.Camera decays by traumaDecay. The shake grows with trauma squared. Visual only. Systems may call it; it takes effect at the engine's og.camera system this tick.

Also known as: screen shake, camera shake, screen trembles when hit, hit shake, trauma, Cinemachine impulse

```ts
og.camera.shake(world: World, trauma: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `trauma` | `number` | no | Trauma to add, 0 to 1. |

**Returns** `Result<void>`.

Binding symbol `og_camera_shake` · publish builds: kept

```rust
/// Add screen shake: trauma, clamped to 1, which og.Camera decays by traumaDecay. The shake grows with trauma squared. Visual only. Systems may call it; it takes effect at the engine's og.camera system this tick.
#[og::aliases(
    "screen shake, camera shake, screen trembles when hit, hit shake, trauma, Cinemachine impulse"
)]
pub fn shake(
    /// The world.
    world: World,
    /// Trauma to add, 0 to 1.
    trauma: f32,
) -> Result<Void> {
}
```

<sub>Module `camera` line 1065</sub>
