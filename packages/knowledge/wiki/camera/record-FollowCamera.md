<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-FollowCamera"></a>

### `og.FollowCamera` (component)

Chases the entity carrying it with og.Camera (or `vcam`'s og.Transform): a third-person or isometric 3D view that eases towards a point offset from the entity, looks at it and optionally pulls clear of walls (`collide`). Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.

Also known as: follow camera, chase camera, isometric camera, 2.5D camera

Token `og.FollowCamera`, registered under the schema name `og.FollowCamera`; its value type is `FollowCamera`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `offset` | `Vector3` | `{ x: 0, y: 2, z: 6 }` | — | `m` | — | Where the camera sits relative to the entity, in world axes; with followRotation, x to the entity's right, y up and z behind it. |
| `lookOffset` | `Vector3` | `{ x: 0, y: 1, z: 0 }` | — | `m` | — | The point the camera looks at, relative to the entity's position. |
| `focusOffset` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `none` | Extra world-space offset added to both the camera goal and look point (aim peek or movement lead). |
| `followRotation` | `boolean` | `false` | — | — | — | Turn the offset with the entity's rotation, so the camera stays behind it: an entity faces its local +Z, and the offset's z counts backwards from there. |
| `smoothTime` | `number` | `0.25` | ≥ 0 | `s` | tunable | Roughly how long the camera takes to catch up with a moved entity; 0 snaps it there every tick. |
| `collide` | `boolean` | `false` | — | — | — | Keep a sphere of `radius` clear of solid colliders between the look point and the camera eye: pulls in immediately and eases back over `recoverTime`. |
| `radius` | `number` | `0.2` | ≥ 0 | `m` | — | The sphere radius spring-arm collision keeps clear. |
| `recoverTime` | `number` | `0.25` | ≥ 0 | `s` | tunable | Roughly how long the camera takes to ease back out once the obstruction clears; 0 snaps. |
| `collisionMask` | `number` | `0` | — | — | — | Physics layers spring-arm collision considers; 0 considers every solid layer. |
| `vcam` | `Entity` | `0` | — | — | — | Optional entity (typically carrying og.VirtualCamera) whose og.Transform receives the solved pose so og.CameraBrain blends it; 0 writes og.Camera directly. |
| `eased` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | Controller state: smoothed camera eye position before spring-arm pull, in world space. |
| `pull` | `number` | `0` | — | `m` | read only | Controller state: how far spring-arm collision currently pulls the eye towards the look point. |
| `primed` | `boolean` | `false` | — | — | read only | Controller state: initialized on the first tick so smoothing snaps cleanly instead of flying from the origin. |

```rust
/// Chases the entity carrying it with og.Camera (or `vcam`'s og.Transform): a third-person or isometric 3D view that eases towards a point offset from the entity, looks at it and optionally pulls clear of walls (`collide`). Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.
#[og::aliases("follow camera, chase camera, isometric camera, 2.5D camera")]
#[og::component]
pub struct FollowCamera {
    /// Where the camera sits relative to the entity, in world axes; with followRotation, x to the entity's right, y up and z behind it.
    #[og::default(0, 2, 6)]
    #[og::unit(m)]
    pub offset: Vector3,
    /// The point the camera looks at, relative to the entity's position.
    #[og::default(0, 1, 0)]
    #[og::unit(m)]
    pub lookOffset: Vector3,
    /// Extra world-space offset added to both the camera goal and look point (aim peek or movement lead).
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub focusOffset: Vector3,
    /// Turn the offset with the entity's rotation, so the camera stays behind it: an entity faces its local +Z, and the offset's z counts backwards from there.
    pub followRotation: bool,
    /// Roughly how long the camera takes to catch up with a moved entity; 0 snaps it there every tick.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub smoothTime: f32,
    /// Keep a sphere of `radius` clear of solid colliders between the look point and the camera eye: pulls in immediately and eases back over `recoverTime`.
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
    /// Optional entity (typically carrying og.VirtualCamera) whose og.Transform receives the solved pose so og.CameraBrain blends it; 0 writes og.Camera directly.
    pub vcam: Entity,
    /// Controller state: smoothed camera eye position before spring-arm pull, in world space.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub eased: Vector3,
    /// Controller state: how far spring-arm collision currently pulls the eye towards the look point.
    #[og::unit(m)]
    #[og::readonly]
    pub pull: f32,
    /// Controller state: initialized on the first tick so smoothing snaps cleanly instead of flying from the origin.
    #[og::readonly]
    pub primed: bool,
}
```

<sub>Module `camera` line 427</sub>
