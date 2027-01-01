//! Pure objective UI facts for `og probe ui_facts`, `og inspect ui`, and `ui-check` v2 (`Seam 5`).
//! Contains zero taste judgments and zero `fixHint` strings (derived outside the engine).
#![og::module(uifacts, visibility = internal)]

/// Query parameters for `og probe ui_facts` and `og inspect ui`.
pub struct UiFactsParams {
    /// Include laid-out retained elements (`true` by default).
    pub includeElements: bool,
    /// Include per-line text layout & truncation facts (`true` by default).
    pub includeTextLines: bool,
    /// Include per-element state/motion facts (`false` by default in probe, `true` in inspect).
    pub includeMotion: bool,
}

/// Authored text overflow policy on a retained UI text element.
pub enum UiTextOverflowPolicy {
    /// Normal word wrapping.
    wrap,
    /// Hard clip at box boundary.
    clip,
    /// Truncate with trailing ellipsis.
    ellipsis,
    /// Shrink font size to fit container (`text-fit`).
    fitShrink,
}

/// Scroll container geometry and offset facts in CSS pixels.
pub struct UiScrollFact {
    /// Element tree path.
    pub path: String,
    /// Viewport rectangle `[x, y, w, h]` in CSS pixels.
    pub rect: List<f32>,
    /// Horizontal scroll offset in CSS pixels.
    pub offsetX: f32,
    /// Vertical scroll offset in CSS pixels.
    pub offsetY: f32,
    /// Scroll viewport width in CSS pixels.
    pub viewWidth: f32,
    /// Scroll viewport height in CSS pixels.
    pub viewHeight: f32,
    /// Scroll content width in CSS pixels.
    pub contentWidth: f32,
    /// Scroll content height in CSS pixels.
    pub contentHeight: f32,
}

/// Pure factual observation of one retained UI element.
pub struct UiElementFact {
    /// Retained op node id.
    pub id: u32,
    /// Parent op node id (`0` at mount root).
    pub parent: u32,
    /// Its path as dump_ui gives it: the ids from the mount root down, slash-separated, each an element's agentId, else its op id.
    pub path: String,
    /// Retained host element tag.
    pub tag: UiHostTag,
    /// Mount layer name (`hud`, `menu`, `modal`, `popover`, `toast`, `tooltip`, `system`).
    pub layer: String,
    /// True when this element establishes a modal dialog barrier.
    pub modal: bool,
    /// Nesting depth of active modal barriers (`0` = base screen).
    pub modalDepth: u32,
    /// Accessibility role; empty if presentational.
    pub role: String,
    /// Accessible name.
    pub name: String,
    /// Explicit `agentId` attribute, if set.
    pub agentId: String,
    /// Laid-out border box `[x, y, w, h]` in CSS pixels.
    pub rect: List<f32>,
    /// Post-transform screen bounds `[x0, y0, x1, y1]` in CSS pixels.
    pub bounds: List<f32>,
    /// Clipped visible screen bounds `[x0, y0, x1, y1]` in CSS pixels.
    pub visible: List<f32>,
    /// Ancestor clip rectangle `[x0, y0, x1, y1]` in CSS pixels, if clipped.
    pub clip: Option<List<f32>>,
    /// True when ancestor clips reduce the visible area.
    pub clipped: bool,
    /// True when inside a scrollable container.
    pub scrollable: bool,
    /// True when participating in normal layout flow.
    pub inFlow: bool,
    /// True when `data-og-overlap` permits overlap.
    pub allowOverlap: bool,
    /// The opening of a painted picture this is (`Opening`'s name); empty for none.
    pub opening: String,
    /// True when the element draws visible ink, fill, border, image, icon, line, or effect.
    pub isVisual: bool,
    /// True when it or something in it draws: false for a zone that only takes touches.
    pub draws: bool,
    /// True when this element is a touch control zone.
    pub isTouchControl: bool,
    /// True when its `tabIndex` is negative: a pointer's own control, which keys and a pad pass by.
    pub pointerOnly: bool,
    /// True when a finger reaches it 44 CSS px square at the least, however small it is drawn.
    pub grows: bool,
    /// True when interactive hover/press visual feedback is declared.
    pub hasInteractiveFeedback: bool,
    /// True when a tooltip or description is attached.
    pub hasTooltip: bool,
    /// True when interaction is disabled.
    pub disabled: bool,
    /// True when keyboard/gamepad focus can land here.
    pub focusable: bool,
    /// True when currently holding keyboard/gamepad focus.
    pub focused: bool,
    /// Active accessibility and visual states.
    pub states: List<String>,
    /// Occluding higher-layer non-ancestor path or `"shell:covered"`, if occluded.
    pub occludedBy: Option<String>,
    /// Authored text overflow policy.
    pub textOverflow: UiTextOverflowPolicy,
    /// Authored source text before layout/truncation.
    pub textRaw: String,
}

/// Per-line laid-out text fact derived from `og-text` layout (`Leaf::laid()`).
pub struct UiTextLineFact {
    /// Emitting element path.
    pub sourcePath: String,
    /// Zero-based line index within the element.
    pub lineIndex: u32,
    /// Authored source text.
    pub sourceText: String,
    /// Actually laid-out text string (including trailing ellipsis when truncated).
    pub laidText: String,
    /// True when layout truncated text (e.g. ellipsis or line-clamp).
    pub truncated: bool,
    /// Unclipped overflow past element box `[overflowX, overflowY]` in CSS pixels.
    pub overflowUnclipped: List<f32>,
    /// Words broken mid-word where UAX #14 had no break opportunity.
    pub brokenWords: List<String>,
    /// Authored base font size in CSS pixels.
    pub baseFontSize: f32,
    /// Actual drawn font size in CSS pixels (after `text-fit` scaling).
    pub drawnFontSize: f32,
    /// Line bounding box `[x, y, w, h]` in CSS pixels.
    pub bounds: List<f32>,
    /// Effective clip rectangle `[x, y, w, h]` in CSS pixels.
    pub clip: List<f32>,
    /// Ink colour as sRGB8 `[r, g, b, a]` (0..=255).
    pub inkSrgb: List<u32>,
    /// Optional glyph halo `[r, g, b, a, reachPx]`.
    pub halo: Option<List<f32>>,
    /// Analytic WCAG contrast ratio against known opaque UI fills; null over 3D/transparent scene.
    pub contrastRatio: Option<f32>,
}

/// Real per-frame retained UI performance and layout statistics.
pub struct UiFrameStats {
    /// Total live retained elements.
    pub elements: u32,
    /// Ops applied during the latest commit.
    pub opsApplied: u32,
    /// Nodes laid out during the latest frame.
    pub laidOutNodes: u32,
    /// Number of layout passes executed.
    pub layoutPasses: u32,
    /// Total paint quads emitted.
    pub paintQuads: u32,
    /// True when the frame used the zero-copy `retable()` fast path.
    pub retabled: bool,
    /// Number of composited filter/group layers.
    pub filterLayers: u32,
    /// Number of glyph atlas pages active.
    pub atlasPages: u32,
    /// Total UI frame presentation time in milliseconds.
    pub frameMs: f32,
    /// Layout solve time in milliseconds.
    pub layoutMs: f32,
}

/// Per-element state and transition presence facts.
pub struct UiMotionFact {
    /// Element tree path.
    pub path: String,
    /// Currently active states on the element.
    pub activeStates: List<String>,
    /// States tracked by the element's style rules.
    pub trackedStates: List<String>,
    /// True when a `starting:` enter transition is declared.
    pub hasEnter: bool,
    /// True when an `exit:` leave transition is declared.
    pub hasExit: bool,
    /// True while finite animations or transitions are still settling.
    pub settling: bool,
}

/// Unified pure-fact UI observation snapshot (`og probe ui_facts`, `og inspect ui`, `ui-check` v2).
pub struct UiFacts {
    /// Simulation tick when captured.
    pub tick: f64,
    /// Surface viewport and host accessibility preferences.
    pub viewport: NativeUiViewport,
    /// Active style name; empty for the default style.
    pub style: String,
    /// Active contrast mode (`"standard"` or `"high"`).
    pub contrast: String,
    /// Whether each named UI event has a sound configured.
    pub sounds: Map<bool>,
    /// Active pack primary/accent swatches in linear RGBA.
    pub primarySwatches: List<List<f32>>,
    /// Laid-out elements (empty when `includeElements` is false).
    pub elements: List<UiElementFact>,
    /// Laid-out text lines (empty when `includeTextLines` is false).
    pub textLines: List<UiTextLineFact>,
    /// Observed element overlaps.
    pub overlaps: List<NativeUiOverlap>,
    /// Drawn solid/gradient/image fills (`>= 8x8` CSS px).
    pub fills: List<NativeUiFill>,
    /// Scroll container geometry facts.
    pub scrolls: List<UiScrollFact>,
    /// Accessibility focus and node snapshot.
    pub a11y: NativeUiA11y,
    /// Per-element motion facts (empty when `includeMotion` is false).
    pub motion: List<UiMotionFact>,
    /// Real retained UI frame statistics.
    pub stats: UiFrameStats,
    /// Pure geometric/layout warnings (e.g. elements laid out past screen).
    pub warnings: List<String>,
}
