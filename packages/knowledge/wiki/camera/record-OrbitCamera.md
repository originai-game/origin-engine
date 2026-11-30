<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-OrbitCamera"></a>

### `og.OrbitCamera` (component)

Orbits og.Camera (or `vcam`'s og.Transform) around its entity: `lookAction` turns it (or left-button drag when empty), `zoomAction` or the wheel zooms, `shoulderOffset` frames over-the-shoulder views and `collide` sweeps a sphere clear of walls. Driven by og.systems.cameras (first entity in query order), using deterministic arithmetic.

Also known as: orbit camera, third person camera, TPS camera, over the shoulder camera, spring arm camera, OrbitControls

Token `og.OrbitCamera`, registered under the schema name `og.OrbitCamera`; its value type is `OrbitCamera`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `none` | The orbited point, relative to the entity's position. |
| `lookAction` | `string` | `""` | — | — | `str(32)`: at most 32 bytes of UTF-8 | Two-axis input action that turns azimuth (x) and polar (y): mouse movement, gamepad right stick or a touch look pad. Empty falls back to left-button pointer drag. |
| `zoomAction` | `string` | `""` | — | — | `str(32)`: at most 32 bytes of UTF-8 | One-axis input action that changes distance (positive zooms out); empty reads the mouse wheel. |
| `shoulderOffset` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | tunable, worldspace `none` | Screen-space right (x) and up (y) pivot offset in metres, for third-person over-the-shoulder framing. |
| `distance` | `number` | `10` | ≥ 0.01 | `m` | tunable | How far the camera is from the orbited point, as three.js OrbitControls' distance. |
| `minDistance` | `number` | `1` | ≥ 0.01 | `m` | — | The closest zoom reaches, as three.js OrbitControls.minDistance. |
| `maxDistance` | `number` | `100` | ≥ 0.01 | `m` | — | The farthest zoom reaches, as three.js OrbitControls.maxDistance. |
| `azimuth` | `number` | `0` | — | `rad` | tunable | The heading of the camera from the orbited point: about +Y from +Z towards +X, so 0 puts the camera on the +Z side of the point and half pi on its +X side. |
| `polar` | `number` | `1.1` | 0 … 3.1416 | `rad` | tunable | The angle from +Y: near 0 looks straight down, half pi is level with the point. |
| `minPolarAngle` | `number` | `0.05` | 0 … 3.1416 | `rad` | — | The smallest polar angle a turn reaches, as three.js OrbitControls.minPolarAngle. |
| `maxPolarAngle` | `number` | `3.0916` | 0 … 3.1416 | `rad` | — | The largest polar angle a turn reaches, as three.js OrbitControls.maxPolarAngle. |
| `rotateSpeed` | `number` | `1` | ≥ 0 | — | tunable | Look/drag sensitivity: with `lookAction`, multiplies 0.003 rad per unit; with pointer drag, dragging the play surface's height turns a full circle at 1. |
| `zoomSpeed` | `number` | `1` | ≥ 0 | — | tunable | Zoom sensitivity: at 1, 100 CSS pixels of wheel (or 1 second of full zoomAction) changes distance by a tenth. |
| `smoothTime` | `number` | `0` | ≥ 0 | `s` | tunable | Roughly how long the orbit pivot takes to catch up with the entity; 0 snaps every tick. |
| `autoRotate` | `boolean` | `false` | — | — | — | Turn about the point on its own while not dragged, as three.js OrbitControls.autoRotate. |
| `autoRotateSpeed` | `number` | `0.5` | — | `radps` | tunable | How fast autoRotate turns. |
| `collide` | `boolean` | `false` | — | — | — | Keep a sphere of `radius` clear of solid colliders between the entity's pivot and the camera eye: pulls in immediately and eases back over `recoverTime`. |
| `radius` | `number` | `0.2` | ≥ 0 | `m` | — | The sphere radius spring-arm collision keeps clear. |
| `recoverTime` | `number` | `0.25` | ≥ 0 | `s` | tunable | Roughly how long the camera takes to ease back out once the obstruction clears; 0 snaps. |
| `collisionMask` | `number` | `0` | — | — | — | Physics layers spring-arm collision considers; 0 considers every solid layer. |
| `vcam` | `Entity` | `0` | — | — | — | Optional entity (typically carrying og.VirtualCamera) whose og.Transform receives the solved eye pose so og.CameraBrain blends it; 0 writes og.Camera directly. |
| `enabled` | `boolean` | `true` | — | — | — | Read input; false keeps only autoRotate and the fields' own values. |
| `dragging` | `boolean` | `false` | — | — | read only | Controller state: a left-button drag that started on the play surface is in progress. |
| `pointer` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Controller state: where the pointer was on the previous tick of a drag. |
| `eased` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | Controller state: smoothed pivot position in world space. |
| `pull` | `number` | `0` | — | `m` | read only | Controller state: how far spring-arm collision currently pulls the eye towards the pivot. |
| `primed` | `boolean` | `false` | — | — | read only | Controller state: initialized on the first tick so smoothing snaps cleanly instead of flying from the origin. |

```rust
/// Orbits og.Camera (or `vcam`'s og.Transform) around its entity: `lookAction` turns it (or left-button drag when empty), `zoomAction` or the wheel zooms, `shoulderOffset` frames over-the-shoulder views and `collide` sweeps a sphere clear of walls. Driven by og.systems.cameras (first entity in query order), using deterministic arithmetic.
#[og::aliases("orbit camera, third person camera, TPS camera, over the shoulder camera, spring arm camera, OrbitControls")]
#[og::component]
pub struct OrbitCamera {
    /// The orbited point, relative to the entity's position.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub target: Vector3,
    /// Two-axis input action that turns azimuth (x) and polar (y): mouse movement, gamepad right stick or a touch look pad. Empty falls back to left-button pointer drag.
    pub lookAction: str<32>,
    /// One-axis input action that changes distance (positive zooms out); empty reads the mouse wheel.
    pub zoomAction: str<32>,
    /// Screen-space right (x) and up (y) pivot offset in metres, for third-person over-the-shoulder framing.
    #[og::unit(m)]
    #[og::worldspace(none)]
    #[og::tunable]
    pub shoulderOffset: Vector2,
    /// How far the camera is from the orbited point, as three.js OrbitControls' distance.
    #[og::default(10)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The closest zoom reaches, as three.js OrbitControls.minDistance.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub minDistance: f32,
    /// The farthest zoom reaches, as three.js OrbitControls.maxDistance.
    #[og::default(100)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// The heading of the camera from the orbited point: about +Y from +Z towards +X, so 0 puts the camera on the +Z side of the point and half pi on its +X side.
    #[og::unit(rad)]
    #[og::tunable]
    pub azimuth: f32,
    /// The angle from +Y: near 0 looks straight down, half pi is level with the point.
    #[og::default(1.1)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    #[og::tunable]
    pub polar: f32,
    /// The smallest polar angle a turn reaches, as three.js OrbitControls.minPolarAngle.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    pub minPolarAngle: f32,
    /// The largest polar angle a turn reaches, as three.js OrbitControls.maxPolarAngle.
    #[og::default(3.0916)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    pub maxPolarAngle: f32,
    /// Look/drag sensitivity: with `lookAction`, multiplies 0.003 rad per unit; with pointer drag, dragging the play surface's height turns a full circle at 1.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub rotateSpeed: f32,
    /// Zoom sensitivity: at 1, 100 CSS pixels of wheel (or 1 second of full zoomAction) changes distance by a tenth.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub zoomSpeed: f32,
    /// Roughly how long the orbit pivot takes to catch up with the entity; 0 snaps every tick.
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub smoothTime: f32,
    /// Turn about the point on its own while not dragged, as three.js OrbitControls.autoRotate.
    pub autoRotate: bool,
    /// How fast autoRotate turns.
    #[og::default(0.5)]
    #[og::unit(radps)]
    #[og::tunable]
    pub autoRotateSpeed: f32,
    /// Keep a sphere of `radius` clear of solid colliders between the entity's pivot and the camera eye: pulls in immediately and eases back over `recoverTime`.
    pub collide: bool,
    /// The sphere radius spring-arm collision keeps clear.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Roughly how long the camera takes to ease back out once the obstruction clears; 0 snaps.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub recoverTime: f32,
    /// Physics layers spring-arm collision considers; 0 considers every solid layer.
    pub collisionMask: u32,
    /// Optional entity (typically carrying og.VirtualCamera) whose og.Transform receives the solved eye pose so og.CameraBrain blends it; 0 writes og.Camera directly.
    pub vcam: Entity,
    /// Read input; false keeps only autoRotate and the fields' own values.
    #[og::default(true)]
    pub enabled: bool,
    /// Controller state: a left-button drag that started on the play surface is in progress.
    #[og::readonly]
    pub dragging: bool,
    /// Controller state: where the pointer was on the previous tick of a drag.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub pointer: Vector2,
    /// Controller state: smoothed pivot position in world space.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub eased: Vector3,
    /// Controller state: how far spring-arm collision currently pulls the eye towards the pivot.
    #[og::unit(m)]
    #[og::readonly]
    pub pull: f32,
    /// Controller state: initialized on the first tick so smoothing snaps cleanly instead of flying from the origin.
    #[og::readonly]
    pub primed: bool,
}
```

<sub>Module `camera` line 307</sub>
