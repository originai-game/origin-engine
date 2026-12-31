//! View rigs: a hero played from one of the five creation views (RigView), with its camera, its movement and aim input and its pointer lock set up as one. og.rig.attach puts the view's camera controller on the hero, og.rig.defineInput defines the rig's `rig.move` (and `rig.look`) actions, and each tick og.rig.move and og.rig.aim turn them into world directions for the view. `systems: [...og.systems.rig, ...yours]` drives the camera. Every number a view sets is its default, which RigDesc overrides; the game decides what moves and how fast.
//! Each call names the view the hero was attached with (a kit's `kitView`); a system calling one lists what that call names among its reads and writes.
#![og::module(rig, core(RigView, RigForm, RigDesc, attach, aim))]

/// A view a hero is played from: project.ts's `create.view`, the literal names a kit's src/kit-config.ts writes.
#[og::aliases("camera view, perspective, camera rig, game view, player view")]
pub enum RigView {
    /// From the side in 2D: an orthographic camera follows in x and y (og.Follow2D, 11 m high, a look-ahead of 1.8 m); `rig.move` reads only x.
    #[og::name("side-2d")]
    side2d,
    /// From above in 2D: an orthographic camera follows in x and y (og.Follow2D, 14 m high); `rig.move` moves on x and y, `rig.look` aims.
    #[og::name("top-down-2d")]
    topDown2d,
    /// From above at an angle in 3D: a perspective camera follows at a fixed offset (og.FollowCamera, 36°, 15 m up and 12 m back); `rig.move` moves on the ground (x and z), `rig.look` aims.
    #[og::name("isometric-2.5d")]
    isometric25d,
    /// From behind in 3D: a perspective camera orbits the hero (og.OrbitCamera, 52°) turned by `rig.look`, with the mouse captured while playing; `rig.move` moves relative to the camera.
    #[og::name("third-person-3d")]
    thirdPerson3d,
    /// Through the hero's eyes in 3D: og.FirstPersonCamera (72°) turned by `rig.look`, with the mouse captured while playing; `rig.move` moves relative to where it looks.
    #[og::name("first-person-3d")]
    firstPerson3d,
}

/// The dimension a view belongs to: project.ts's `create.form`.
pub enum RigForm {
    /// Two-dimensional: side-2d and top-down-2d.
    #[og::name("2d")]
    V2d,
    /// Three-dimensional seen from a fixed angle: isometric-2.5d.
    #[og::name("2.5d")]
    V25d,
    /// Three-dimensional with a turning camera: third-person-3d and first-person-3d.
    #[og::name("3d")]
    V3d,
}

/// What a view is: og.rig.info's answer.
pub struct RigInfo {
    /// The form it belongs to.
    pub form: RigForm,
    /// Played on the x-y plane under an orthographic camera (side-2d, top-down-2d): z is depth, never ground.
    pub is2d: bool,
    /// The camera is the hero's eyes (first-person-3d).
    pub firstPerson: bool,
    /// og.rig.pointerLock captures a desktop player's mouse while playing (third-person-3d, first-person-3d).
    pub pointerLock: bool,
}

/// og.rig.attach's view and camera numbers: each number left out takes the view's own, and a view ignores the numbers that are not its camera's.
pub struct RigDesc {
    /// The view.
    pub view: RigView,
    /// side-2d and top-down-2d: the orthographic view's height (11 and 14).
    #[og::optional]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub height: f32,
    /// isometric-2.5d, third-person-3d and first-person-3d: the vertical field of view (36, 52 and 72).
    #[og::optional]
    #[og::min(1)]
    #[og::max(179)]
    #[og::unit(deg)]
    pub fov: f32,
    /// third-person-3d: the orbit's distance (og.OrbitCamera.distance); left out, the hero's og.Collider (a capsule's height plus its two radii) fills 30% of the view's height.
    #[og::optional]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub distance: f32,
    /// third-person-3d: the orbit's polar angle from straight up (1.28).
    #[og::optional]
    #[og::unit(rad)]
    pub polar: f32,
    /// third-person-3d: the orbit's starting heading (og.OrbitCamera.azimuth); first-person-3d: the starting yaw (0).
    #[og::optional]
    #[og::unit(rad)]
    pub azimuth: f32,
    /// third-person-3d: the over-the-shoulder offset (og.OrbitCamera.shoulderOffset; 0.55 right, 0.15 up).
    #[og::optional]
    #[og::unit(m)]
    pub shoulder: Vector2,
    /// third-person-3d: the orbited point's height above the hero's origin (1.25); first-person-3d: the eye's (1.45).
    #[og::optional]
    #[og::unit(m)]
    pub eyeHeight: f32,
    /// isometric-2.5d: the camera's offset from the hero (og.FollowCamera.offset; 0, 15, 12).
    #[og::optional]
    #[og::unit(m)]
    pub offset: Vector3,
    /// isometric-2.5d: the point looked at, from the hero (og.FollowCamera.lookOffset; 0, 0.6, 0).
    #[og::optional]
    #[og::unit(m)]
    pub lookOffset: Vector3,
    /// side-2d and top-down-2d: the lowest corner the camera's centre stays in; with boundsMax, og.Follow2D clamps to them.
    #[og::optional]
    #[og::unit(m)]
    pub boundsMin: Vector2,
    /// side-2d and top-down-2d: the highest corner the camera's centre stays in; with boundsMin, og.Follow2D clamps to them.
    #[og::optional]
    #[og::unit(m)]
    pub boundsMax: Vector2,
    /// side-2d: how far ahead of the hero's motion the camera leads (og.Follow2D.lookAhead; 1.8).
    #[og::optional]
    #[og::unit(m)]
    pub lookAhead: f32,
}

/// Where a hero aims: og.rig.aim's answer.
pub struct RigAim {
    /// The direction, unit length (2D views: z 0; isometric-2.5d: y 0).
    pub dir: Vector3,
    /// The point aimed at: under the pointer, where the camera's centre ray meets a collider, or a fixed reach along `dir`.
    #[og::unit(m)]
    pub aimPoint: Vector3,
    /// The pointer chose it (top-down-2d and isometric-2.5d with keyboard and mouse).
    pub fromPointer: bool,
    /// The camera's centre chose it, so a reticle belongs in the middle of the screen (third-person-3d, first-person-3d).
    pub centeredReticle: bool,
}

/// What a view is: its form and whether it is 2D, first person and captures the mouse.
#[og::host(false)]
pub fn info(
    /// The view.
    view: RigView,
) -> RigInfo {
}

/// Play a hero from a view: set og.Camera's projection (orthographic and height for 2D, fov for 3D), put the view's controller on the hero (og.Follow2D, og.FollowCamera, og.OrbitCamera or og.FirstPersonCamera, the 3D ones turned by `rig.look`). third-person-3d keeps the camera clear of walls (og.OrbitCamera.collide) and hides the hero while the eye is pulled in to within its collider's radius plus 0.45 m of the pivot (og.OrbitCamera.hideWithin; set it after attaching to change it, 0 to keep the hero drawn). Call it in GameDesc.start once the hero and its og.Collider are spawned; list og.systems.rig in GameDesc.systems.
#[og::aliases(
    "attach camera, player camera, setup camera, third person setup, first person setup, top down camera setup"
)]
#[og::host(false)]
#[og::returns(
    "Refused without og.Camera, for a dead hero, or for third-person-3d without a distance on a hero without an og.Collider."
)]
pub fn attach(
    /// The world.
    world: World,
    /// The hero.
    hero: Entity,
    /// The view and the camera numbers that differ from its own.
    desc: RigDesc,
) -> Result<Void> {
}

/// Define a view's actions (og.input.defineAction): `rig.move`, two axes over WASD, the left stick and the d-pad (side-2d: the arrows too); and except for side-2d `rig.look`, two axes that aim (top-down-2d, isometric-2.5d: the arrows and the right stick) or turn the camera (third-person-3d, first-person-3d: the mouse's movement, the right stick ×12 and the arrows ×10, up-positive). Define the game's own actions after it. None of them is bound on touch: `<Hud move="rig.move" look="rig.look" />` puts the stick and the camera's drag under the thumbs there and draws nothing elsewhere. `<KeyHints hints={[{ action: "rig.move", label: t("hint.move") }]} />` tells the player the keys, those of the device in hand; a string that names them is wrong on every other one.
#[og::aliases("rig input, movement bindings, WASD, move action, look action")]
#[og::host(false)]
#[og::returns("Refused as og.input.defineAction refuses.")]
pub fn defineInput(
    /// The world.
    world: World,
    /// The view.
    view: RigView,
) -> Result<Void> {
}

/// Where `rig.move` moves a hero this tick, in the world, at most unit length: side-2d along x; top-down-2d on x and y; isometric-2.5d on x and z (up is -z); third-person-3d and first-person-3d on x and z relative to where its og.OrbitCamera or og.FirstPersonCamera faces. A system calling it lists og.Input among its reads (and og.OrbitCamera or og.FirstPersonCamera for those views).
#[og::aliases("movement direction, move vector, camera relative movement, WASD direction")]
#[og::host(false)]
pub fn r#move(
    /// The world.
    world: World,
    /// The hero og.rig.attach was given.
    hero: Entity,
    /// The view og.rig.attach was given.
    view: RigView,
) -> Vector3 {
}

/// Where a hero aims from `origin` this tick: side-2d left or right by `fallback`'s x; top-down-2d and isometric-2.5d by `rig.look` past a dead zone of 0.15, else the pointer on the hero's plane with keyboard and mouse, else `fallback`; third-person-3d where the camera's centre ray first meets a collider of layer 1 beyond 1.5 m (else 24 m along it), first-person-3d along the camera's yaw and pitch. A system calling it lists og.Input and og.Camera among its reads (and og.OrbitCamera or og.FirstPersonCamera for those views).
#[og::aliases("aim direction, mouse aim, twin stick aim, crosshair direction, reticle")]
#[og::host(false)]
pub fn aim(
    /// The world.
    world: World,
    /// The hero.
    hero: Entity,
    /// The view og.rig.attach was given.
    view: RigView,
    /// Where a shot leaves from (a muzzle).
    origin: Vector3,
    /// The direction kept when nothing aims (the hero's facing).
    fallback: Vector3,
) -> RigAim {
}

/// Lead the camera ahead of the hero (og.Follow2D.focusOffset in 2D, og.FollowCamera.focusOffset in isometric-2.5d; z is ignored in 2D): where it aims or speeds. The 3D turning views ignore it. A system calling it lists the controller among its writes.
#[og::aliases("camera lead, look ahead, aim offset, camera bias")]
#[og::host(false)]
pub fn setAimLead(
    /// The world.
    world: World,
    /// The hero.
    hero: Entity,
    /// The view og.rig.attach was given.
    view: RigView,
    /// The offset from the hero.
    lead: Vector3,
) {
}

/// Let `rig.look` turn the camera, or hold it (a menu, a dialogue, the end of a run): og.OrbitCamera.enabled or og.FirstPersonCamera.enabled; the other views have nothing to hold. A system calling it lists the controller among its writes.
#[og::aliases("freeze camera, pause camera look, camera input enabled")]
#[og::host(false)]
pub fn setEnabled(
    /// The world.
    world: World,
    /// The hero.
    hero: Entity,
    /// The view og.rig.attach was given.
    view: RigView,
    /// Whether the camera turns.
    enabled: bool,
) {
}

/// Capture a desktop player's mouse while playing, for the views that turn the camera with it (RigInfo.pointerLock): og.PointerLock.wanted is set while no UI is open and the device is not touch, so the first click on the canvas captures it, and released otherwise. The other views leave og.PointerLock alone. Call it every tick of play. A system calling it lists og.PointerLock among its writes.
#[og::aliases("pointer lock, mouse capture, cursor lock, release mouse for menu")]
#[og::host(false)]
pub fn pointerLock(
    /// The world.
    world: World,
    /// The view og.rig.attach was given (the others do nothing).
    view: RigView,
    /// A menu, dialogue or panel is open: release the mouse.
    uiOpen: bool,
) {
}
