//! The engine's UI: TSX components (@origingame/engine/ui's mount) styled by Tailwind classes and the style pack, laid out and drawn over the frame, and answered to the probe (dump_ui, touch_move_to). These calls configure it and read it back.
//! Lengths are CSS pixels of the play surface (origin top left, y down), the unit of og.Input and the probe. Input is decided against the previous tick's boxes, so a scripted touch_move_to and a click agree.
//! The UI is outside the simulation hash: a control reports what the player wants through og.input.intent, and nothing the UI lays out feeds back into the simulation. GameDesc.ui registers it once; a component function runs once, and what changes is read in JSX or through accessors.
//! The UI's elements, host props, built-ins and behaviors are `og api find` entries. `og check` rejects unknown classes and impossible variants, `og inspect ui` measures layout across screens, locales and breakpoints, `og preview ui` renders contact sheets and filmstrips, and the probe's uiAct and dump_ui drive and read a running game's UI.
#![og::module(ui, core(Viewport, UiDesc, TextAlign, Insets))]

/// How the lines of a label align.
pub enum TextAlign {
    /// To the start (left).
    start,
    /// Centred.
    center,
    /// To the end (right).
    end,
}

/// Padding or margins on four sides.
pub struct Insets {
    /// The left side.
    #[og::unit(cssPx)]
    pub left: f32,
    /// The top side.
    #[og::unit(cssPx)]
    pub top: f32,
    /// The right side.
    #[og::unit(cssPx)]
    pub right: f32,
    /// The bottom side.
    #[og::unit(cssPx)]
    pub bottom: f32,
}

/// The play surface the UI lays out in, in CSS px and device pixels per CSS px.
pub struct Viewport {
    /// Its width; omitted is 1280.
    #[og::default(1280)]
    #[og::unit(cssPx)]
    pub width: f32,
    /// Its height; omitted is 720.
    #[og::default(720)]
    #[og::unit(cssPx)]
    pub height: f32,
    /// Device pixels per CSS pixel; rectangles snap to device pixels.
    #[og::default(1)]
    pub dpr: f32,
    /// The device's unsafe margins (notch, home indicator); the root pads by them, and CSS env(safe-area-inset-*) reads them with the covered region folded in (covered).
    pub safeArea: Insets,
    /// The surface's width with the browser's own controls (address bar, toolbars) shown, as CSS's small viewport: what svw, svi and svmin read; vw and dvw read width. Omitted or 0 is width (native hosts have no such controls).
    #[og::unit(cssPx)]
    #[og::optional]
    pub smallWidth: f32,
    /// Its height with the browser's controls shown (CSS svh); omitted or 0 is height.
    #[og::unit(cssPx)]
    #[og::optional]
    pub smallHeight: f32,
    /// Its width with the browser's controls hidden (CSS lvw); omitted or 0 is width.
    #[og::unit(cssPx)]
    #[og::optional]
    pub largeWidth: f32,
    /// Its height with the browser's controls hidden (CSS lvh); omitted or 0 is height.
    #[og::unit(cssPx)]
    #[og::optional]
    pub largeHeight: f32,
    /// A touch screen or another coarse pointer.
    pub coarsePointer: bool,
    /// The page prefers reduced motion (prefers-reduced-motion: reduce, from the web shell): the UI's theme only fades, whatever UiDesc.reducedMotion says. Omitted is false.
    #[og::optional]
    pub reducedMotion: bool,
    /// The page prefers more contrast (prefers-contrast: more, from the web shell): the UI's theme is the high-contrast one, whatever UiDesc.contrast says. Omitted is false.
    #[og::optional]
    pub highContrast: bool,
    /// Where the host's own control covers the surface: on a published page the web shell's round Back to the Portal, top left (about 12, 12 to 52, 52 CSS px). It is folded into the safe-area inset that costs the least surface. Empty (omitted) is none: native hosts and pages without Back.
    #[og::optional]
    pub covered: UiRect,
    /// Its size class: phone portrait or landscape, tablet, desktop.
    pub breakpoint: Breakpoint,
    /// The HUD band (read only): the safe area, where toasts lay out and the `hud` classes (`top-hud-6`, `p-hud`) place a HUD; a game drawing its own HUD reads it so it sits with them on an ultrawide. Ignored where a host passes a viewport in.
    #[og::optional]
    pub hud: UiRect,
}

/// How the UI looks: its fonts, the contrast, motion, its text and unit scales, the player's colour vision, the icon atlas, inline images, the feedback of its events and the theme's values. og.ui.configure takes it in part: a field left out keeps the value the last call gave it, null clears it.
#[og::aliases(
    "UI scale, text scale, font size, accessibility, high contrast, reduced motion, UI settings, custom font, game font, typeface, display font"
)]
#[og::desc]
pub struct UiDesc {
    /// The body font, from og.load.font; null measures text at half an em per character and draws none.
    pub font: Option<Font>,
    /// The display font; null uses the body font.
    pub displayFont: Option<Font>,
    /// The monospaced font; null uses the body font.
    pub monoFont: Option<Font>,
    /// The rounded font (levels and scores); null uses the display font, then the body font.
    pub roundedFont: Option<Font>,
    /// The title font (`font-title`: a MenuPage's heading, a title screen's name); null uses the theme's title family, a serif. A game whose headings are its body or display face names that font here, and every built-in heading follows.
    pub titleFont: Option<Font>,
    /// Fonts for other scripts (Hebrew, Devanagari, a CJK face, each fetched the first time its script shows), tried in order for text the role's font cannot draw, before the locale's own (og.i18n) and the theme's: each run of a mixed text takes the first font that has it.
    pub fallbackFonts: List<Font>,
    /// Standard or high contrast. The page's prefers-contrast: more takes high contrast too (Viewport.highContrast).
    pub contrast: Contrast,
    /// Transitions only fade; sheens stop. The page's prefers-reduced-motion turns it on too (Viewport.reducedMotion).
    pub reducedMotion: bool,
    /// The player's text size (a settings screen's slider): every text size and leading is multiplied by it and the layout grows around the text, never clipping it. 1 is the style's sizes, 1.5 the largest (a larger one lays out at 1.5).
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(2)]
    #[og::unit(ratio)]
    pub textScale: f32,
    /// The UI unit in CSS px: the TSX tree lays out in units and draws them at it, so every length grows with the surface; the probe reads boxes in surface px. 0 is auto: on a mouse or pad surface its 1080p-equivalent height over 720, 1 to 2; a touch surface keeps 1. 1 to 2 pins it.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(ratio)]
    pub unitScale: f32,
    /// The player's colour vision (a colour-blind mode): the whole frame, scene and UI, is recoloured for it after every other effect (colorVisionFilter); none (the default) draws it as it is. Viénot 1999 and Brettel 1997 simulate; Fidaner 2005's daltonisation corrects.
    pub colorVision: ColorVision,
    /// What colorVision does to the frame: correct (the default; the player's setting) or simulate (how a viewer with it sees the frame, for checking a screen).
    pub colorVisionFilter: ColorVisionFilter,
    /// The deficiency's severity, 0 to 1: 1 (the default) a dichromat's; less blends towards the frame as it is, for the commoner anomalous trichromacy.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub colorVisionStrength: f32,
    /// The icon atlas `<Icon name>` draws from; null takes the pack's icon set.
    pub icons: Option<IconAtlasDesc>,
    /// Pictures rich text draws inline by name ([img=<name>]): a portrait in a line of dialogue, an item's art in a tooltip. Any texture, not only the icon atlas's cells; each one em tall at its aspect, in its own colours.
    pub images: List<UiInlineImage>,
    /// What UI events feel and sound like, over the engine's own: a skin gives them (setSkin).
    pub feedback: List<UiFeedback>,
    /// The game's own values for the theme's names: every class that names one (the built-in controls' and the game's) draws with them. null is the engine's theme.
    pub theme: Option<UiThemeDesc>,
}

/// A game's values for names of the theme (`og api list --kind class`): a skin. The skin's parts draw with them (`bg-accent`, `rounded-control`), so one value changes every part that names it: of `colors: { accent: "#3ce6d8" }` the accent's other shades (`accent-hover`, `accent-fg`, `accent-ink`) are made too, unless given. The controls the skin has no part for draw with `layer-1`, `fg` and `focus` alone. A name the theme lacks is refused: a colour of the game's own is an arbitrary class (`bg-[#3ce6d8]`).
#[og::desc]
pub struct UiThemeDesc {
    /// Colours by name (`og api show class:color`), each a CSS colour: `#rrggbb`, `#rrggbbaa`, `rgb(60 230 216 / 0.8)`.
    pub colors: Map<String>,
    /// Corner radii by name (`og api show class:radius`), in CSS px.
    pub radius: Map<f32>,
    /// Box shadows by name (`og api show class:shadow`), as CSS `box-shadow` values.
    pub shadow: Map<String>,
    /// Inner shadows by name (`og api show class:inset-shadow`), as CSS `box-shadow` values without `inset`.
    pub insetShadow: Map<String>,
    /// Text shadows by name (`og api show class:text-shadow`), as CSS `text-shadow` values.
    pub textShadow: Map<String>,
}

/// What an event of the UI feels and sounds like: a skin's `feedback` (setSkin).
#[og::desc]
pub struct UiFeedback {
    /// The skin's part whose events it answers; empty answers those of every part that says nothing of the event.
    pub part: String,
    /// The event: `hover`, `focus`, `press`, `confirm`, `select`, `toggle`, `tab`, `back`, `open`, `close`, `error`, `touch` (a thumb comes down on an on-screen control), a node's `cue`, or one the game plays itself (og.ui.feedback). `confirm` and `back` fall back to `press`, `toggle` and `tab` to `select`, `focus` to `hover`.
    pub event: String,
    /// Its haptic pattern: tick, tap, thud, double, buzz, success, warning, error, or none for stillness. Empty leaves the engine's.
    pub haptic: String,
    /// The sounds it plays one of, by asset id, on the ui bus. Empty leaves the engine's.
    pub sounds: List<String>,
}

/// What the UI draws with, read-only: the engine's theme with the game's values (UiDesc.theme) over it, in the contrast in effect, in the design tokens' own names, and the player's settings in effect.
pub struct UiTheme {
    /// Each colour of the theme by its token name (`--color-fg` is fg), as `#rrggbb` or `#rrggbbaa`.
    pub colors: Map<String>,
    /// The corner radii by name (button, card, panel, …), in CSS pixels.
    pub radius: Map<f32>,
    /// The font sizes by name (body, caption, display-lg, …), in CSS pixels.
    pub fontSize: Map<f32>,
    /// Each font size's line height, a ratio of it.
    pub lineHeight: Map<f32>,
    /// The letter spacing by name, in em.
    pub tracking: Map<f32>,
    /// The font weights by name (regular, medium, semibold, bold, body).
    pub fontWeight: Map<f32>,
    /// The backdrop blurs by name (thin, regular, thick, lens), in CSS pixels.
    pub blur: Map<f32>,
    /// The motion durations by name (instant, fast, base, slow, spring, bounce, …: `--motion-duration-*`), in milliseconds.
    pub durations: Map<f32>,
    /// The variant in effect: high when the game asked for it or the page prefers more contrast.
    pub contrast: Contrast,
    /// Transitions only fade: the game asked for it or the page prefers reduced motion. A game's own animations read it to keep their state changes and drop their movement.
    pub reducedMotion: bool,
    /// The player's text scale in effect (UiDesc.textScale, 1 to 1.5).
    pub textScale: f32,
    /// The UI unit in effect, in CSS px (UiDesc.unitScale; auto: 1 to 2 by the surface): what the tree lays out in. A game drawing its own screen sprites beside the UI multiplies by it.
    pub unit: f32,
    /// The player's colour vision in effect (UiDesc.colorVision).
    pub colorVision: ColorVision,
    /// Whether the frame is corrected or simulated for it.
    pub colorVisionFilter: ColorVisionFilter,
    /// Its severity, 0 to 1.
    pub colorVisionStrength: f32,
}

/// Set how the UI looks (fonts, style, feedback, motion…), typically in GameDesc.start; it takes effect from the next tick. The desc is a partial: a field left out keeps the last UiDesc's value, the one an earlier call gave it, so a settings screen that configures textScale or reducedMotion keeps the style and the fonts; null clears a field to its default (`style: null` goes back to the default style). A UI left with no font at all (no font, no style with fonts, no fallback or locale font) warns: it would draw no text.
#[og::returns("Refused for a dead font or style, or a desc that is not an object.")]
pub fn configure(
    /// The world whose UI is configured.
    world: World,
    /// The fields to change; the others keep their values.
    desc: UiDesc,
) -> Result<Void> {
}

/// This tick's play surface as the UI lays out on it: the render target's size, safe area and covered region in CSS px and device pixels per CSS px, from what the host reports.
pub fn viewport(
    /// The world.
    world: World,
) -> Viewport {
}

/// The built-in UI design token values and active accessibility settings.
pub fn theme(
    /// The world.
    world: World,
) -> UiTheme {
}

/// A named attribute range in plain text for presentation stores and rich text. Offsets count Unicode scalar values, not UTF-8 bytes, JavaScript UTF-16 code units or grapheme clusters. Unknown names and properties remain game data. A character span may cover the complete Speaker: prefix, including its separator. Text is never reinterpreted as markup.
pub struct TextSpan {
    /// The span kind or role name, for example emphasis or character.
    pub name: String,
    /// Start in Unicode scalar values; an astral character counts once.
    pub position: u32,
    /// Number of Unicode scalars. Zero is a metadata marker.
    pub length: u32,
    /// Typed attribute properties: only string, finite number or boolean, never nested data or null.
    pub properties: Map<OneOf<String, OneOf<f64, bool>>>,
}

/// The play surface's size class.
pub enum Breakpoint {
    /// 1024 CSS px wide or more, the shorter side 600 or more.
    desktop,
    /// The shorter side 600 or more, under 1024 wide.
    tablet,
    /// The shorter side under 600, wider than tall.
    phoneLandscape,
    /// The shorter side under 600, taller than wide.
    phonePortrait,
}

/// A colour vision deficiency filter (UiDesc.colorVision).
pub enum ColorVision {
    /// Typical colour vision: no filter.
    none,
    /// No red-sensitive cones: reds dark, red and green confused.
    protanopia,
    /// No green-sensitive cones: red and green confused.
    deuteranopia,
    /// No blue-sensitive cones: blue and green, yellow and violet confused.
    tritanopia,
}

/// What UiDesc.colorVision does to the frame.
pub enum ColorVisionFilter {
    /// Recolours the frame so what the deficiency confuses is told apart (daltonisation).
    correct,
    /// Shows the frame as a viewer with the deficiency sees it.
    simulate,
}

/// The theme variant: high contrast remaps muted inks, fills and lines to the style's stronger ones and outlines every control (no new colour).
pub enum Contrast {
    /// The style's palette as it is.
    standard,
    /// Stronger inks, fills and edges.
    high,
}

/// A rectangle of the play surface.
pub struct UiRect {
    /// Its left edge.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Its top edge.
    #[og::unit(cssPx)]
    pub y: f32,
    /// Its width.
    #[og::unit(cssPx)]
    pub width: f32,
    /// Its height.
    #[og::unit(cssPx)]
    pub height: f32,
}

/// The icon atlas: a texture of equal cells in a grid, named in reading order, or an icon set cooked like a font (font).
#[og::desc]
pub struct IconAtlasDesc {
    /// An icon set from og.load.font (a `file.icons` naming SVGs, such as the UI kit's iconoir set): its icons are distance-field glyphs, crisp at any size and tinted by their ink, named by the set; texture, columns, rows and names are then not used.
    pub font: Option<Font>,
    /// The atlas texture, from og.load.texture.
    pub texture: Option<Texture>,
    /// Cells across.
    #[og::default(1)]
    #[og::min(1)]
    pub columns: u32,
    /// Cells down.
    #[og::default(1)]
    #[og::min(1)]
    pub rows: u32,
    /// Each cell's name, in reading order: `<Icon name>` draws a cell by its name.
    pub names: List<String>,
    /// The cells are full-colour pictures, such as item art: drawn in their own colours, as an `<img>` is, whatever the icon's `color`. false: they are masks drawn in the icon's `color`, as a CSS `mask-image` over `currentColor` is. An icon set (font) is always masks.
    pub pictures: bool,
}

/// A picture rich text draws inline by name ([img=<name>]).
#[og::desc]
pub struct UiInlineImage {
    /// The name markup gives it.
    pub name: String,
    /// The texture, from og.load.texture; null leaves the name unregistered.
    pub texture: Option<Texture>,
    /// The region drawn, [u0, v0, u1, v1] with v down; null is the whole texture.
    pub uv: Option<Array<f32, 4>>,
    /// Width over height of the region as drawn; 0 is square.
    #[og::min(0)]
    pub aspect: f32,
}

/// The primary pointer as the UI reads it this tick.
pub struct UiPointer {
    /// Its x from the surface's left.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Its y from the surface's top.
    #[og::unit(cssPx)]
    pub y: f32,
    /// It is over the surface: false for a mouse that left it, or a touch screen with no finger down.
    pub inside: bool,
    /// Its button or finger is down.
    pub down: bool,
    /// Its button or finger went down this tick: where a drag a component runs itself (an inventory's item, a card) starts.
    pub justPressed: bool,
    /// Its button or finger came up this tick: where such a drag ends.
    pub justReleased: bool,
    /// A Shift key is held (a split stack, a quick transfer, a range of a list).
    pub shift: bool,
    /// A Control key is held.
    pub ctrl: bool,
    /// An Alt (Option) key is held.
    pub alt: bool,
}

/// The primary pointer of the frame being built, without the world: for a component that hit-tests a shape it draws itself (a pie's wedges, a wheel's slices) by angle and radius rather than by rectangles. Keys and pads reach the same choices through focusable parts.
pub fn framePointer() -> UiPointer {}

/// The pointer's shape the last frame resolved (never auto): the `cursor-*` class of the TSX element the pointer is over, or of its nearest ancestor that names one, else default; none while the virtual cursor shows. The web shell sets the canvas's CSS cursor from each frame's answer (`cursor`); a native host that draws its own window reads the same answer.
pub fn frameCursor() -> Cursor {}

/// The play surface of the frame being built: og.ui.viewport without the world, for code that only builds UI.
pub fn frameViewport() -> Viewport {}

/// A retained TSX node's last painted box, in the UI units of UiEvent pointer coordinates. Null before layout, while hidden, or after removal. Reads presentation only; it never forces layout or flushes queued ops.
pub fn nodeRect(
    /// The world the node belongs to.
    world: World,
    /// The id supplied by the element's ref.
    node: u32,
) -> Option<UiRect> {
}

/// Whether the icon atlas has an icon of this name (components draw a fallback otherwise).
pub fn hasIcon(
    /// The icon's name.
    name: String,
) -> bool {
}

/// The UI's clock in seconds: frames built over the tick rate (simulation time, never the wall clock). Read it while the interface is built or a binding runs; in a press handler or a system it is 0 with a warning, and `world.resource(og.Time)` has the time.
pub fn seconds() -> f64 {}

/// The writing direction of the frame being built, `ltr` or `rtl` (og.i18n's locale sets it): code that draws its own arrows, chevrons or progress along a line mirrors them by it; layout mirrors rows and insets itself.
pub fn frameDirection() -> String {}

/// The built-in UI design token values and active accessibility settings of the frame being built.
pub fn frameTheme() -> UiTheme {}

/// A pad's virtual cursor. The zero value moves at 900 units a second, takes a quarter second from a fine start to full speed, has a half-strength magnet and scrolls 1200 units a second.
#[og::desc]
pub struct VirtualCursorDesc {
    /// Units a second at full tilt; 0 is 900.
    #[og::min(0)]
    #[og::unit(cssPx)]
    pub speed: f32,
    /// How long a held stick takes from a third of its speed to all of it, for fine aim first; 0 is 250, negative is none.
    #[og::unit(ms)]
    pub accelMs: f32,
    /// 0 to 1: how much it slows over a control and, once the stick rests, pulls to the control's centre; 0 takes the style's motion magnet (the design language's timing table: 0.5), negative is none.
    #[og::max(1)]
    pub magnet: f32,
    /// Units a second the right stick scrolls under it at full tilt; 0 is 1200, negative leaves the right stick to the game.
    #[og::unit(cssPx)]
    pub scroll: f32,
}

/// A pad's virtual cursor, for a screen built for the pointer (a map, a shop grid, a strategy HUD) played on a pad: pad 0's left stick moves it instead of the focus, slowing and sticking over controls; its A presses where it points as the mouse's button does (drags, sliders and long presses work); its right stick scrolls under it. The style draws it and the system cursor hides (og.ui.frameCursor answers none). The real pointer moving hides it and the stick shows it again. Declare it every tick the screen shows; it takes effect from the next tick. Null turns it off.
pub fn setVirtualCursor(
    /// How it moves; null is none.
    desc: Option<VirtualCursorDesc>,
) {
}

/// Where a pad's virtual cursor is.
pub struct VirtualCursor {
    /// Its x, from the surface's left.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Its y, from the surface's top.
    #[og::unit(cssPx)]
    pub y: f32,
    /// It is shown: the stick moved it since the real pointer last moved.
    pub shown: bool,
}

/// The virtual cursor as the last frame left it; null when none is declared.
pub fn virtualCursor() -> Option<VirtualCursor> {}

/// Play a UI event's feedback: the skin's for it (UiDesc.feedback with no part), else the engine's (confirm and back fall back to press), one of its clips at random with volume and pitch from its ranges, and the event's haptic pattern at the player's strength (setHaptics). Events with a haptic: press, select, cancel, back, tab, toggleOn, toggleOff, sliderTick, confirm, notification, warning, error, success, reward and revealUncommon to revealMythic. Choices use UI state and replay deterministically. An event the pack gives no sound and no haptic plays nothing.
pub fn feedback(
    /// The event's name.
    event: String,
    /// A rising cascade's step, 0 to 1, walking the set's pitch range up (a counter's ticks); below 0 picks the pitch at random.
    rise: f32,
) {
}

/// The player's haptic strength (a settings screen's vibration slider or switch): 0 turns the UI's haptics off, 1 (the default) plays the style's patterns as set; between scales them. The web shell rumbles the gamepad and vibrates a phone; the native host rumbles its pad.
pub fn setHaptics(
    /// 0 to 1 (clamped).
    intensity: f32,
) {
}

/// Frames the UI has built: its clock, for animations by the tick.
pub fn tick() -> u32 {}

/// Lay the UI out for another play surface (a phone in portrait at 3x, a notch) until cleared with null: for a playtest that plays on a phone. Render at width x dpr by height x dpr (`og run --size`). A screenshot of a phone needs no playtest: `og preview ui --screen 'playing=<commands>' --breakpoints phoneLandscape` plays to the moment and draws it as a phone with its touch controls.
pub fn previewViewport(
    /// The world.
    world: World,
    /// The surface to lay out for; null returns to the host's.
    viewport: Option<Viewport>,
) {
}

/// A loaded custom UI material and its explicit parameter overrides.
pub struct UiMaterialBinding {
    /// A loaded UiMaterial handle.
    pub shader: UiMaterial,
    /// Named finite scalars or vectors; omitted parameters use tuned defaults.
    #[og::optional]
    pub params: Map<OneOf<f64, List<f64>>>,
}

/// Scroll viewport and content extents, in CSS pixels.
pub struct UiScrollExtents {
    /// Viewport width.
    pub width: f32,
    /// Viewport height.
    pub height: f32,
    /// Content width.
    pub contentWidth: f32,
    /// Content height.
    pub contentHeight: f32,
}
