<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-Follow2D"></a>

### `og.Follow2D` (component)

Keeps og.Camera on the entity carrying it in the xy plane, for 2D games: the camera moves only when the entity leaves the dead zone, eases by smoothTime (smoothTimeY for y when set) and, with clamp, stays inside the bounds; lookAhead leads it in the direction the entity moves and focusOffset shifts it towards an aim point. The camera keeps its z, rotation and projection. Driven by og.systems.cameras; og.CameraZone entities then keep the view inside the zone the entity is in.

Also known as: follow camera, 2D camera, side-scroller camera, Cinemachine follow, Godot Camera2D

Token `og.Follow2D`, registered under the schema name `og.Follow2D`; its value type is `Follow2D`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `offset` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | — | Where the camera centre sits relative to the entity. |
| `focusOffset` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `none` | Extra xy offset added to the followed target (e.g. aim look-ahead towards a crosshair). |
| `deadZone` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | — | Half the width and height of the box around the camera centre inside which the entity moves without moving the camera. |
| `smoothTime` | `number` | `0.15` | ≥ 0 | `s` | tunable | Roughly how long the camera takes to catch up; 0 snaps it every tick. |
| `smoothTimeY` | `number` | `-1` | — | `s` | tunable | The same for y alone (a platformer follows jumps more lazily than runs); below 0 uses smoothTime. |
| `lookAhead` | `number` | `0` | ≥ 0 | `s` | tunable | Lead the entity by its velocity times this many seconds (0: no look-ahead). |
| `lookAheadMax` | `Vector2` | `{ x: 3, y: 1.5 }` | ≥ 0 | `m` | — | The largest lead along x and y. |
| `lookAheadSmoothing` | `number` | `0.4` | ≥ 0 | `s` | tunable | Roughly how long the lead takes to turn when the entity does. |
| `lead` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | read only | Controller state: the current lead. |
| `last` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | read only, worldspace `root` | Controller state: the entity's position on the previous tick. |
| `clamp` | `boolean` | `false` | — | — | — | Keep the camera centre between boundsMin and boundsMax. |
| `boundsMin` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `world` | The smallest x and y the camera centre takes with clamp. |
| `boundsMax` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `world` | The largest x and y the camera centre takes with clamp. |
| `primed` | `boolean` | `false` | — | — | read only | Controller state: initialized on the first tick so smoothing snaps cleanly and passing (0, 0) never resets look-ahead. |

```rust
/// Keeps og.Camera on the entity carrying it in the xy plane, for 2D games: the camera moves only when the entity leaves the dead zone, eases by smoothTime (smoothTimeY for y when set) and, with clamp, stays inside the bounds; lookAhead leads it in the direction the entity moves and focusOffset shifts it towards an aim point. The camera keeps its z, rotation and projection. Driven by og.systems.cameras; og.CameraZone entities then keep the view inside the zone the entity is in.
#[og::aliases("follow camera, 2D camera, side-scroller camera, Cinemachine follow, Godot Camera2D")]
#[og::component]
pub struct Follow2D {
    /// Where the camera centre sits relative to the entity.
    #[og::unit(m)]
    pub offset: Vector2,
    /// Extra xy offset added to the followed target (e.g. aim look-ahead towards a crosshair).
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub focusOffset: Vector2,
    /// Half the width and height of the box around the camera centre inside which the entity moves without moving the camera.
    #[og::unit(m)]
    pub deadZone: Vector2,
    /// Roughly how long the camera takes to catch up; 0 snaps it every tick.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub smoothTime: f32,
    /// The same for y alone (a platformer follows jumps more lazily than runs); below 0 uses smoothTime.
    #[og::default(-1)]
    #[og::unit(s)]
    #[og::tunable]
    pub smoothTimeY: f32,
    /// Lead the entity by its velocity times this many seconds (0: no look-ahead).
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub lookAhead: f32,
    /// The largest lead along x and y.
    #[og::default(3, 1.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub lookAheadMax: Vector2,
    /// Roughly how long the lead takes to turn when the entity does.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub lookAheadSmoothing: f32,
    /// Controller state: the current lead.
    #[og::unit(m)]
    #[og::readonly]
    pub lead: Vector2,
    /// Controller state: the entity's position on the previous tick.
    #[og::unit(m)]
    #[og::worldspace(root)]
    #[og::readonly]
    pub last: Vector2,
    /// Keep the camera centre between boundsMin and boundsMax.
    pub clamp: bool,
    /// The smallest x and y the camera centre takes with clamp.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub boundsMin: Vector2,
    /// The largest x and y the camera centre takes with clamp.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub boundsMax: Vector2,
    /// Controller state: initialized on the first tick so smoothing snaps cleanly and passing (0, 0) never resets look-ahead.
    #[og::readonly]
    pub primed: bool,
}
```

<sub>Module `camera` line 482</sub>
