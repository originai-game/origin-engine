//! Debug draw: lines, boxes, spheres, arrows, axes and labels in the world, each for a number of ticks, drawn over the finished frame (after every post effect, before the UI); and the debug views the command channel's `debug:` actions switch.
//! Development only: in publish builds every member does nothing and answers its default. Debug draw is rendering: it never feeds back into the simulation and is not world state.
#![og::module(debug, publish = false, core(line, sphere, arrow, axes, text, clear))]

/// How a debug shape looks and how long it lasts.
#[og::desc]
pub struct DebugDrawDesc {
    /// The linear colour.
    #[og::default(1, 1, 0)]
    pub color: Color,
    /// Line width in CSS pixels.
    #[og::default(2)]
    #[og::min(0)]
    pub width: f32,
    /// How many ticks after this one it stays; 0 is this frame only (draw it every tick it should show).
    #[og::unit(ticks)]
    pub ticks: u32,
    /// The shape's rotation: a box's or a sphere's circles', the axes' frame.
    pub quaternion: Quaternion,
}

/// A line from one point to another.
pub fn line(
    /// The world drawn in.
    world: World,
    /// Where it starts.
    from: Vector3,
    /// Where it ends.
    to: Vector3,
    /// Colour, width, duration.
    desc: DebugDrawDesc,
) {
}

/// A box's twelve edges, as three.js Box3Helper (turned by desc.rotation).
pub fn r#box(
    /// The world drawn in.
    world: World,
    /// Its centre.
    center: Vector3,
    /// Its extent along each axis.
    size: Vector3,
    /// Colour, width, duration, rotation.
    desc: DebugDrawDesc,
) {
}

/// A sphere as its three great circles.
pub fn sphere(
    /// The world drawn in.
    world: World,
    /// Its centre.
    center: Vector3,
    /// Its radius.
    radius: f32,
    /// Colour, width, duration, rotation.
    desc: DebugDrawDesc,
) {
}

/// An arrow from one point to another, its head a fifth of its length (three.js ArrowHelper): a velocity, a force, a direction to a target.
pub fn arrow(
    /// The world drawn in.
    world: World,
    /// Its tail.
    from: Vector3,
    /// Its tip.
    to: Vector3,
    /// Colour, width, duration.
    desc: DebugDrawDesc,
) {
}

/// A frame's three axes, as three.js AxesHelper: +x red, +y green, +z blue (desc.color is not read).
pub fn axes(
    /// The world drawn in.
    world: World,
    /// The frame's origin.
    position: Vector3,
    /// Each axis's length.
    size: f32,
    /// Width, duration and the frame's rotation.
    desc: DebugDrawDesc,
) {
}

/// A label anchored at a world point, drawn in screen space at a constant size in the UI's body font (a world with no UI font draws none), centred above the point: an entity's state, a counter, a name.
pub fn text(
    /// The world drawn in.
    world: World,
    /// The point the label sits above.
    position: Vector3,
    /// The label.
    text: String,
    /// Colour and duration (width is the text's size in CSS pixels, 14 where it is 2 or less).
    desc: DebugDrawDesc,
) {
}

/// Remove every debug draw that is still showing.
pub fn clear(
    /// The world drawn in.
    world: World,
) {
}

/// Show a debug view besides og.debug's draws (the command channel's `debug:<view>`); none shows the draws alone.
pub fn setView(
    /// The world drawn in.
    world: World,
    /// The view.
    view: DebugView,
) {
}

/// The debug view shown.
#[og::custom]
pub fn view(
    /// The world asked.
    world: World,
) -> DebugView {
}

/// Show or hide every debug draw and view (`debug:on`, `debug:off`); on by default outside publish builds.
pub fn setEnabled(
    /// The world drawn in.
    world: World,
    /// Whether they show.
    enabled: bool,
) {
}

/// Whether debug draws and views show.
pub fn enabled(
    /// The world asked.
    world: World,
) -> bool {
}
