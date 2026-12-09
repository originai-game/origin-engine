//! Transforms in the three.js vocabulary: position, quaternion and scale, composed into matrixWorld down the parent chain.
#![og::module(
    transform,
    core(Transform, MatrixWorld, matrixWorld, lookAt, fromAxisAngle)
)]

/// Where an entity is, relative to its parent (or the world).
#[og::component]
pub struct Transform {
    /// The position, as three.js Object3D.position.
    #[og::unit(m)]
    #[og::worldspace(root)]
    pub position: Vector3,
    /// The rotation, as three.js Object3D.quaternion.
    pub quaternion: Quaternion,
    /// The scale, as three.js Object3D.scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
}

/// The entity this one's Transform is relative to. Set by SpawnDesc.parent.
#[og::component]
pub struct Parent {
    /// The parent.
    pub entity: Entity,
}

/// The world matrix of an entity attached to a bone (og.BoneAttachment), written after og.anim poses it, as three.js Object3D.matrixWorld. Other entities have none: read any entity's world matrix with og.transform.matrixWorld.
#[og::component]
pub struct MatrixWorld {
    /// The composed world matrix.
    #[og::readonly]
    pub matrix: Matrix4,
}

/// The shape of a region of the world: a box along the entity's axes, or a sphere about it, with a fade past its surface. A region component on the same entity takes its extent from it: og.ReverbZone (where the room is heard), og.StreamCell (the box its anchors approach), og.ForceField, og.FogVolume, og.ReflectionProbe and og.IrradianceRegion (whose probes fade out over one spacing past the box, not its fade). So every region is placed, turned, scaled and faded the same way, and one entity can be several regions of one shape. Alone it does nothing.
#[og::aliases(
    "zone shape, region bounds, the box or sphere a zone covers, area an effect applies in, size of a zone, soft edge of a zone, area of effect"
)]
#[og::component]
pub struct Volume {
    /// The box's full size along the entity's axes, centred on it (times og.Transform.scale).
    #[og::default(1, 1, 1)]
    #[og::unit(m)]
    pub size: Vector3,
    /// A sphere of this radius about the entity instead of the box (times the largest of og.Transform.scale); 0 uses the box.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// How far past the surface the region fades out, linearly; 0 is a hard edge.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub fade: f32,
}

/// The axes og.WorldOrigin moves the world's zero along.
pub enum WorldOriginPlane {
    /// x and z: the ground plane of a 3D world (heights stay absolute).
    xz,
    /// x, y and z: a world that is also deep or high (space, flight).
    xyz,
    /// x and y: a 2D world (its z, the drawing order, stays).
    xy,
}

/// A WorldOriginPlane field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = WorldOriginPlane)]
pub struct WorldOriginPlane;

/// Large worlds: naming it keeps every place near the zero. As a tick starts, before any system, a focus over `step` from the zero along a plane axis shifts the world by the multiple of `step` nearest it: every root Transform and every `worldspace` field (bodies with contacts and warm starts, paths, particles, tweens, the camera) moves by the same amount, and nothing sees a change but the numbers.
/// The shift is world state, decided from world state alone: replays, rollbacks, restores and every og.net peer shift alike, on the same tick. A world that never names it keeps its hash and frames.
#[og::resource]
pub struct WorldOrigin {
    /// How far the focus may stray from the zero along an axis before the world shifts, and the grid the zero moves on (whole metres).
    #[og::default(2048)]
    #[og::min(64)]
    #[og::unit(m)]
    pub step: f32,
    /// The axes the zero moves along: xz (the default), xyz, or xy for a 2D world.
    pub plane: WorldOriginPlane,
    /// The entity the zero follows (a player, a vehicle; a root). 0: the first og.StreamAnchor by entity id, else og.Camera.position. An og.net session refuses the camera fallback (each peer's camera is its own) and holds the zero until a focus or an anchor exists.
    pub focus: Entity,
    /// Hold the zero where it is.
    pub off: bool,
    /// Written: where the zero is in the world along x, kept in f64 (a place's absolute position is its own plus this).
    #[og::unit(m)]
    #[og::readonly]
    pub x: f64,
    /// Written: where the zero is, along y.
    #[og::unit(m)]
    #[og::readonly]
    pub y: f64,
    /// Written: where the zero is, along z.
    #[og::unit(m)]
    #[og::readonly]
    pub z: f64,
    /// Written: how many times the world has shifted.
    #[og::readonly]
    pub shifts: u32,
}

/// og.WorldOrigin shifted the world as this tick started, before any system ran: every marked place moved by `delta`. Values a game keeps outside the marked fields (a world position in its own component, a key it set in an og.ai blackboard) are its own: add `delta` to them.
#[og::event]
pub struct OriginShifted {
    /// How far every place moved (a whole multiple of og.WorldOrigin.step along each axis of its plane).
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub delta: Vector3,
    /// Where the zero is now in the world, along x (og.WorldOrigin.x).
    #[og::unit(m)]
    pub x: f64,
    /// Along y.
    #[og::unit(m)]
    pub y: f64,
    /// Along z.
    #[og::unit(m)]
    pub z: f64,
}

/// A matrix from position, rotation and scale, as three.js Matrix4.compose.
pub fn compose(
    /// The translation.
    position: Vector3,
    /// The rotation.
    quaternion: Quaternion,
    /// The scale.
    scale: Vector3,
) -> Matrix4 {
}

/// Position, rotation and scale from a matrix, as three.js Matrix4.decompose.
pub fn decompose(
    /// An affine matrix.
    matrix: Matrix4,
) -> Transform {
}

/// An entity's world matrix, as three.js Object3D.matrixWorld after updateMatrixWorld: its og.Transform composed with its parents' down the og.Parent chain (a bone attachment's posed bone included), from the values as they stand now, this tick's writes included. Declare read access to og.Transform.
#[og::aliases(
    "world position of a child, global transform, Unity Transform.position of a child, Godot global_transform, three.js getWorldPosition"
)]
#[og::returns(
    "Refused for a dead entity, one without og.Transform, or a system that does not read og.Transform."
)]
pub fn matrixWorld(
    /// The world the entity lives in.
    world: World,
    /// The entity, with og.Transform.
    entity: Entity,
) -> Result<Matrix4> {
}

/// Transform a point from an entity's local space into world space (using matrixWorld).
pub fn localToWorld(
    /// The world the entity lives in.
    world: World,
    /// The entity, with og.Transform.
    entity: Entity,
    /// A point in the entity's local space.
    point: Vector3,
) -> Result<Vector3> {
}

/// Transform a world-space point into an entity's local space (using inverse matrixWorld).
pub fn worldToLocal(
    /// The world the entity lives in.
    world: World,
    /// The entity, with og.Transform.
    entity: Entity,
    /// A point in world space.
    point: Vector3,
) -> Result<Vector3> {
}

/// The rotation that points -Z from an eye towards a target, as three.js Object3D.lookAt for cameras and lights. An object (a character, a vehicle) faces a target with og.transform.face.
#[og::aliases(
    "face, aim at, rotate towards, Unity Transform.LookAt, Godot look_at, three.js lookAt"
)]
pub fn lookAt(
    /// Where the viewer is.
    eye: Vector3,
    /// What it looks at.
    target: Vector3,
    /// The up direction; the zero vector means +Y.
    #[og::optional]
    up: Vector3,
) -> Quaternion {
}

/// The rotation that turns an object at a position to face a target: its +Z towards it, as three.js Object3D.lookAt for a mesh. A camera or a light uses og.transform.lookAt.
#[og::aliases("turn towards, rotate to face, look rotation, Unity Quaternion.LookRotation")]
pub fn face(
    /// Where the object is.
    position: Vector3,
    /// What it faces.
    target: Vector3,
    /// The up direction; the zero vector means +Y.
    #[og::optional]
    up: Vector3,
) -> Quaternion {
}

/// The way an object with this rotation faces: its local +Z, as a unit vector. A camera's or a light's is og.transform.cameraForward.
#[og::aliases(
    "front, facing direction, heading vector, Unity transform.forward, three.js getWorldDirection"
)]
pub fn forward(
    /// The object's rotation.
    quaternion: Quaternion,
) -> Vector3 {
}

/// An object's right: its local -X, as a unit vector (forward × up). A camera's or a light's is og.transform.cameraRight.
#[og::aliases("strafe direction, side vector, Unity transform.right")]
pub fn right(
    /// The object's rotation.
    quaternion: Quaternion,
) -> Vector3 {
}

/// An object's, a camera's or a light's up: its local +Y, as a unit vector.
#[og::aliases("up vector, Unity transform.up")]
pub fn up(
    /// The rotation.
    quaternion: Quaternion,
) -> Vector3 {
}

/// The way a camera or a light with this rotation looks: its local -Z, as a unit vector.
#[og::aliases("view direction, look direction, camera front, three.js Camera.getWorldDirection")]
pub fn cameraForward(
    /// The camera's or the light's rotation (og.Camera.quaternion).
    quaternion: Quaternion,
) -> Vector3 {
}

/// A camera's or a light's right: its local +X, the right of the screen, as a unit vector.
#[og::aliases("screen right, camera strafe direction")]
pub fn cameraRight(
    /// The camera's or the light's rotation (og.Camera.quaternion).
    quaternion: Quaternion,
) -> Vector3 {
}

/// The heading an object with this rotation faces: the angle about +Y from +Z towards +X of its forward, so 0 faces +Z and half pi faces +X. The heading of a direction is math.atan2(x, z).
#[og::aliases("yaw, facing angle, compass direction, Unity eulerAngles.y, three.js rotation.y")]
#[og::returns("The heading in radians, from -π to π.")]
pub fn heading(
    /// The object's rotation.
    quaternion: Quaternion,
) -> f32 {
}

/// The rotation of an upright object facing a heading: a turn about +Y from +Z towards +X, so 0 faces +Z and half pi faces +X.
#[og::aliases(
    "yaw to rotation, rotation from an angle, Unity Quaternion.Euler(0, y, 0), three.js rotation.y"
)]
pub fn fromHeading(
    /// The heading in radians.
    heading: f32,
) -> Quaternion {
}

/// The rotation that turns a 2D thing at a position to face a target: about +Z, its +X towards it, staying in the xy plane. og.transform.face is the 3D one, and turns a sprite out of the plane.
#[og::aliases(
    "2D look at, rotate a sprite towards, aim in 2D, Unity 2D LookAt, Godot Node2D.look_at"
)]
pub fn face2d(
    /// Where the thing is (its xy).
    position: Vector3,
    /// What it faces (its xy); the same point as the position gives no turn.
    target: Vector3,
) -> Quaternion {
}

/// The way a 2D thing with this rotation faces: its local +X, as a unit vector. og.transform.forward is the 3D one (+Z).
#[og::aliases(
    "2D facing direction, sprite forward, Unity transform.right in 2D, Godot Node2D transform.x"
)]
pub fn forward2d(
    /// The thing's rotation.
    quaternion: Quaternion,
) -> Vector3 {
}

/// The 2D heading a thing with this rotation faces: the angle about +Z from +X towards +Y of its forward, so 0 faces +X and half pi faces +Y (up). The heading of a direction is math.atan2(y, x).
#[og::aliases("2D facing angle, sprite rotation angle, Unity eulerAngles.z, Godot Node2D.rotation")]
#[og::returns("The heading in radians, from -π to π.")]
pub fn heading2d(
    /// The thing's rotation.
    quaternion: Quaternion,
) -> f32 {
}

/// The rotation of a 2D thing facing a heading: a turn about +Z from +X towards +Y, so 0 faces +X and half pi faces +Y (up).
#[og::aliases(
    "2D angle to rotation, rotate a sprite by an angle, Unity Quaternion.Euler(0, 0, z), Godot Node2D.rotation"
)]
pub fn fromHeading2d(
    /// The 2D heading in radians.
    heading: f32,
) -> Quaternion {
}

/// A rotation about an axis, as three.js Quaternion.setFromAxisAngle.
pub fn fromAxisAngle(
    /// A unit axis.
    axis: Vector3,
    /// The angle in radians.
    angle: f32,
) -> Quaternion {
}
