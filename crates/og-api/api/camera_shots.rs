#![og::part(camera)]

/// A shot og.Camera can take, as Cinemachine's virtual cameras: a position, what it looks at, a field of view, roll and focus. og.CameraBrain makes the enabled one with the highest priority live and blends og.Camera to it over the incoming shot's blendTime by its blendEase.
/// Registered when a game first names it (with og.CameraBrain and og.CameraCut). It is this machine's view, as og.Camera is: a save holds it, but the world hash leaves it out and peers never compare it, so each may show another shot. Game logic that needs where a player looks reads the player's input, or keeps it in a component of the game's own. Its pose is worked out in the tick and draws on no randomness; it changes only og.Camera and, with focus, the depth of field this machine draws. While a timeline's camera track plays, the timeline drives og.Camera; the brain waits.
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
    /// The entity it follows: it sits at followOffset from it, easing by smoothTime. 0: it sits where a controller poses it (`posed`), else at its own entity's og.Transform position.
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
    /// The entity it looks at, at lookOffset from its position. 0: it keeps the rotation a controller poses it with (`posed`), else its own entity's og.Transform rotation.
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
    /// Depth of field: the focus distance the frame is drawn with while it shows, over og.PostEffects' own, which keeps what the game wrote. 0 leaves og.PostEffects' depth of field as it is.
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
    /// Keep a sphere of `radius` clear of colliders between the look point and where it sits: it pulls in towards the look point at once and eases back out over recoverTime. Against this tick's stepped colliders (og.camera runs after og.physics): it never moves a body.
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
    #[og::group("Controller pose")]
    /// A camera controller whose `vcam` it is (og.OrbitCamera) gives it posedPosition and posedQuaternion every tick, in place of its entity's og.Transform, which is world state and stays as the game wrote it. It keeps the last pose when the controller goes; write false to put it back at its og.Transform.
    pub posed: bool,
    /// Where the controller puts it.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub posedPosition: Vector3,
    /// How the controller turns it.
    pub posedQuaternion: Quaternion,
    #[og::group("Controller state")]
    /// Controller state: the followed point after smoothing, before collision, in world space (a floating-origin rebase shifts it).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub eased: Vector3,
    /// Evaluated eye after collision, before viewport framing and blending.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub resolvedPosition: Vector3,
    /// Evaluated orientation including roll, before viewport framing and blending.
    #[og::readonly]
    pub resolvedQuaternion: Quaternion,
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

/// Picks the live og.VirtualCamera every tick and blends og.Camera to it, as Cinemachine's brain: the solo shot if one is set, else the enabled one with the highest priority. A change of live camera blends from the previous camera (still moving) over the incoming one's blendTime by its blendEase; a change during a blend starts from the blended pose, so the view never jumps. The first live camera of a world cuts. With no live camera og.Camera is left where it is.
/// Registered with og.VirtualCamera, and this machine's view as it is. A save holds its state fields, so a restore mid-blend continues the same blend; a rollback leaves them as they are.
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
    /// The focus distance of what it shows, blended between two shots: the frame is drawn with it over og.PostEffects' dofFocusDistance, depth of field on. 0: og.PostEffects' own.
    #[og::unit(m)]
    #[og::readonly]
    pub shownFocus: f32,
    /// Its focus range, over og.PostEffects.dofFocusRange.
    #[og::unit(m)]
    #[og::readonly]
    pub shownFocusRange: f32,
}

/// The live virtual camera changed (sent by the og.camera system; read the tick after). It tells of this machine's view: another peer may see no cut.
#[og::event]
pub struct CameraCut {
    /// The camera that was live (0: none).
    pub from: Entity,
    /// The camera now live (0: none).
    pub to: Entity,
    /// The blend's length in seconds (0: a cut).
    #[og::unit(s)]
    pub blend: f32,
}

/// Add screen shake: trauma, clamped to 1, which og.Camera decays by traumaDecay. The shake grows with trauma squared. Visual only. Systems may call it; it takes effect at the engine's og.camera system this tick.
#[og::aliases(
    "screen shake, camera shake, screen trembles when hit, hit shake, trauma, Cinemachine impulse"
)]
pub fn shake(
    /// The world.
    world: World,
    /// Trauma to add, 0 to 1.
    trauma: f32,
) -> Result<Void> {
}

/// A zoom punch: the view narrows by `amount` and springs back by Camera.punchDecay. Visual only.
pub fn punch(
    /// The world.
    world: World,
    /// The fraction to zoom in (negative zooms out), -0.9 to 4.
    amount: f32,
) -> Result<Void> {
}

/// A directional nudge of the view (recoil, an impact from one side): offset by `distance` along `direction`, returning by Camera.kickDecay. Visual only.
pub fn kick(
    /// The world.
    world: World,
    /// The direction to push the view (normalised here; zero does nothing).
    direction: Vector3,
    /// How far, in world units.
    distance: f32,
) -> Result<Void> {
}
