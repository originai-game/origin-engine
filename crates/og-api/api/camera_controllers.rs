#![og::part(camera)]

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

/// Chases the entity carrying it with og.Camera: a third-person 3D view that eases towards a point offset from the entity and looks at it. Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.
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
    /// Turn the offset with the entity's rotation, so the camera stays behind it: an entity faces its local +Z, and the offset's z counts backwards from there.
    pub followRotation: bool,
    /// Roughly how long the camera takes to catch up with a moved entity; 0 snaps it there every tick.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub smoothTime: f32,
}

/// Keeps og.Camera on the entity carrying it in the xy plane, for 2D games: the camera moves only when the entity leaves the dead zone, eases by smoothTime (smoothTimeY for y when set) and, with clamp, stays inside the bounds; lookAhead leads it in the direction the entity moves. The camera keeps its z, rotation and projection. Driven by og.systems.cameras; og.CameraZone entities then keep the view inside the zone the entity is in.
#[og::aliases("follow camera, 2D camera, side-scroller camera, Cinemachine follow, Godot Camera2D")]
#[og::component]
pub struct Follow2D {
    /// Where the camera centre sits relative to the entity.
    #[og::unit(m)]
    pub offset: Vector2,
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
}

/// Frames the entity carrying it with og.Camera by beats, as a shot list states them: per beat the subject's height as a fraction of the frame's, where its centre sits, and the view's yaw and pitch. It solves the camera's distance and place from og.Camera's fov and the play surface's aspect, easing between beats (smoothstep); before the first the first holds, after the last the last. Perspective only. Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.
#[og::aliases(
    "framing camera, shot list, composition, rule of thirds, Cinemachine framing transposer, screen position"
)]
#[og::component]
pub struct FramingCamera {
    /// The subject's height, the length a beat's screen height measures (a character's standing height); 0 frames nothing.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// The point a beat's x and y place, relative to the entity's position, in world axes: the centre of the subject's box, such as half its height up for a character standing on its origin.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub centre: Vector3,
    /// Up to 16 beats in rising time, six numbers each: time (on `time`'s clock), screen height (above 0), x and y (the centre's place, fractions of the frame from its top left), yaw (degrees about +Y from +Z towards +X, eased as written) and pitch (degrees above the horizon). Empty frames nothing.
    pub beats: List<f32, 96>,
    /// A level rectangle framed whole instead of `height`: its width across the view and depth along the ground ahead, through `centre`. A beat's screen height is then the share of the frame its on-screen bounds fill in their tighter direction; x and y centre those bounds. Zero uses `height`.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub area: Vector2,
    /// Beat times count ticks instead of seconds.
    pub ticks: bool,
    /// The clock the beats are read on: a tick frames the time it holds, then advances it by `speed` seconds (ticks with `ticks`), so the first tick after adding the component frames time 0. A game may set it, such as to the second of a clip a state stands for.
    #[og::tunable]
    pub time: f32,
    /// How fast `time` advances: 1 in step with the world's time, 0 holds it for the game to set.
    #[og::default(1)]
    #[og::tunable]
    pub speed: f32,
}

/// A rectangle of the xy plane (min to max, world units, not moved by the entity's Transform) that keeps a 2D view inside it while the entity followed by og.Follow2D is in it: rooms, arenas, a level's bounds. Of overlapping zones the highest priority wins, then the first in query order. The engine's og.camera system picks the zone after the game's systems (into og.Camera's zone fields); entering another zone scrolls the view across over the new zone's scrollTime, or jumps when it is 0. A zone smaller than the view centres it.
#[og::component]
pub struct CameraZone {
    /// The bottom-left corner.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub min: Vector2,
    /// The top-right corner.
    #[og::default(10, 10)]
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub max: Vector2,
    /// Higher wins where zones overlap.
    pub priority: i32,
    /// Seconds the view takes to scroll from the zone the entity left into this one (a room transition, eased in and out); 0 jumps at once. Visual only: the camera resource records the transition, so replays scroll the same.
    #[og::min(0)]
    #[og::unit(s)]
    pub scrollTime: f32,
}

/// Moves og.Camera along a spline through p0 to p(points - 1) (Catmull-Rom, through every point) to the point nearest the entity carrying it, easing by smoothTime: a corridor, a side-scroller's track, a 3D chase on rails. A perspective camera looks at the entity; an orthographic one keeps its z and rotation. Applied by the engine's og.camera system after the game's systems.
#[og::component]
pub struct CameraRail {
    /// How many of p0...p7 the rail uses (2 to 8).
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8)]
    pub points: u32,
    /// Rail point 0.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub p0: Vector3,
    /// Rail point 1.
    #[og::default(10, 0, 0)]
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub p1: Vector3,
    /// Rail point 2.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub p2: Vector3,
    /// Rail point 3.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub p3: Vector3,
    /// Rail point 4.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub p4: Vector3,
    /// Rail point 5.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub p5: Vector3,
    /// Rail point 6.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub p6: Vector3,
    /// Rail point 7.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub p7: Vector3,
    /// Roughly how long the camera takes to catch up along the rail; 0 snaps.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub smoothTime: f32,
    /// A path (og.path.create, or a scene's `path` by og.path.find) the rail follows instead of p0 to p(points - 1): any number of points, catmullRom, bezier or linear, closed or not. 0 uses the points.
    pub path: Path,
}
