<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-PanCamera"></a>

### `og.PanCamera` (component)

Tactical / strategy / map camera that pans and zooms over a 2D xy plane (orthographic) or 3D xz ground plane (perspective): reads `panAction` (two-axis), `zoomAction` (one-axis, else wheel) and optional pointer drag (`dragButton`), clamps within `boundsMin`..`boundsMax` and eases by `smoothTime`. Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.

Also known as: pan camera, RTS camera, strategy camera, tower defense camera, tactical camera, map camera

Token `og.PanCamera`, registered under the schema name `og.PanCamera`; its value type is `PanCamera`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `panAction` | `string` | `""` | — | — | `str(32)`: at most 32 bytes of UTF-8 | Two-axis input action panning across the play plane (x right, y forward/up). |
| `zoomAction` | `string` | `""` | — | — | `str(32)`: at most 32 bytes of UTF-8 | One-axis input action zooming in/out (positive zooms out in perspective, zooms in or out consistently with wheel); empty reads the mouse wheel. |
| `dragButton` | `string` | `""` | — | — | `str(16)`: at most 16 bytes of UTF-8 | Optional mouse button (`"middle"`, `"right"` or `"left"`) that drags the view while held; empty disables pointer drag. |
| `panSpeed` | `number` | `12` | ≥ 0 | `mps` | tunable | World units per second at full `panAction`. |
| `zoomSpeed` | `number` | `1` | ≥ 0 | — | tunable | Zoom sensitivity for `zoomAction` and the mouse wheel. |
| `smoothTime` | `number` | `0.12` | ≥ 0 | `s` | tunable | Roughly how long panning and zooming take to settle; 0 snaps every tick. |
| `distance` | `number` | `18` | ≥ 0.1 | `m` | tunable | Perspective distance from the ground target along the view ray. |
| `minDistance` | `number` | `6` | ≥ 0.1 | `m` | — | Closest perspective distance. |
| `maxDistance` | `number` | `60` | ≥ 0.1 | `m` | — | Farthest perspective distance. |
| `pitch` | `number` | `0.95` | 0.1 … 1.55 | `rad` | tunable | Perspective pitch above the horizontal xz plane (rad). |
| `yaw` | `number` | `0` | — | `rad` | tunable | Perspective yaw about +Y (rad). |
| `minZoom` | `number` | `0.4` | ≥ 0.05 | — | tunable | Minimum orthographic zoom (og.Camera.zoom). |
| `maxZoom` | `number` | `3` | ≥ 0.05 | — | tunable | Maximum orthographic zoom (og.Camera.zoom). |
| `clamp` | `boolean` | `false` | — | — | — | Keep the focus target inside boundsMin..boundsMax (xy in orthographic, xz in perspective). |
| `boundsMin` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `world` | Lower corner of the focus bounds. |
| `boundsMax` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `world` | Upper corner of the focus bounds. |
| `vcam` | `Entity` | `0` | — | — | — | Optional entity (typically carrying og.VirtualCamera) whose og.Transform receives the solved eye pose so og.CameraBrain blends it; 0 writes og.Camera directly. |
| `enabled` | `boolean` | `true` | — | — | — | Read pan/zoom input while true. |
| `target` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | Controller state: target focus position in world space (initialized from the entity's Transform.position). |
| `eased` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | Controller state: smoothed focus position in world space. |
| `goalZoom` | `number` | `1` | — | — | read only | Controller state: goal orthographic zoom. |
| `goalDistance` | `number` | `18` | — | — | read only | Controller state: goal perspective distance. |
| `dragging` | `boolean` | `false` | — | — | read only | Controller state: a drag on `dragButton` is in progress. |
| `pointer` | `Vector2` | `{ x: 0, y: 0 }` | — | `cssPx` | read only, worldspace `none` | Controller state: previous pointer CSS px during a drag. |
| `primed` | `boolean` | `false` | — | — | read only | Controller state: initialized on the first tick. |

```rust
/// Tactical / strategy / map camera that pans and zooms over a 2D xy plane (orthographic) or 3D xz ground plane (perspective): reads `panAction` (two-axis), `zoomAction` (one-axis, else wheel) and optional pointer drag (`dragButton`), clamps within `boundsMin`..`boundsMax` and eases by `smoothTime`. Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.
#[og::aliases("pan camera, RTS camera, strategy camera, tower defense camera, tactical camera, map camera")]
#[og::component]
pub struct PanCamera {
    /// Two-axis input action panning across the play plane (x right, y forward/up).
    pub panAction: str<32>,
    /// One-axis input action zooming in/out (positive zooms out in perspective, zooms in or out consistently with wheel); empty reads the mouse wheel.
    pub zoomAction: str<32>,
    /// Optional mouse button (`"middle"`, `"right"` or `"left"`) that drags the view while held; empty disables pointer drag.
    pub dragButton: str<16>,
    /// World units per second at full `panAction`.
    #[og::default(12)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub panSpeed: f32,
    /// Zoom sensitivity for `zoomAction` and the mouse wheel.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub zoomSpeed: f32,
    /// Roughly how long panning and zooming take to settle; 0 snaps every tick.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub smoothTime: f32,
    /// Perspective distance from the ground target along the view ray.
    #[og::default(18)]
    #[og::min(0.1)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// Closest perspective distance.
    #[og::default(6)]
    #[og::min(0.1)]
    #[og::unit(m)]
    pub minDistance: f32,
    /// Farthest perspective distance.
    #[og::default(60)]
    #[og::min(0.1)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// Perspective pitch above the horizontal xz plane (rad).
    #[og::default(0.95)]
    #[og::min(0.1)]
    #[og::max(1.55)]
    #[og::unit(rad)]
    #[og::tunable]
    pub pitch: f32,
    /// Perspective yaw about +Y (rad).
    #[og::unit(rad)]
    #[og::tunable]
    pub yaw: f32,
    /// Minimum orthographic zoom (og.Camera.zoom).
    #[og::default(0.4)]
    #[og::min(0.05)]
    #[og::tunable]
    pub minZoom: f32,
    /// Maximum orthographic zoom (og.Camera.zoom).
    #[og::default(3)]
    #[og::min(0.05)]
    #[og::tunable]
    pub maxZoom: f32,
    /// Keep the focus target inside boundsMin..boundsMax (xy in orthographic, xz in perspective).
    pub clamp: bool,
    /// Lower corner of the focus bounds.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub boundsMin: Vector2,
    /// Upper corner of the focus bounds.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub boundsMax: Vector2,
    /// Optional entity (typically carrying og.VirtualCamera) whose og.Transform receives the solved eye pose so og.CameraBrain blends it; 0 writes og.Camera directly.
    pub vcam: Entity,
    /// Read pan/zoom input while true.
    #[og::default(true)]
    pub enabled: bool,
    /// Controller state: target focus position in world space (initialized from the entity's Transform.position).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub target: Vector3,
    /// Controller state: smoothed focus position in world space.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub eased: Vector3,
    /// Controller state: goal orthographic zoom.
    #[og::default(1)]
    #[og::readonly]
    pub goalZoom: f32,
    /// Controller state: goal perspective distance.
    #[og::default(18)]
    #[og::readonly]
    pub goalDistance: f32,
    /// Controller state: a drag on `dragButton` is in progress.
    #[og::readonly]
    pub dragging: bool,
    /// Controller state: previous pointer CSS px during a drag.
    #[og::unit(cssPx)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub pointer: Vector2,
    /// Controller state: initialized on the first tick.
    #[og::readonly]
    pub primed: bool,
}
```

<sub>Module `camera` line 599</sub>
