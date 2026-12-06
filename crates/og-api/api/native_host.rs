//! Native host extras, outside the game bindings. All structured arguments and
//! results cross the JavaScript boundary as OGWire, including error values.
#![og::module(nativehost, visibility = internal)]

/// Portable world hash and the table used when the caller requested discovery.
pub struct NativeReplayHash {
    /// Sixteen hexadecimal digits.
    pub hash: String,
    /// Type names mapped to their fields; null when the caller supplied a table.
    pub table: Option<Map<List<String>>>,
}

/// Entities present on only one side of a replay comparison.
pub struct NativeReplayEntities {
    /// Entity ids present only in the recorded snapshot.
    pub onlyLocal: List<String>,
    /// Entity ids present only in the current world.
    pub onlyRemote: List<String>,
}

/// Replay comparison. Record changes contain reflected game fields and values;
/// module changes contain the owning module's report.
pub struct NativeReplayDiff {
    /// At least one compared part differs.
    pub differs: bool,
    /// Component changes with reflected field values.
    pub components: List<WireValue>,
    /// Entities absent from one side of the comparison.
    pub entities: NativeReplayEntities,
    /// Resource changes with reflected field values.
    pub resources: List<WireValue>,
    /// Event queue changes.
    pub events: List<WireValue>,
    /// Module-owned snapshot block changes.
    pub blocks: List<WireValue>,
    /// Entity allocator slots or free lists differ.
    pub allocator: bool,
    /// Changes omitted after the report's limit.
    pub truncated: u32,
}

/// Entities that could not be paired across a restart.
pub struct NativeRestartEntities {
    /// Fresh-start entity paths absent after restart.
    pub missing: List<String>,
    /// Restarted entity paths absent from a fresh start.
    pub extra: List<String>,
}

/// Structural restart comparison; record and module details carry reflected values.
pub struct NativeRestartDiff {
    /// At least one compared part differs.
    pub differs: bool,
    /// The restarted world's structural hash, as sixteen hexadecimal digits.
    pub hash: String,
    /// The fresh-start world's structural hash, as sixteen hexadecimal digits.
    pub startHash: String,
    /// Component changes with reflected field values.
    pub components: List<WireValue>,
    /// Name changes for paired entities.
    pub names: List<WireValue>,
    /// Entities that could not be paired.
    pub entities: NativeRestartEntities,
    /// Resource changes with reflected field values.
    pub resources: List<WireValue>,
    /// Event queue changes, including the first differing payload.
    pub events: List<WireValue>,
    /// Module block changes not reported by entity.
    pub blocks: List<WireValue>,
    /// Module-owned per-entity and global record changes.
    pub records: List<WireValue>,
    /// Module blocks not compared, each with its reason.
    pub unchecked: List<String>,
    /// Changes omitted after the report's limit.
    pub truncated: u32,
    /// Authored kept fields and their fresh-start and restarted values.
    pub kept: List<WireValue>,
}

/// Compiled JavaScript and its external source-map document (JSON text).
pub struct NativeJsxOutput {
    /// Compiled JavaScript module text.
    pub code: String,
    /// Source-map JSON document text.
    pub map: String,
    /// Compiler diagnostics that did not refuse the module.
    pub warnings: List<String>,
}

/// UI-check viewport facts, in CSS pixels.
pub struct NativeUiViewport {
    /// Viewport width in CSS pixels.
    pub width: f32,
    /// Viewport height in CSS pixels.
    pub height: f32,
    /// Device pixels per CSS pixel.
    pub dpr: f32,
    /// Left, top, right, bottom.
    pub safeArea: List<f32>,
    /// The primary pointer is coarse, such as a finger.
    pub coarsePointer: bool,
    /// The host prefers increased contrast.
    pub highContrast: bool,
    /// The active theme reduces motion.
    pub reducedMotion: bool,
    /// x, y, width, height.
    pub covered: List<f32>,
    /// The viewport's active named breakpoint.
    pub breakpoint: String,
}

/// A laid-out UI element. Detail is the UI module's open inspection properties.
pub struct NativeUiElement {
    /// Stable element id.
    pub id: String,
    /// Parent id; empty for a root.
    pub parent: String,
    /// Full path through the UI tree.
    pub path: String,
    /// Element kind, such as button or label.
    pub kind: String,
    /// The control refuses interaction.
    pub disabled: bool,
    /// A container or the surface clips part of the element.
    pub clipped: bool,
    /// Displayed text; empty for none.
    pub text: String,
    /// Accessibility role; empty for a presentational element.
    pub role: String,
    /// Accessible name.
    pub name: String,
    /// Current control value as text.
    pub value: String,
    /// Active accessibility states.
    pub states: List<String>,
    /// The element draws an opaque background over its bounds.
    pub opaque: bool,
    /// Left edge in CSS pixels.
    pub x: f32,
    /// Top edge in CSS pixels.
    pub y: f32,
    /// Visible width in CSS pixels.
    pub width: f32,
    /// Visible height in CSS pixels.
    pub height: f32,
    /// Module-owned inspection properties, including source and bindings.
    pub detail: Map<WireValue>,
}

/// One accessible element and its rectangle.
pub struct NativeUiA11yNode {
    /// Full element path.
    pub path: String,
    /// Accessibility role.
    pub role: String,
    /// Active accessibility states.
    pub states: List<String>,
    /// Visible x, y, width and height in CSS pixels.
    pub rect: List<f32>,
}

/// The complete accessibility reading for a UI-check frame.
pub struct NativeUiA11y {
    /// Focused element path; empty without focus.
    pub focused: String,
    /// Focusable element paths in navigation order.
    pub focusOrder: List<String>,
    /// Elements with accessibility roles.
    pub nodes: List<NativeUiA11yNode>,
}

/// Layout work reported with the UI frame.
pub struct NativeUiStats {
    /// Elements present in the reading.
    pub elements: u32,
    /// Elements rebuilt for the frame.
    pub rebuilt: u32,
    /// Elements laid out for the frame.
    pub laidOut: u32,
    /// Retained paint commands.
    pub keptCommands: u32,
}

/// An overlap observed by the renderer.
pub struct NativeUiOverlap {
    /// Path of the observed element.
    pub path: String,
    /// Path of the overlapping element.
    pub other: String,
    /// Intersection x, y, width and height in CSS pixels.
    pub rect: List<f32>,
    /// The overlapping elements participate in normal layout flow.
    pub inFlow: bool,
}

/// The element that emitted a drawn text line.
pub struct NativeUiTextSource {
    /// Emitting element path, or null after it departed.
    pub path: Option<String>,
    /// The emitting element is clipped.
    pub clipped: bool,
}

/// A drawn text line, in CSS pixels and linear RGBA.
pub struct NativeUiText {
    /// Text as drawn.
    pub text: String,
    /// Font size in CSS pixels.
    pub size: f32,
    /// Line x, y, width and height in CSS pixels.
    pub bounds: List<f32>,
    /// Clip x, y, width and height in CSS pixels.
    pub clip: List<f32>,
    /// Linear red, green, blue and alpha.
    pub color: List<f32>,
    /// Emitting element metadata, or null when unavailable.
    pub source: Option<NativeUiTextSource>,
}

/// A drawn solid or image fill, in CSS pixels and linear RGBA.
pub struct NativeUiFill {
    /// Fill x, y, width and height in CSS pixels.
    pub rect: List<f32>,
    /// Linear red, green, blue and alpha.
    pub color: List<f32>,
}

/// An element's visual-state groups, each a [group, state] pair.
pub struct NativeUiMotion {
    /// Full element path.
    pub path: String,
    /// Active visual states, each a group and state pair.
    pub states: List<List<String>>,
}

/// The native checker's current reading. Paint observations not yet supplied by
/// the renderer are empty lists, never guessed measurements.
pub struct NativeUiFrame {
    /// Surface and host accessibility preferences.
    pub viewport: NativeUiViewport,
    /// Configured style name; empty for the default style.
    pub style: String,
    /// Contrast variant in effect.
    pub contrast: Contrast,
    /// Whether each named style event has a sound.
    pub sounds: Map<bool>,
    /// Primary, hovered and active palette colors in linear RGBA.
    pub primary: List<List<f32>>,
    /// Laid-out UI elements.
    pub elements: List<NativeUiElement>,
    /// Observed element overlaps.
    pub overlaps: List<NativeUiOverlap>,
    /// Layout and retained-command counts.
    pub stats: NativeUiStats,
    /// Draw calls reported for the frame.
    pub draws: u32,
    /// Drawn text lines.
    pub texts: List<NativeUiText>,
    /// Drawn solid and image fills.
    pub fills: List<NativeUiFill>,
    /// Accessibility focus and node reading.
    pub a11y: NativeUiA11y,
    /// Elements with declared visual states.
    pub motion: List<NativeUiMotion>,
    /// Diagnostics associated with this reading.
    pub warnings: List<String>,
}

/// What the native window's output device has played; null without a device.
pub struct NativeWindowAudio {
    /// Output device name.
    pub device: String,
    /// Device sample rate in frames per second.
    pub sampleRate: u32,
    /// Audio frames played.
    pub frames: f64,
    /// Maximum simultaneous voices.
    pub voicesPeak: f64,
    /// Commands received too late for their scheduled frame.
    pub late: f64,
    /// Commands dropped by the device link.
    pub dropped: f64,
}

/// A store library's private method and its provider-defined payload. The
/// library answers Result<WireValue> in OGWire; null is an ordinary payload value.
pub struct NativeProviderCall {
    /// Provider-defined method name.
    pub method: String,
    /// Provider-defined arguments; null without arguments.
    pub args: WireValue,
}

/// The last frame drawn by the native renderer, including its actual size.
pub struct NativeRenderFrame {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// RGBA8 rows, top first; width × height × 4 bytes.
    pub rgba: Uint8Array,
}

/// The last laid-out UI's elements, text, paint and accessibility facts for development tools. This reads retained data, never captures a frame or advances the game. Unavailable in publish builds.
pub fn inspectFrame(
    /// The world to inspect.
    world: World,
) -> Result<NativeUiFrame> {
}
