<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-OrbitCamera"></a>

### `og.OrbitCamera` (component)

Orbits og.Camera around the entity carrying it, as three.js OrbitControls: a left-button drag on the play surface turns it, the wheel zooms, autoRotate turns it on its own.

Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.

The camera sits `distance` from the orbited point (the entity's position plus `target`) in the direction given by `azimuth` about +Y and `polar` from +Y, and looks at the point. Every angle is computed with deterministic arithmetic, so a replay moves the camera identically on every host.

Token `og.OrbitCamera`, registered under the schema name `og.OrbitCamera`; its value type is `OrbitCamera`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `none` | The orbited point, relative to the entity's position. |
| `distance` | `number` | `10` | ≥ 0.01 | `m` | tunable | How far the camera is from the orbited point, as three.js OrbitControls' distance. |
| `minDistance` | `number` | `1` | ≥ 0.01 | `m` | — | The closest the wheel zooms in, as three.js OrbitControls.minDistance. |
| `maxDistance` | `number` | `100` | ≥ 0.01 | `m` | — | The farthest the wheel zooms out, as three.js OrbitControls.maxDistance. |
| `azimuth` | `number` | `0` | — | `rad` | tunable | The heading of the camera from the orbited point: about +Y from +Z towards +X, so 0 puts the camera on the +Z side of the point and half pi on its +X side. |
| `polar` | `number` | `1.1` | 0 … 3.1416 | `rad` | tunable | The angle from +Y: near 0 looks straight down, half pi is level with the point. |
| `minPolarAngle` | `number` | `0.05` | 0 … 3.1416 | `rad` | — | The smallest polar angle a drag reaches, as three.js OrbitControls.minPolarAngle. |
| `maxPolarAngle` | `number` | `3.0916` | 0 … 3.1416 | `rad` | — | The largest polar angle a drag reaches, as three.js OrbitControls.maxPolarAngle. |
| `rotateSpeed` | `number` | `1` | ≥ 0 | — | tunable | Drag sensitivity, as three.js OrbitControls.rotateSpeed: at 1, dragging the play surface's height turns a full circle. |
| `zoomSpeed` | `number` | `1` | ≥ 0 | — | tunable | Wheel sensitivity, as three.js OrbitControls.zoomSpeed: at 1, 100 CSS pixels of wheel change the distance by a tenth. |
| `autoRotate` | `boolean` | `false` | — | — | — | Turn about the point on its own while not dragged, as three.js OrbitControls.autoRotate. |
| `autoRotateSpeed` | `number` | `0.5` | — | `radps` | tunable | How fast autoRotate turns. |
| `enabled` | `boolean` | `true` | — | — | — | Read the pointer and the wheel; false keeps only autoRotate and the fields' own values. |
| `dragging` | `boolean` | `false` | — | — | read only | Controller state: a left-button drag that started on the play surface is in progress. |
| `pointer` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Controller state: where the pointer was on the previous tick of a drag. |

```rust
/// Orbits og.Camera around the entity carrying it, as three.js OrbitControls: a left-button drag on the play surface turns it, the wheel zooms, autoRotate turns it on its own.
/// Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.
/// The camera sits `distance` from the orbited point (the entity's position plus `target`) in the direction given by `azimuth` about +Y and `polar` from +Y, and looks at the point. Every angle is computed with deterministic arithmetic, so a replay moves the camera identically on every host.
#[og::component]
pub struct OrbitCamera {
    /// The orbited point, relative to the entity's position.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub target: Vector3,
    /// How far the camera is from the orbited point, as three.js OrbitControls' distance.
    #[og::default(10)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The closest the wheel zooms in, as three.js OrbitControls.minDistance.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub minDistance: f32,
    /// The farthest the wheel zooms out, as three.js OrbitControls.maxDistance.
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
    /// The smallest polar angle a drag reaches, as three.js OrbitControls.minPolarAngle.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    pub minPolarAngle: f32,
    /// The largest polar angle a drag reaches, as three.js OrbitControls.maxPolarAngle.
    #[og::default(3.0916)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    pub maxPolarAngle: f32,
    /// Drag sensitivity, as three.js OrbitControls.rotateSpeed: at 1, dragging the play surface's height turns a full circle.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub rotateSpeed: f32,
    /// Wheel sensitivity, as three.js OrbitControls.zoomSpeed: at 1, 100 CSS pixels of wheel change the distance by a tenth.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub zoomSpeed: f32,
    /// Turn about the point on its own while not dragged, as three.js OrbitControls.autoRotate.
    pub autoRotate: bool,
    /// How fast autoRotate turns.
    #[og::default(0.5)]
    #[og::unit(radps)]
    #[og::tunable]
    pub autoRotateSpeed: f32,
    /// Read the pointer and the wheel; false keeps only autoRotate and the fields' own values.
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
}
```

<sub>Module `camera` line 307</sub>
