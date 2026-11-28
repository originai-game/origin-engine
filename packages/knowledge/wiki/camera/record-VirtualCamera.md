<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-VirtualCamera"></a>

### `og.VirtualCamera` (component)

A shot og.Camera can take, as Cinemachine's virtual cameras: a position, what it looks at, a field of view, roll and focus. og.CameraBrain makes the enabled one with the highest priority live and blends og.Camera to it over the incoming shot's blendTime by its blendEase.

Registered when a game first names it (with og.CameraBrain and og.CameraCut), so a world without one keeps its hash. Its pose is tick state, drawing on no randomness; it changes only og.Camera and, with focus, og.PostEffects' depth of field. While a timeline's camera track plays, the timeline drives og.Camera; the brain waits.

Token `og.VirtualCamera`, registered under the schema name `og.VirtualCamera`; its value type is `VirtualCamera`.

#### Pick

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `priority` | `number` | `0` | — | — | tunable | Of the enabled virtual cameras the highest priority is live; of equal ones, the one enabled last (`activated`), then the first in query order. |
| `enabled` | `boolean` | `true` | — | — | — | Takes part in the brain's pick. Disabling the live camera blends to the next one. |

#### Position

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `follow` | `Entity` | `0` | — | — | — | The entity it follows: it sits at followOffset from it, easing by smoothTime. 0: it sits at its own entity's og.Transform position. |
| `followOffset` | `Vector3` | `{ x: 0, y: 2, z: 6 }` | — | `m` | tunable | Where it sits relative to the followed entity, in world axes; with followRotation, x to that entity's right, y up and z behind it. |
| `followRotation` | `boolean` | `false` | — | — | — | Turn followOffset with the followed entity's rotation, so it stays behind it: an entity faces its local +Z, and the offset's z counts backwards from there. |
| `smoothTime` | `number` | `0.25` | ≥ 0 | `s` | tunable | Roughly how long it takes to catch up with the followed entity; 0 snaps every tick. It snaps when it is enabled. |

#### Aim

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lookAt` | `Entity` | `0` | — | — | — | The entity it looks at, at lookOffset from its position. 0: it keeps its own entity's og.Transform rotation. |
| `lookOffset` | `Vector3` | `{ x: 0, y: 1, z: 0 }` | — | `m` | tunable | The point it looks at, relative to the lookAt entity's position (and the point collision keeps clear from). |

#### Lens

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `fov` | `number` | `50` | 1 … 179 | `deg` | tunable | The vertical field of view it gives og.Camera. |
| `roll` | `number` | `0` | — | `deg` | tunable | A turn about the view direction, applied after the look (a Dutch angle). |
| `focus` | `number` | `0` | ≥ 0 | `m` | tunable | Depth of field: the focus distance it gives og.PostEffects (depthOfField on), handed back when no live camera has one. 0 leaves og.PostEffects alone. |
| `focusRange` | `number` | `1` | ≥ 0 | `m` | tunable | Depth of field: the range around the focus distance that stays sharp. |

#### Physical lens

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lensMode` | `CameraLensMode` | `"artistic"` | — | — | — | Artistic keeps fov; physical derives perspective from focalLength and sensorSize. |
| `focalLength` | `number` | `0` | ≥ 0 | — | — | Physical focal length, in millimetres; zero leaves the lens incomplete. |
| `sensorSize` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | Sensor width and height, in millimetres; both must be positive. |
| `gateFit` | `CameraGateFit` | `"vertical"` | — | — | — | How the sensor fits the output aspect without stretching. |
| `aperture` | `number` | `0` | ≥ 0 | — | — | Physical f-number; zero disables physical depth of field. |
| `focusDistance` | `number` | `0` | ≥ 0 | `m` | — | Physical focus plane's axial distance, in metres. |
| `shutterSpeed` | `number` | `0` | ≥ 0 | `s` | — | Physical exposure duration in seconds, not its reciprocal. |
| `iso` | `number` | `0` | ≥ 0 | — | — | Physical exposure sensitivity; zero leaves settings-derived exposure incomplete. |
| `exposureMode` | `CameraExposureMode` | `"artistic"` | — | — | — | Select artistic, settings-derived or explicit EV100 exposure. |
| `ev100` | `number` | `0` | — | — | — | Explicit photographic EV100 in stops; zero is a valid exposure. |
| `lensShift` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | Shift in fractions of the fitted gate; positive x/y moves the viewed window right/up. |

#### Blend

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `blendTime` | `number` | `-1` | — | `s` | — | Seconds the brain takes to blend to it when it goes live (0 cuts); below 0 uses og.CameraBrain's blendTime and blendEase. |
| `blendEase` | `Ease` | `"power2.inOut"` | — | — | — | The curve of the blend to it: position lerped, rotation slerped, fov, roll and focus lerped by the curve's value at the blend's time. |

#### Collision

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `collide` | `boolean` | `false` | — | — | — | Keep a sphere of `radius` clear of colliders between the look point and where it sits: it pulls in towards the look point at once and eases back out over recoverTime. Against the colliders as the tick started (og.physics' query view): it never moves a body. |
| `radius` | `number` | `0.2` | ≥ 0 | `m` | — | The sphere collision keeps clear. |
| `recoverTime` | `number` | `0.4` | ≥ 0 | `s` | tunable | Roughly how long it takes to ease back out once the way is clear; 0 snaps. |
| `collisionMask` | `number` | `0` | — | — | — | The physics layers collision considers (a collider counts when its layers meet these); 0 every layer. |

#### Controller state

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `eased` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | Controller state: the followed point after smoothing, before collision, in world space (a floating-origin rebase shifts it). |
| `pull` | `number` | `0` | — | `m` | read only | Controller state: how far collision has pulled it in towards the look point. |
| `activated` | `number` | `0` | — | — | read only | Controller state: og.CameraBrain.activations when it was last enabled (the later wins a priority tie). |
| `primed` | `boolean` | `false` | — | — | read only | Controller state: it was evaluated last tick (enabled, live or blended from); one that was not snaps to its goal and, if enabled, takes the next activation. |

```rust
/// A shot og.Camera can take, as Cinemachine's virtual cameras: a position, what it looks at, a field of view, roll and focus. og.CameraBrain makes the enabled one with the highest priority live and blends og.Camera to it over the incoming shot's blendTime by its blendEase.
/// Registered when a game first names it (with og.CameraBrain and og.CameraCut), so a world without one keeps its hash. Its pose is tick state, drawing on no randomness; it changes only og.Camera and, with focus, og.PostEffects' depth of field. While a timeline's camera track plays, the timeline drives og.Camera; the brain waits.
#[og::component]
pub struct VirtualCamera {
    #[og::group("Pick")]
    /// Of the enabled virtual cameras the highest priority is live; of equal ones, the one enabled last (`activated`), then the first in query order.
    #[og::tunable]
    pub priority: i32,
    /// Takes part in the brain's pick. Disabling the live camera blends to the next one.
    #[og::default(true)]
    pub enabled: bool,
    #[og::group("Position")]
    /// The entity it follows: it sits at followOffset from it, easing by smoothTime. 0: it sits at its own entity's og.Transform position.
    pub follow: Entity,
    /// Where it sits relative to the followed entity, in world axes; with followRotation, x to that entity's right, y up and z behind it.
    #[og::default(0, 2, 6)]
    #[og::unit(m)]
    #[og::tunable]
    pub followOffset: Vector3,
    /// Turn followOffset with the followed entity's rotation, so it stays behind it: an entity faces its local +Z, and the offset's z counts backwards from there.
    pub followRotation: bool,
    /// Roughly how long it takes to catch up with the followed entity; 0 snaps every tick. It snaps when it is enabled.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub smoothTime: f32,
    #[og::group("Aim")]
    /// The entity it looks at, at lookOffset from its position. 0: it keeps its own entity's og.Transform rotation.
    pub lookAt: Entity,
    /// The point it looks at, relative to the lookAt entity's position (and the point collision keeps clear from).
    #[og::default(0, 1, 0)]
    #[og::unit(m)]
    #[og::tunable]
    pub lookOffset: Vector3,
    #[og::group("Lens")]
    /// The vertical field of view it gives og.Camera.
    #[og::default(50)]
    #[og::min(1)]
    #[og::max(179)]
    #[og::unit(deg)]
    #[og::tunable]
    pub fov: f32,
    /// A turn about the view direction, applied after the look (a Dutch angle).
    #[og::unit(deg)]
    #[og::tunable]
    pub roll: f32,
    /// Depth of field: the focus distance it gives og.PostEffects (depthOfField on), handed back when no live camera has one. 0 leaves og.PostEffects alone.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub focus: f32,
    /// Depth of field: the range around the focus distance that stays sharp.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub focusRange: f32,
    #[og::group("Physical lens")]
    /// Artistic keeps fov; physical derives perspective from focalLength and sensorSize.
    pub lensMode: CameraLensMode,
    /// Physical focal length, in millimetres; zero leaves the lens incomplete.
    #[og::min(0)]
    pub focalLength: f32,
    /// Sensor width and height, in millimetres; both must be positive.
    pub sensorSize: Vector2,
    /// How the sensor fits the output aspect without stretching.
    pub gateFit: CameraGateFit,
    /// Physical f-number; zero disables physical depth of field.
    #[og::min(0)]
    pub aperture: f32,
    /// Physical focus plane's axial distance, in metres.
    #[og::min(0)]
    #[og::unit(m)]
    pub focusDistance: f32,
    /// Physical exposure duration in seconds, not its reciprocal.
    #[og::min(0)]
    #[og::unit(s)]
    pub shutterSpeed: f32,
    /// Physical exposure sensitivity; zero leaves settings-derived exposure incomplete.
    #[og::min(0)]
    pub iso: f32,
    /// Select artistic, settings-derived or explicit EV100 exposure.
    pub exposureMode: CameraExposureMode,
    /// Explicit photographic EV100 in stops; zero is a valid exposure.
    pub ev100: f32,
    /// Shift in fractions of the fitted gate; positive x/y moves the viewed window right/up.
    pub lensShift: Vector2,
    #[og::group("Blend")]
    /// Seconds the brain takes to blend to it when it goes live (0 cuts); below 0 uses og.CameraBrain's blendTime and blendEase.
    #[og::default(-1)]
    #[og::unit(s)]
    pub blendTime: f32,
    /// The curve of the blend to it: position lerped, rotation slerped, fov, roll and focus lerped by the curve's value at the blend's time.
    #[og::default(power2.inOut)]
    pub blendEase: Ease,
    #[og::group("Collision")]
    /// Keep a sphere of `radius` clear of colliders between the look point and where it sits: it pulls in towards the look point at once and eases back out over recoverTime. Against the colliders as the tick started (og.physics' query view): it never moves a body.
    pub collide: bool,
    /// The sphere collision keeps clear.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Roughly how long it takes to ease back out once the way is clear; 0 snaps.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub recoverTime: f32,
    /// The physics layers collision considers (a collider counts when its layers meet these); 0 every layer.
    pub collisionMask: u32,
    #[og::group("Controller state")]
    /// Controller state: the followed point after smoothing, before collision, in world space (a floating-origin rebase shifts it).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub eased: Vector3,
    /// Controller state: how far collision has pulled it in towards the look point.
    #[og::unit(m)]
    #[og::readonly]
    pub pull: f32,
    /// Controller state: og.CameraBrain.activations when it was last enabled (the later wins a priority tie).
    #[og::readonly]
    pub activated: u32,
    /// Controller state: it was evaluated last tick (enabled, live or blended from); one that was not snaps to its goal and, if enabled, takes the next activation.
    #[og::readonly]
    pub primed: bool,
}
```

<sub>Module `camera` line 555</sub>
