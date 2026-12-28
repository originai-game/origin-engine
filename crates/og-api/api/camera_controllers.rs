#![og::part(camera)]

/// Orbits og.Camera (or the shot `vcam`) around its entity: `lookAction` turns it (or left-button drag when empty), `zoomAction` or the wheel zooms, `shoulderOffset` frames over-the-shoulder views and `collide` sweeps a sphere clear of walls. Driven by og.systems.cameras (first entity in query order), using deterministic arithmetic.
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
    /// How far the unobstructed eye is from the look point (the orbited point moved by shoulderOffset, and 35% of the way towards lockTarget while it has one), as three.js OrbitControls' distance.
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
    /// Keep a sphere of `radius` clear of solid colliders between the entity's pivot and the camera eye: pulls in immediately and eases back over `recoverTime`. A collider that only grazes the sweep (a post, a doorway's edge) while the straight line to the eye is clear and the eye's own sphere touches nothing does not pull.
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
    /// The og.VirtualCamera that takes the solved eye pose (its `posed`), so og.CameraBrain blends it; 0 writes og.Camera directly. Keep its `follow` and `lookAt` at 0, or they place and turn it instead. An entity without an og.VirtualCamera takes the pose in its og.Transform, which is world state.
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
    /// Controller state: how far spring-arm collision currently pulls the eye in, in metres along the arm swept from `eased` to the unobstructed eye: the eye stands that arm's length less `pull` from `eased`. With a shoulderOffset or a lockTarget the arm is not `distance` long, so `distance - pull` is not the eye's range.
    #[og::unit(m)]
    #[og::readonly]
    pub pull: f32,
    /// Optional lock-on target entity: biases orbit look point between owner and lockTarget.
    pub lockTarget: Entity,
    /// Dither rigid mesh and model parts crossing the sightline from the drawn eye to the orbit pivot, and fade characters (og.Skeleton, og.CrowdAnimation) in the way whole, to a fifth. Independent of spring-arm collision. The subject and its children are excluded.
    pub occludeFade: bool,
    /// Radius in metres of the opening at the pivot. Zero fades the whole blocking part; a character fades whole, the more the nearer the sightline passes its body, and not at all this far from it. Other cameras and shadows keep the original surface.
    #[og::unit(m)]
    #[og::min(0)]
    pub occludeRadius: f32,
    /// Hide the subject's model and mesh when the drawn eye enters this distance from the pivot, in metres. Zero disables it. Presentation only; never changes visible.
    #[og::unit(m)]
    pub hideWithin: f32,
    /// Controller state: initialized on the first tick so smoothing snaps cleanly instead of flying from the origin.
    #[og::readonly]
    pub primed: bool,
}

/// Chases the entity carrying it with og.Camera (or the shot `vcam`): a third-person or isometric 3D view that eases towards a point offset from the entity, looks at it and optionally pulls clear of walls (`collide`). Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.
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
    /// Keep a sphere of `radius` clear of solid colliders between the look point and the camera eye: pulls in immediately and eases back over `recoverTime`. A collider that only grazes the sweep while the straight line to the eye is clear and the eye's own sphere touches nothing does not pull.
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
    /// The og.VirtualCamera that takes the solved pose (its `posed`), so og.CameraBrain blends it; 0 writes og.Camera directly. Keep its `follow` and `lookAt` at 0, or they place and turn it instead. An entity without an og.VirtualCamera takes the pose in its og.Transform, which is world state.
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
    /// Optional lock-on target entity: biases orbit look point between owner and lockTarget.
    pub lockTarget: Entity,
    /// Dither rigid mesh and model parts crossing the sightline from the drawn eye to the followed entity plus lookOffset and focusOffset, and fade characters (og.Skeleton, og.CrowdAnimation) in the way whole, to a fifth. The subject and its children are excluded.
    pub occludeFade: bool,
    /// Radius in metres of the opening at the look point. Zero fades the whole blocking part; a character fades whole, the more the nearer the sightline passes its body, and not at all this far from it. Other cameras and shadows keep the original surface.
    #[og::unit(m)]
    #[og::min(0)]
    pub occludeRadius: f32,
    /// Hide the subject's model and mesh when the drawn eye enters this distance from the look point, in metres. Zero disables it. Presentation only; never changes visible.
    #[og::unit(m)]
    pub hideWithin: f32,
    /// Controller state: initialized on the first tick so smoothing snaps cleanly instead of flying from the origin.
    #[og::readonly]
    pub primed: bool,
}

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

/// First-person 3D camera anchored at the entity's position plus `eyeOffset`: reads a two-axis `lookAction` (pointer-locked mouse, gamepad right stick or touch look pad) to update `yaw` and clamped `pitch`, optionally turns the entity's horizontal facing to match (`syncBodyYaw`), and writes og.Camera (or the shot `vcam`). Driven by og.systems.cameras; the first entity carrying one, in query order, drives the camera.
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
    /// Keep the entity's own og.Transform.quaternion turned horizontally (+Z) along the camera's forward direction. The body is world state: peers that share a world write false, and turn it by its player's input (og.PlayerInput).
    #[og::default(true)]
    pub syncBodyYaw: bool,
    /// The og.VirtualCamera that takes the solved eye pose (its `posed`), so og.CameraBrain blends it; 0 writes og.Camera directly. Keep its `follow` and `lookAt` at 0, or they place and turn it instead. An entity without an og.VirtualCamera takes the pose in its og.Transform, which is world state.
    pub vcam: Entity,
    /// Read look input while true.
    #[og::default(true)]
    pub enabled: bool,
    /// Controller state: initialized on the first tick.
    #[og::readonly]
    pub primed: bool,
}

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
    /// The og.VirtualCamera that takes the solved eye pose (its `posed`), so og.CameraBrain blends it; 0 writes og.Camera directly. Keep its `follow` and `lookAt` at 0, or they place and turn it instead. An entity without an og.VirtualCamera takes the pose in its og.Transform, which is world state.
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

/// Frames the entity carrying it in the drawn view (in place of og.Camera, or while `vcam` is live) by beats, as a shot list states them: per beat the subject's height as a fraction of the frame's, where its centre sits, and the view's yaw and pitch. It solves the camera's distance and place from og.Camera's fov and the play surface's aspect, easing between beats (smoothstep); before the first the first holds, after the last the last. Perspective only. og.systems.cameras advances `time`; the eye is solved as each frame is drawn (presentation only: no og.Transform, og.Camera or world_hash holds it). With `vcam` 0 the first entity carrying one, in query order, is drawn in place of og.Camera. On a skeleton family agent (og.motion.setFamily) it frames the body where it is drawn, which an embodied one may be away from its Transform: its root joint and its skeleton's box turned to its heading, padded for ears, tails and hooves, fit to each beat's screen height both up and across the frame; `height` and `centre` are then unused.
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
    /// Up to 16 beats in rising time, six numbers each: time (on `time`'s clock), screen height (above 0), x and y (the centre's place, fractions of the frame from its top left), yaw (degrees about +Y from +Z towards +X, eased as written) and pitch (degrees above the horizon; negative looks down from above, positive looks up and can put the eye underground). Empty frames nothing.
    pub beats: List<f32, 96>,
    /// A level rectangle framed whole instead of `height`: its width across the view and depth along the ground ahead, through `centre`. A beat's screen height is then the share of the frame its on-screen bounds fill in their tighter direction; x and y centre those bounds. Zero uses `height`.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub area: Vector2,
    /// Beat times count ticks instead of seconds.
    pub ticks: bool,
    /// The clock the beats are read on: a tick frames the time it holds, then advances it by `speed` seconds (ticks with `ticks`) while time moves, so the first tick after adding the component frames time 0. A game may set it, such as to the second of a clip a state stands for.
    #[og::tunable]
    pub time: f32,
    /// How fast `time` advances: 1 in step with the world's time, 0 holds it for the game to set.
    #[og::default(1)]
    #[og::tunable]
    pub speed: f32,
    /// An entity carrying og.VirtualCamera: the solved eye is drawn while og.CameraBrain has it live, blended in and out by the brain's blend, and not at all otherwise; its og.Transform does not receive the eye. 0 draws the eye in place of og.Camera whenever this is the first og.FramingCamera.
    pub vcam: Entity,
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
