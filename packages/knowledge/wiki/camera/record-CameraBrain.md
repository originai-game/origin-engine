<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-CameraBrain"></a>

### `og.CameraBrain` (resource)

Picks the live og.VirtualCamera every tick and blends og.Camera to it, as Cinemachine's brain: the solo shot if one is set, else the enabled one with the highest priority. A change of live camera blends from the previous camera (still moving) over the incoming one's blendTime by its blendEase; a change during a blend starts from the blended pose, so the view never jumps. The first live camera of a world cuts. With no live camera og.Camera is left where it is.

Registered with og.VirtualCamera. Its state fields are world state, so a replay or a restore mid-blend continues the same blend.

Token `og.CameraBrain`, registered under the schema name `og.CameraBrain`; its value type is `CameraBrain`.

#### Blending

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `enabled` | `boolean` | `true` | — | — | — | Drive og.Camera; false leaves it to the game (the vcams' state still updates). |
| `blendTime` | `number` | `1` | ≥ 0 | `s` | tunable | Seconds of a blend to a camera whose blendTime is below 0. |
| `blendEase` | `Ease` | `"power2.inOut"` | — | — | — | The curve of those blends. |

#### Solo

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `solo` | `Entity` | `0` | — | — | — | A shot that outranks every priority while it is set (a cutscene or a dialogue close-up): an entity with an og.VirtualCamera, live even when it is not enabled; 0 releases it and the brain blends back to the highest priority. Anything else is ignored. |
| `soloBlend` | `number` | `-1` | — | `s` | — | Seconds of the blend to the solo shot when it goes live (0 cuts); below 0 the solo camera's own blendTime and blendEase (then the brain's). |
| `soloEase` | `Ease` | `"power2.inOut"` | — | — | — | The curve of that blend when soloBlend is 0 or more. |

#### State

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `live` | `Entity` | `0` | — | — | read only | The live camera (0: none). |
| `from` | `Entity` | `0` | — | — | read only | The camera being blended from; 0 when the blend starts from a held pose (an interrupted blend). |
| `blend` | `number` | `1` | — | — | read only | How far the blend has come, 0 to 1 (1: settled on the live camera); the weight is the curve at this time. |
| `blendDuration` | `number` | `0` | — | `s` | read only | The current blend's length. |
| `blendCurve` | `Ease` | `"power1.out"` | — | — | read only | The current blend's curve. |
| `fromPosition` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | A held pose to blend from: its position, in world space (a floating-origin rebase shifts it). |
| `fromQuaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | read only | Its rotation. |
| `fromFov` | `number` | `0` | — | `deg` | read only | Its field of view. |
| `fromFocus` | `number` | `0` | — | `m` | read only | Its focus distance (0: none). |
| `fromFocusRange` | `number` | `0` | — | `m` | read only | Its focus range. |
| `fromLensProjection` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | read only | Held resolved projection: vertical focal factor and shift x/y, before zoom, at the last evaluated aspect. An interrupted blend holds its exact displayed projection. |
| `fromCocSources` | `readonly number[]` | `[]` | — | — | a list of at most 36 `f32` (`List.f32.36`): reads a frozen copy, writes a whole array, read only | Held outgoing CoC: at most four sources, nine numbers each in CameraCocDropped.source order. Survives shot removal and nested interruptions. |
| `fromPost` | `Vector2` | `{ x: 0, y: 0 }` | — | — | read only | Held outgoing shutter: x seconds, y artistic frame fraction. Survives interruption and restore. |
| `fromPostPhysical` | `boolean` | `false` | — | — | read only | The held post channels contain a physical source; false preserves the legacy artistic shutter path even across nested artistic interruptions. |
| `cocExcluded` | `number` | `0` | — | — | read only | Capacity-completed slots for this transition: bits 0–3 held sources, bit 4 incoming. A dropped source stays excluded until the transition ends; resets on the next shot change. |
| `cocDropCount` | `number` | `0` | — | — | read only | Number of CoC capacity drops; each is also a CameraCocDropped event. A drop completes the lowest-weight source immediately rather than fitting a curve. |
| `lastCocDrop` | `readonly number[]` | `[]` | — | — | a list of at most 9 `f32` (`List.f32.9`): reads a frozen copy, writes a whole array, read only | Latest dropped primitive in CameraCocDropped.source order; valid when cocDropCount is nonzero. Inspect through the probe or dump. |
| `lastCocDropFrame` | `number` | `0` | — | — | read only | Fixed simulation frame (tick) of lastCocDrop; valid when cocDropCount is nonzero. |
| `activations` | `number` | `0` | — | — | read only | How many times a virtual camera has been enabled (og.VirtualCamera.activated). |

#### Depth of field held

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `focusHeld` | `boolean` | `false` | — | — | read only | The brain is driving og.PostEffects' depth of field and holds what it found: heldDepthOfField, heldFocusDistance and heldFocusRange, handed back when no live camera has focus. |
| `heldDepthOfField` | `boolean` | `false` | — | — | read only | og.PostEffects.depthOfField as the brain found it. |
| `heldFocusDistance` | `number` | `0` | — | `m` | read only | og.PostEffects.dofFocusDistance as the brain found it. |
| `heldFocusRange` | `number` | `0` | — | `m` | read only | og.PostEffects.dofFocusRange as the brain found it. |

```rust
/// Picks the live og.VirtualCamera every tick and blends og.Camera to it, as Cinemachine's brain: the solo shot if one is set, else the enabled one with the highest priority. A change of live camera blends from the previous camera (still moving) over the incoming one's blendTime by its blendEase; a change during a blend starts from the blended pose, so the view never jumps. The first live camera of a world cuts. With no live camera og.Camera is left where it is.
/// Registered with og.VirtualCamera. Its state fields are world state, so a replay or a restore mid-blend continues the same blend.
#[og::resource]
pub struct CameraBrain {
    #[og::group("Blending")]
    /// Drive og.Camera; false leaves it to the game (the vcams' state still updates).
    #[og::default(true)]
    pub enabled: bool,
    /// Seconds of a blend to a camera whose blendTime is below 0.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub blendTime: f32,
    /// The curve of those blends.
    #[og::default(power2.inOut)]
    pub blendEase: Ease,
    #[og::group("Solo")]
    /// A shot that outranks every priority while it is set (a cutscene or a dialogue close-up): an entity with an og.VirtualCamera, live even when it is not enabled; 0 releases it and the brain blends back to the highest priority. Anything else is ignored.
    pub solo: Entity,
    /// Seconds of the blend to the solo shot when it goes live (0 cuts); below 0 the solo camera's own blendTime and blendEase (then the brain's).
    #[og::default(-1)]
    #[og::unit(s)]
    pub soloBlend: f32,
    /// The curve of that blend when soloBlend is 0 or more.
    #[og::default(power2.inOut)]
    pub soloEase: Ease,
    #[og::group("State")]
    /// The live camera (0: none).
    #[og::readonly]
    pub live: Entity,
    /// The camera being blended from; 0 when the blend starts from a held pose (an interrupted blend).
    #[og::readonly]
    pub from: Entity,
    /// How far the blend has come, 0 to 1 (1: settled on the live camera); the weight is the curve at this time.
    #[og::default(1)]
    #[og::readonly]
    pub blend: f32,
    /// The current blend's length.
    #[og::unit(s)]
    #[og::readonly]
    pub blendDuration: f32,
    /// The current blend's curve.
    #[og::readonly]
    pub blendCurve: Ease,
    /// A held pose to blend from: its position, in world space (a floating-origin rebase shifts it).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub fromPosition: Vector3,
    /// Its rotation.
    #[og::readonly]
    pub fromQuaternion: Quaternion,
    /// Its field of view.
    #[og::unit(deg)]
    #[og::readonly]
    pub fromFov: f32,
    /// Its focus distance (0: none).
    #[og::unit(m)]
    #[og::readonly]
    pub fromFocus: f32,
    /// Its focus range.
    #[og::unit(m)]
    #[og::readonly]
    pub fromFocusRange: f32,
    /// Held resolved projection: vertical focal factor and shift x/y, before zoom, at the last evaluated aspect. An interrupted blend holds its exact displayed projection.
    #[og::readonly]
    pub fromLensProjection: Vector3,
    /// Held outgoing CoC: at most four sources, nine numbers each in CameraCocDropped.source order. Survives shot removal and nested interruptions.
    #[og::readonly]
    pub fromCocSources: List<f32, 36>,
    /// Held outgoing shutter: x seconds, y artistic frame fraction. Survives interruption and restore.
    #[og::readonly]
    pub fromPost: Vector2,
    /// The held post channels contain a physical source; false preserves the legacy artistic shutter path even across nested artistic interruptions.
    #[og::readonly]
    pub fromPostPhysical: bool,
    /// Capacity-completed slots for this transition: bits 0–3 held sources, bit 4 incoming. A dropped source stays excluded until the transition ends; resets on the next shot change.
    #[og::readonly]
    pub cocExcluded: u32,
    /// Number of CoC capacity drops; each is also a CameraCocDropped event. A drop completes the lowest-weight source immediately rather than fitting a curve.
    #[og::readonly]
    pub cocDropCount: u32,
    /// Latest dropped primitive in CameraCocDropped.source order; valid when cocDropCount is nonzero. Inspect through the probe or dump.
    #[og::readonly]
    pub lastCocDrop: List<f32, 9>,
    /// Fixed simulation frame (tick) of lastCocDrop; valid when cocDropCount is nonzero.
    #[og::readonly]
    pub lastCocDropFrame: u32,
    /// How many times a virtual camera has been enabled (og.VirtualCamera.activated).
    #[og::readonly]
    pub activations: u32,
    #[og::group("Depth of field held")]
    /// The brain is driving og.PostEffects' depth of field and holds what it found: heldDepthOfField, heldFocusDistance and heldFocusRange, handed back when no live camera has focus.
    #[og::readonly]
    pub focusHeld: bool,
    /// og.PostEffects.depthOfField as the brain found it.
    #[og::readonly]
    pub heldDepthOfField: bool,
    /// og.PostEffects.dofFocusDistance as the brain found it.
    #[og::unit(m)]
    #[og::readonly]
    pub heldFocusDistance: f32,
    /// og.PostEffects.dofFocusRange as the brain found it.
    #[og::unit(m)]
    #[og::readonly]
    pub heldFocusRange: f32,
}
```

<sub>Module `camera` line 699</sub>
