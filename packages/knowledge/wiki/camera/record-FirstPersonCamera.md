<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-FirstPersonCamera"></a>

### `og.FirstPersonCamera` (component)

First-person 3D camera anchored at the entity's position plus `eyeOffset`: reads a two-axis `lookAction` (pointer-locked mouse, gamepad right stick or touch look pad) to update `yaw` and clamped `pitch`, optionally turns the entity's horizontal facing to match (`syncBodyYaw`), and writes og.Camera (or `vcam`'s og.Transform). Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.

Also known as: first person camera, FPS camera, mouse look, eye camera, free look

Token `og.FirstPersonCamera`, registered under the schema name `og.FirstPersonCamera`; its value type is `FirstPersonCamera`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `eyeOffset` | `Vector3` | `{ x: 0, y: 1.6, z: 0 }` | — | `m` | tunable, worldspace `none` | Eye position relative to the entity's og.Transform.position. |
| `lookAction` | `string` | `""` | — | — | `str(32)`: at most 32 bytes of UTF-8 | Two-axis input action turning yaw (x right) and pitch (y up); empty disables look input. |
| `yaw` | `number` | `0` | — | `rad` | tunable | Horizontal camera rotation about +Y: 0 looks down -Z, decreasing turns right towards +X. |
| `pitch` | `number` | `0` | — | `rad` | tunable | Vertical look angle above the horizon (positive looks up). |
| `minPitch` | `number` | `-1.4835` | -1.57 … 1.57 | `rad` | tunable | Lowest pitch allowed. |
| `maxPitch` | `number` | `1.4835` | -1.57 … 1.57 | `rad` | tunable | Highest pitch allowed. |
| `sensitivity` | `number` | `0.003` | ≥ 0 | — | tunable | Radians per unit of `lookAction`. |
| `syncBodyYaw` | `boolean` | `true` | — | — | — | Keep the entity's own og.Transform.quaternion turned horizontally (+Z) along the camera's forward direction. |
| `vcam` | `Entity` | `0` | — | — | — | Optional entity (typically carrying og.VirtualCamera) whose og.Transform receives the solved eye pose so og.CameraBrain blends it; 0 writes og.Camera directly. |
| `enabled` | `boolean` | `true` | — | — | — | Read look input while true. |
| `primed` | `boolean` | `false` | — | — | read only | Controller state: initialized on the first tick. |

```rust
/// First-person 3D camera anchored at the entity's position plus `eyeOffset`: reads a two-axis `lookAction` (pointer-locked mouse, gamepad right stick or touch look pad) to update `yaw` and clamped `pitch`, optionally turns the entity's horizontal facing to match (`syncBodyYaw`), and writes og.Camera (or `vcam`'s og.Transform). Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.
#[og::aliases("first person camera, FPS camera, mouse look, eye camera, free look")]
#[og::component]
pub struct FirstPersonCamera {
    /// Eye position relative to the entity's og.Transform.position.
    #[og::default(0, 1.6, 0)]
    #[og::unit(m)]
    #[og::worldspace(none)]
    #[og::tunable]
    pub eyeOffset: Vector3,
    /// Two-axis input action turning yaw (x right) and pitch (y up); empty disables look input.
    pub lookAction: str<32>,
    /// Horizontal camera rotation about +Y: 0 looks down -Z, decreasing turns right towards +X.
    #[og::unit(rad)]
    #[og::tunable]
    pub yaw: f32,
    /// Vertical look angle above the horizon (positive looks up).
    #[og::unit(rad)]
    #[og::tunable]
    pub pitch: f32,
    /// Lowest pitch allowed.
    #[og::default(-1.4835)]
    #[og::min(-1.57)]
    #[og::max(1.57)]
    #[og::unit(rad)]
    #[og::tunable]
    pub minPitch: f32,
    /// Highest pitch allowed.
    #[og::default(1.4835)]
    #[og::min(-1.57)]
    #[og::max(1.57)]
    #[og::unit(rad)]
    #[og::tunable]
    pub maxPitch: f32,
    /// Radians per unit of `lookAction`.
    #[og::default(0.003)]
    #[og::min(0)]
    #[og::tunable]
    pub sensitivity: f32,
    /// Keep the entity's own og.Transform.quaternion turned horizontally (+Z) along the camera's forward direction.
    #[og::default(true)]
    pub syncBodyYaw: bool,
    /// Optional entity (typically carrying og.VirtualCamera) whose og.Transform receives the solved eye pose so og.CameraBrain blends it; 0 writes og.Camera directly.
    pub vcam: Entity,
    /// Read look input while true.
    #[og::default(true)]
    pub enabled: bool,
    /// Controller state: initialized on the first tick.
    #[og::readonly]
    pub primed: bool,
}
```

<sub>Module `camera` line 547</sub>
