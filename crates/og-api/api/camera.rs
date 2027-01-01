//! The main camera, as a resource with three.js PerspectiveCamera and OrthographicCamera parameter names.
//! Camera controllers are components (OrbitCamera, FollowCamera, Follow2D, FirstPersonCamera, PanCamera, FramingCamera) on the entity the camera orbits, follows, looks from, pans around or frames; the systems that drive them ship in TypeScript as og.systems.cameras.
//! They are this machine's view, as og.Camera is: a save holds them, but the world hash leaves their fields out, so peers that share a world may each look their own way. Every peer still puts the same controllers and shots on the same entities.
#![og::module(camera, core(Camera, Follow2D, shake))]

/// How a camera or flow video plate fits the viewport.
pub enum BackgroundFit {
    /// Crop to fill the whole viewport without letterboxing (default).
    cover,
    /// Fit the whole picture inside the viewport with Camera.background bars.
    contain,
}

/// A BackgroundFit field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = BackgroundFit)]
pub struct BackgroundFit;

/// How the extracted presentation camera adapts its effective zoom to the host viewport aspect without mutating ECS state.
pub enum ViewportFit {
    /// Use Camera.zoom directly with no aspect-dependent zoom scaling (default).
    none,
    /// Keep at least a 4:3 play area across on narrow/portrait viewports (applied in extract_frame only).
    keep4By3,
    /// Keep vertical framing and scale horizontally to fill wider viewports.
    expandWidth,
    /// Keep horizontal framing and scale vertically to fill taller viewports.
    expandHeight,
}

/// A ViewportFit field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ViewportFit)]
pub struct ViewportFit;

/// The camera the frame is rendered from. Rendering reads it after the tick; it never feeds back into the simulation.
#[og::aliases("main camera, view, PerspectiveCamera, Camera3D")]
#[og::resource]
pub struct Camera {
    #[og::group("Pose")]
    /// Where the camera is. An orthographic camera in an og.CameraZone (zoneActive) is drawn, and projects (worldToScreen and the screen-to-world calls), from this centre kept inside the zone for the play surface's aspect.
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
    /// Declarative viewport adaptation mode resolved solely in presentation extraction (never mutates ECS zoom).
    pub viewportFit: ViewportFit,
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
    /// Physical exposure duration in seconds, not its reciprocal; zero disables physical motion blur. It takes the place of og.PostEffects.motionBlurShutter where that is 0 or more.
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
    /// How much presentation camera trauma drains per second (og.camera.shake).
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
    /// How fast a presentation zoom punch springs back (exponential, per second).
    #[og::default(8)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub punchDecay: f32,
    /// How fast a presentation kick returns (exponential, per second).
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

impl Camera {
    /// Rotate the camera to look at a point, as three.js Camera.lookAt.
    pub fn lookAt(
        /// The point to look at.
        target: Vector3,
    ) {
    }
    /// Where a world point lands on the play surface, as the frame draws it at the tick (an orthographic camera kept inside its og.CameraZone; without the frame's shake, punch and kick).
    #[og::aliases(
        "world to screen, project to screen, screen position, Unity WorldToScreenPoint, Godot unproject_position, three.js Vector3.project"
    )]
    #[og::returns(
        "CSS pixels, or null behind the camera. The UI lays out in units of og.ui.theme(world).unit CSS pixels: divide by it to start or end a line of the interface there. What only follows the point is a `WorldAnchor`."
    )]
    pub fn worldToScreen(
        /// A world point.
        point: Vector3,
    ) -> Option<Vector2> {
    }
    /// The ray through a point of the play surface, for picking.
    pub fn screenToRay(
        /// Horizontal position in CSS pixels.
        x: f32,
        /// Vertical position in CSS pixels.
        y: f32,
    ) -> Ray {
    }
    /// Intersect the pick ray through (x, y) with an arbitrary world plane; null if parallel or behind the camera.
    pub fn screenToPlane(
        /// Horizontal position in CSS pixels.
        x: f32,
        /// Vertical position in CSS pixels.
        y: f32,
        /// Any point on the plane.
        planePoint: Vector3,
        /// The plane's normal vector.
        planeNormal: Vector3,
    ) -> Option<Vector3> {
    }
    /// Unproject a screen point onto the XY plane at depth z (for 2D picking).
    pub fn screenToWorld2D(
        /// Horizontal position in CSS pixels.
        x: f32,
        /// Vertical position in CSS pixels.
        y: f32,
        /// Target world z coordinate (0 by default).
        #[og::optional]
        z: f32,
    ) -> Vector3 {
    }
}
