<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-Camera"></a>

### `og.Camera` (resource)

The camera the frame is rendered from. Rendering reads it after the tick; it never feeds back into the simulation.

Also known as: main camera, view, PerspectiveCamera, Camera3D

Token `og.Camera`, registered under the schema name `og.Camera`; its value type is `Camera`.

#### Pose

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | Where the camera is. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | Its rotation; the camera looks down its local -Z. |

#### Projection

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `fov` | `number` | `50` | 1 … 179 | `deg` | tunable | The vertical field of view of the perspective projection. |
| `near` | `number` | `0.1` | ≥ 0.001 | `m` | — | The near clipping plane. |
| `far` | `number` | `2000` | ≥ 0.01 | `m` | — | The far clipping plane. |
| `zoom` | `number` | `1` | 0.01 … 100 | — | tunable | The zoom factor, as three.js Camera.zoom. |
| `orthographic` | `boolean` | `false` | — | — | — | Use an orthographic projection (the 2D profile) instead of a perspective one. |
| `height` | `number` | `10` | ≥ 0.01 | `m` | — | The visible world height of the orthographic projection. |

#### Physical lens

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lensMode` | `CameraLensMode` | `"artistic"` | — | — | — | Artistic keeps fov; physical derives perspective from focalLength and sensorSize. An incomplete lens falls back to fov. |
| `focalLength` | `number` | `0` | ≥ 0 | — | — | Physical focal length, in millimetres; zero leaves the lens incomplete. |
| `sensorSize` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | Sensor width and height, in millimetres; both must be positive. |
| `gateFit` | `CameraGateFit` | `"vertical"` | — | — | — | How the sensor fits the output aspect without stretching. |
| `aperture` | `number` | `0` | ≥ 0 | — | — | Physical f-number; zero disables physical depth of field. |
| `focusDistance` | `number` | `0` | ≥ 0 | `m` | — | Physical focus plane's axial distance from the camera, in metres. |
| `shutterSpeed` | `number` | `0` | ≥ 0 | `s` | — | Physical exposure duration in seconds, not its reciprocal; zero disables physical motion blur. |
| `iso` | `number` | `0` | ≥ 0 | — | — | Physical exposure sensitivity; zero leaves settings-derived exposure incomplete. |
| `exposureMode` | `CameraExposureMode` | `"artistic"` | — | — | — | Artistic exposure, settings-derived exposure, or explicit EV100; automatic exposure overrides manual physical exposure. |
| `ev100` | `number` | `0` | — | — | — | Explicit photographic EV100 in stops; zero is a valid exposure. |
| `lensShift` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | Shift in fractions of the fitted gate; positive x/y moves the viewed window right/up (the optical-axis subject left/down). Perspective only. |
| `lensBlending` | `boolean` | `false` | — | — | read only | Brain state: lensProjection overrides the projection during a mixed-mode or interrupted lens blend. |
| `lensProjection` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | read only | Brain state: resolved vertical focal factor and gate shift x/y, before zoom, at the blend's aspect. |
| `lensStatus` | `CameraLensStatus` | `"artistic"` | — | — | read only | Projection status after the camera system resolves its lens: artistic, physical, invalid or orthographic. |
| `cocSources` | `readonly number[]` | `[]` | — | — | a list of at most 36 `f32` (`List.f32.36`): reads a frozen copy, writes a whole array, read only | Brain-owned CoC: at most four oldest-first sources, nine numbers each in CameraCocDropped.source order. Empty leaves the direct camera in control; zero-weight entries are inactive. |
| `postBlending` | `boolean` | `false` | — | — | read only | Brain-owned: postShutter resolves an active crossfade, including interrupted physical/artistic blends. |
| `postShutter` | `Vector2` | `{ x: 0, y: 0 }` | — | — | read only | Resolved shutter coefficients: x seconds / motion-vector interval + y artistic frame fraction. Read only while postBlending. |

#### Output

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `background` | `Color` | `{ r: 0.00699, g: 0.00803, b: 0.01096 }` | — | — | — | The clear colour, as three.js Scene.background. The default is the brand ink #14161b in linear RGB. |
| `backgroundTexture` | `Texture` | `0` | — | — | — | Texture behind the scene in background's place, fitted by backgroundFit (a video plate, og.VideoPlayer.texture, or `layer under`). Unexposed and untonemapped (auto exposure ignores it), while colour grading, post effects and Stylise apply. 0: none. |
| `backgroundFit` | `BackgroundFit` | `"cover"` | — | — | — | How backgroundTexture fits the viewport: `cover` crops to fill (default); `contain` fits whole with Camera.background bars. |
| `exposure` | `number` | `1` | 0 … 16 | — | tunable | Exposure before tone mapping, as three.js toneMappingExposure. |

#### Shake

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `trauma` | `number` | `0` | 0 … 1 | — | tunable | Screen shake, 0 to 1, added by og.camera.shake and decayed by traumaDecay every tick (unscaled, so a hit stop still shakes). The offset and roll grow with trauma squared and follow smooth noise of the tick: visual only, a replay shakes the same. |
| `traumaDecay` | `number` | `1.5` | ≥ 0 | `perSecond` | tunable | How much trauma drains per second. |
| `shakeOffset` | `number` | `0.04` | ≥ 0 | — | tunable | The largest offset at trauma 1, as a fraction of the view height. |
| `shakeRoll` | `number` | `2` | ≥ 0 | `deg` | tunable | The largest roll at trauma 1. |
| `shakeFrequency` | `number` | `15` | ≥ 0 | `hz` | — | How fast the shake moves. |

#### Punch and kick

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `punch` | `number` | `0` | -0.9 … 4 | — | — | A zoom punch in progress (og.camera.punch): the view is narrowed by this fraction, decaying by punchDecay. Visual only. |
| `punchDecay` | `number` | `8` | ≥ 0 | `perSecond` | tunable | How fast a punch springs back (exponential, per second). |
| `kick` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | A kick in progress (og.camera.kick): the view is offset by this, decaying by kickDecay. Visual only. |
| `kickDecay` | `number` | `12` | ≥ 0 | `perSecond` | tunable | How fast a kick returns (exponential, per second). |

#### Zones

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `zoneActive` | `boolean` | `false` | — | — | — | The followed entity is in an og.CameraZone: the view keeps inside zoneMin to zoneMax. Written by the og.camera system. |
| `zoneMin` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `world` | The zone the view keeps inside: its bottom-left corner. |
| `zoneMax` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `world` | Its top-right corner. |
| `zoneFromActive` | `boolean` | `false` | — | — | — | A room transition is in progress from the zone zoneFromMin to zoneFromMax: the view scrolls from where that zone kept it to where the new one does. |
| `zoneFromMin` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `world` | The zone being left: its bottom-left corner. |
| `zoneFromMax` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `world` | Its top-right corner. |
| `zoneScroll` | `number` | `1` | 0 … 1 | — | — | How far the transition has come, 0 to 1 (eased; 1 is settled). |
| `zoneScrollTime` | `number` | `0` | ≥ 0 | `s` | — | How long the transition takes: the entered zone's scrollTime. |

#### Layers

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `layers` | `number` | `1` | — | — | — | Three.js layers, as Camera.layers.mask: the frame draws the meshes, models, world sprites, particle systems, lines and points whose layers share a bit with it. 1 (layer 0) by default, as every object's. |

```rust
/// The camera the frame is rendered from. Rendering reads it after the tick; it never feeds back into the simulation.
#[og::aliases("main camera, view, PerspectiveCamera, Camera3D")]
#[og::resource]
pub struct Camera {
    #[og::group("Pose")]
    /// Where the camera is.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub position: Vector3,
    /// Its rotation; the camera looks down its local -Z.
    pub quaternion: Quaternion,
    #[og::group("Projection")]
    /// The vertical field of view of the perspective projection.
    #[og::default(50)]
    #[og::min(1)]
    #[og::max(179)]
    #[og::unit(deg)]
    #[og::tunable]
    pub fov: f32,
    /// The near clipping plane.
    #[og::default(0.1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub near: f32,
    /// The far clipping plane.
    #[og::default(2000)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub far: f32,
    /// The zoom factor, as three.js Camera.zoom.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(100)]
    #[og::tunable]
    pub zoom: f32,
    /// Use an orthographic projection (the 2D profile) instead of a perspective one.
    pub orthographic: bool,
    /// The visible world height of the orthographic projection.
    #[og::default(10)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub height: f32,
    #[og::group("Physical lens")]
    /// Artistic keeps fov; physical derives perspective from focalLength and sensorSize. An incomplete lens falls back to fov.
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
    /// Physical focus plane's axial distance from the camera, in metres.
    #[og::min(0)]
    #[og::unit(m)]
    pub focusDistance: f32,
    /// Physical exposure duration in seconds, not its reciprocal; zero disables physical motion blur.
    #[og::min(0)]
    #[og::unit(s)]
    pub shutterSpeed: f32,
    /// Physical exposure sensitivity; zero leaves settings-derived exposure incomplete.
    #[og::min(0)]
    pub iso: f32,
    /// Artistic exposure, settings-derived exposure, or explicit EV100; automatic exposure overrides manual physical exposure.
    pub exposureMode: CameraExposureMode,
    /// Explicit photographic EV100 in stops; zero is a valid exposure.
    pub ev100: f32,
    /// Shift in fractions of the fitted gate; positive x/y moves the viewed window right/up (the optical-axis subject left/down). Perspective only.
    pub lensShift: Vector2,
    /// Brain state: lensProjection overrides the projection during a mixed-mode or interrupted lens blend.
    #[og::readonly]
    pub lensBlending: bool,
    /// Brain state: resolved vertical focal factor and gate shift x/y, before zoom, at the blend's aspect.
    #[og::readonly]
    pub lensProjection: Vector3,
    /// Projection status after the camera system resolves its lens: artistic, physical, invalid or orthographic.
    #[og::readonly]
    pub lensStatus: CameraLensStatus,
    /// Brain-owned CoC: at most four oldest-first sources, nine numbers each in CameraCocDropped.source order. Empty leaves the direct camera in control; zero-weight entries are inactive.
    #[og::readonly]
    pub cocSources: List<f32, 36>,
    /// Brain-owned: postShutter resolves an active crossfade, including interrupted physical/artistic blends.
    #[og::readonly]
    pub postBlending: bool,
    /// Resolved shutter coefficients: x seconds / motion-vector interval + y artistic frame fraction. Read only while postBlending.
    #[og::readonly]
    pub postShutter: Vector2,
    #[og::group("Output")]
    /// The clear colour, as three.js Scene.background. The default is the brand ink #14161b in linear RGB.
    #[og::default(0.00699, 0.00803, 0.01096)]
    pub background: Color,
    /// Texture behind the scene in background's place, fitted by backgroundFit (a video plate, og.VideoPlayer.texture, or `layer under`). Unexposed and untonemapped (auto exposure ignores it), while colour grading, post effects and Stylise apply. 0: none.
    pub backgroundTexture: Texture,
    /// How backgroundTexture fits the viewport: `cover` crops to fill (default); `contain` fits whole with Camera.background bars.
    pub backgroundFit: BackgroundFit,
    /// Exposure before tone mapping, as three.js toneMappingExposure.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub exposure: f32,
    #[og::group("Shake")]
    /// Screen shake, 0 to 1, added by og.camera.shake and decayed by traumaDecay every tick (unscaled, so a hit stop still shakes). The offset and roll grow with trauma squared and follow smooth noise of the tick: visual only, a replay shakes the same.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub trauma: f32,
    /// How much trauma drains per second.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub traumaDecay: f32,
    /// The largest offset at trauma 1, as a fraction of the view height.
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::tunable]
    pub shakeOffset: f32,
    /// The largest roll at trauma 1.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(deg)]
    #[og::tunable]
    pub shakeRoll: f32,
    /// How fast the shake moves.
    #[og::default(15)]
    #[og::min(0)]
    #[og::unit(hz)]
    pub shakeFrequency: f32,
    #[og::group("Punch and kick")]
    /// A zoom punch in progress (og.camera.punch): the view is narrowed by this fraction, decaying by punchDecay. Visual only.
    #[og::min(-0.9)]
    #[og::max(4)]
    pub punch: f32,
    /// How fast a punch springs back (exponential, per second).
    #[og::default(8)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub punchDecay: f32,
    /// A kick in progress (og.camera.kick): the view is offset by this, decaying by kickDecay. Visual only.
    #[og::unit(m)]
    pub kick: Vector3,
    /// How fast a kick returns (exponential, per second).
    #[og::default(12)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub kickDecay: f32,
    #[og::group("Zones")]
    /// The followed entity is in an og.CameraZone: the view keeps inside zoneMin to zoneMax. Written by the og.camera system.
    pub zoneActive: bool,
    /// The zone the view keeps inside: its bottom-left corner.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub zoneMin: Vector2,
    /// Its top-right corner.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub zoneMax: Vector2,
    /// A room transition is in progress from the zone zoneFromMin to zoneFromMax: the view scrolls from where that zone kept it to where the new one does.
    pub zoneFromActive: bool,
    /// The zone being left: its bottom-left corner.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub zoneFromMin: Vector2,
    /// Its top-right corner.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub zoneFromMax: Vector2,
    /// How far the transition has come, 0 to 1 (eased; 1 is settled).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub zoneScroll: f32,
    /// How long the transition takes: the entered zone's scrollTime.
    #[og::min(0)]
    #[og::unit(s)]
    pub zoneScrollTime: f32,
    #[og::group("Layers")]
    /// Three.js layers, as Camera.layers.mask: the frame draws the meshes, models, world sprites, particle systems, lines and points whose layers share a bit with it. 1 (layer 0) by default, as every object's.
    #[og::default(1)]
    pub layers: u32,
}
```

<sub>Module `camera` line 17</sub>

<a id="member-Camera-lookAt"></a>

#### `Camera.lookAt`

Rotate the camera to look at a point, as three.js Camera.lookAt.

```ts
Camera.lookAt(target: Vector3): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `target` | `Vector3` | no | The point to look at. |

**Returns** `void`.

Binding symbol `og_camera_look_at` · publish builds: kept

```rust
/// Rotate the camera to look at a point, as three.js Camera.lookAt.
pub fn lookAt(
    /// The point to look at.
    target: Vector3,
) {
}
```

<sub>Module `camera` line 206</sub>

<a id="member-Camera-worldToScreen"></a>

#### `Camera.worldToScreen`

Where a world point lands on the play surface.

Also known as: world to screen, project to screen, screen position, Unity WorldToScreenPoint, Godot unproject_position, three.js Vector3.project

```ts
Camera.worldToScreen(point: Vector3): Vector2 | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `point` | `Vector3` | no | A world point. |

**Returns** `Vector2 | null`: CSS pixels, or null behind the camera.

Binding symbol `og_camera_world_to_screen` · publish builds: kept

```rust
/// Where a world point lands on the play surface.
#[og::aliases(
    "world to screen, project to screen, screen position, Unity WorldToScreenPoint, Godot unproject_position, three.js Vector3.project"
)]
#[og::returns("CSS pixels, or null behind the camera.")]
pub fn worldToScreen(
    /// A world point.
    point: Vector3,
) -> Option<Vector2> {
}
```

<sub>Module `camera` line 212</sub>

<a id="member-Camera-screenToRay"></a>

#### `Camera.screenToRay`

The ray through a point of the play surface, for picking.

```ts
Camera.screenToRay(x: number, y: number): Ray
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | Horizontal position in CSS pixels. |
| `y` | `number` | no | Vertical position in CSS pixels. |

**Returns** `Ray`.

Binding symbol `og_camera_screen_to_ray` · publish builds: kept

```rust
/// The ray through a point of the play surface, for picking.
pub fn screenToRay(
    /// Horizontal position in CSS pixels.
    x: f32,
    /// Vertical position in CSS pixels.
    y: f32,
) -> Ray {
}
```

<sub>Module `camera` line 222</sub>
