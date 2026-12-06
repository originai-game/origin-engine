//! The engine's UI: TSX components (@origingame/engine/ui's mount) styled by Tailwind classes and the style pack, laid out and drawn over the frame, and answered to the probe (dump_ui, touch_move_to). These calls configure it and read it back.
//! Lengths are CSS pixels of the play surface (origin top left, y down), the unit of og.Input and the probe. Input is decided against the previous tick's boxes, so a scripted touch_move_to and a click agree.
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
    /// The HUD band (read only): the safe area, where toasts lay out and a HUD document's CSS env(-og-hud-inset-*) places it; a game drawing its own HUD reads it so it sits with them on an ultrawide. Ignored where a host passes a viewport in.
    #[og::optional]
    pub hud: UiRect,
}

/// How the UI looks: its fonts, the contrast, the seed colours its palette is derived from, motion, transparency, the icon atlas, the style and the sounds. og.ui.configure takes it in part: a field left out keeps the value the last call (or project.ts's `ui`, configured before GameDesc.start) gave it, null clears it.
#[og::aliases(
    "UI scale, text scale, font size, accessibility, high contrast, reduced motion, UI settings"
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
    /// Fonts for other scripts (Hebrew, Devanagari, a CJK face, each fetched the first time its script shows), tried in order after the locale's (og.i18n) for text the role's font cannot draw: each run of a mixed text takes the first font that has it.
    pub fallbackFonts: List<Font>,
    /// Standard or high contrast. The page's prefers-contrast: more takes high contrast too (Viewport.highContrast).
    pub contrast: Contrast,
    /// The seed colours the whole palette is derived from, over the style's (docs/ui.md §3.1): a faction's or the time of day's, given again at run time to restyle the whole UI. Given whole: a seed left out takes the style's. null keeps the style's seeds.
    pub seeds: Option<UiSeeds>,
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
    /// The icon atlas a document's `<og-icon>` draws from; null takes the style's.
    pub icons: Option<IconAtlasDesc>,
    /// Pictures rich text draws inline by name ([img=<name>]): a portrait in a line of dialogue, an item's art in a tooltip. Any texture, not only the icon atlas's cells; each one em tall at its aspect, in its own colours.
    pub images: List<UiInlineImage>,
    /// A UI style from og.load.style: its palette, radii, type ramp, fonts, icons, slots, motion and sounds replace the default style (fonts, icons and a primary colour given here still win); null is the default style, the design language the engine shares with origin-agent.
    pub style: Option<Style>,
    /// A UI layout from og.load.layout: declarative screen arrangements, HUD docking slots, touch clearance, ultrawide cap, density and breakpoint overrides laid over the style's layout and engine defaults; null clears back to the style's layout.
    pub layout: Option<Layout>,
    /// Sounds for UI events (they win over the style's).
    pub sounds: Option<UiSounds>,
}

/// Target control and spacing density resolved from the active UI layout and style pack.
pub enum UiDensity {
    /// Follow the viewport and pointer class.
    auto,
    /// Tighter control heights and margins.
    compact,
    /// Generous spacing for menus and desktop reading.
    comfortable,
    /// 44-point touch-friendly hit targets.
    touch,
    /// Gamepad-oriented generous spacing.
    pad,
}

/// Semantic docking region inside a HudStage or anchor for a HudRegion.
pub enum UiHudZone {
    /// Top-leading corner of the HUD band.
    #[og::name("top-start")]
    topStart,
    /// Top-centre edge of the HUD band.
    #[og::name("top-center")]
    topCenter,
    /// Top-trailing corner of the HUD band.
    #[og::name("top-end")]
    topEnd,
    /// Middle-leading edge of the HUD band.
    #[og::name("center-start")]
    centerStart,
    /// Centre of the HUD band (interaction prompts, crosshairs).
    center,
    /// Middle-trailing edge of the HUD band.
    #[og::name("center-end")]
    centerEnd,
    /// Bottom-leading corner of the HUD band.
    #[og::name("bottom-start")]
    bottomStart,
    /// Bottom-centre edge of the HUD band.
    #[og::name("bottom-center")]
    bottomCenter,
    /// Bottom-trailing corner of the HUD band.
    #[og::name("bottom-end")]
    bottomEnd,
    /// Free-floating layer inside the HUD band.
    floating,
}

/// How bottom HUD slots clear on-screen touch controls on coarse-pointer surfaces.
pub enum UiTouchClearance {
    /// Bottom corner slots sit in a dedicated row above the touch band.
    stack,
    /// Bottom slots gain extra bottom padding above the touch band.
    inset,
    /// Touch controls overlay without shifting bottom HUD slots.
    overlay,
}

/// Cross-axis alignment inside a HUD zone or screen region.
pub enum UiLayoutAlign {
    /// Align to the leading edge.
    start,
    /// Centre along the cross axis.
    center,
    /// Align to the trailing edge.
    end,
    /// Stretch to fill the cross axis.
    stretch,
}

/// Stacking direction inside a HUD slot or zone.
pub enum UiFlowDirection {
    /// Lay children out horizontally.
    row,
    /// Stack children vertically.
    column,
}

/// Spatial arrangement of a ScreenStage.
pub enum UiScreenArrangement {
    /// Leading rail anchored to the start edge with optional trailing aside.
    #[og::name("rail-start")]
    railStart,
    /// Trailing rail anchored to the end edge with optional leading aside.
    #[og::name("rail-end")]
    railEnd,
    /// Centred single column bounded by measure.
    center,
    /// Two-column split (main and aside).
    split,
    /// Bottom-anchored stack (portrait menus, loading footers).
    #[og::name("bottom-stack")]
    bottomStack,
    /// Full-width bottom sheet anchored to the bottom edge.
    sheet,
}

/// Primary column width cap for a ScreenStage.
pub enum UiLayoutMeasure {
    /// Extra-narrow rail (about 20 rem).
    xs,
    /// Narrow rail (about 26 rem).
    sm,
    /// Medium column (about 34 rem).
    md,
    /// Wide column (about 48 rem).
    lg,
    /// Extra-wide stage (about 64 rem).
    xl,
    /// Full HUD band width.
    full,
}

/// Resolved placement and presentation rules for one named HUD slot at the active breakpoint.
pub struct UiHudSlot {
    /// Semantic docking zone.
    pub zone: UiHudZone,
    /// Ordering inside the docking zone (ascending).
    pub order: i32,
    /// Gap between items inside the slot, in CSS px.
    #[og::unit(cssPx)]
    pub gap: f32,
    /// Cross-axis alignment.
    pub align: UiLayoutAlign,
    /// Stacking direction.
    pub direction: UiFlowDirection,
    /// Compact presentation requested for the active breakpoint.
    pub compact: bool,
    /// Uniform visual scale multiplier.
    pub scale: f32,
    /// Opacity multiplier, 0 to 1.
    pub opacity: f32,
    /// Whether the slot is hidden at the active breakpoint.
    pub hidden: bool,
}

/// Resolved HUD band topology at the active breakpoint.
pub struct UiHudLayout {
    /// Maximum HUD aspect ratio on ultrawide screens; 0 disables capping.
    pub maxAspect: f32,
    /// Outer safe margin inside the HUD band, in CSS px.
    #[og::unit(cssPx)]
    pub margin: f32,
    /// Default gap between HUD items, in CSS px.
    #[og::unit(cssPx)]
    pub gap: f32,
    /// How bottom HUD slots clear on-screen touch controls.
    pub touchClearance: UiTouchClearance,
    /// Resolved named HUD slots (`vitals`, `minimap`, `abilities`, `ammo`, …).
    pub slots: Map<UiHudSlot>,
}

/// Resolved ScreenStage layout rule for one screen role at the active breakpoint.
pub struct UiScreenRule {
    /// Spatial arrangement.
    pub arrangement: UiScreenArrangement,
    /// Width cap for the primary content column.
    pub measure: UiLayoutMeasure,
    /// Stage outer padding, in CSS px.
    #[og::unit(cssPx)]
    pub padding: f32,
    /// Gap between stage sections, in CSS px.
    #[og::unit(cssPx)]
    pub gap: f32,
    /// Whether the secondary aside rail is shown at the active breakpoint.
    pub showAside: bool,
    /// Whether the in-flow footer bar is shown at the active breakpoint.
    pub showFooter: bool,
}

/// Resolved declarative UI layout for the active viewport size class (engine defaults → active style pack's layout → configured layout).
pub struct UiLayout {
    /// Active layout asset ID, or empty for engine/pack defaults.
    pub id: String,
    /// Resolved control and spacing density.
    pub density: UiDensity,
    /// Resolved HUD topology and docking slots.
    pub hud: UiHudLayout,
    /// Resolved screen stage rules by screen role (`main-menu`, `pause`, `settings`, …).
    pub screens: Map<UiScreenRule>,
}

/// The colours a UI palette is derived from (packages/design/tokens/seed.css): every ground, ink, accent, state, status and team colour follows them, the palette keeping its text and team inks at 4.5:1, its focus ring and rims at 3:1 and teams 1 to 6 apart under every colour vision whatever they are. Each a linear RGB colour (`color.fromHex(0xc8102e)` for a hex or CSS colour); a seed left out or null takes the style's.
#[og::aliases(
    "seed colour, brand colour, accent colour, palette, retint, faction colour, primary colour"
)]
#[og::desc]
pub struct UiSeeds {
    /// The brand: the primary fill, its hover and pressed tones, its soft wash and the ink on it.
    pub primary: Option<Color>,
    /// The second accent: the highlight ink (emphasised text, a badge, the current tab), the accent role and the focus ring. The style's, which by default follows primary.
    pub accent: Option<Color>,
    /// The tint of the grounds, surfaces, lines, fills and inks: its hue, its chroma up to 0.04 (OKLCH). The style's, which by default is primary's hue at chroma up to 0.012.
    pub neutral: Option<Color>,
    /// The danger hue (errors, damage, a destructive button).
    pub danger: Option<Color>,
    /// The warning hue.
    pub warn: Option<Color>,
    /// The success hue (the ok state, healing).
    pub success: Option<Color>,
    /// The information hue.
    pub info: Option<Color>,
    /// Picks the first team (`--team1` to `--team8`): of six colours every colour vision tells apart (vermilion, yellow, bluish green, blue, violet, reddish purple), the one nearest its hue; teams 2 to 6 follow in Okabe-Ito order, 7 and 8 are fixed.
    pub team: Option<Color>,
}

/// Sounds the UI plays through og-audio (the ui bus) on its events; null is silent.
#[og::desc]
pub struct UiSounds {
    /// The pointer comes over a control.
    pub hover: Option<Sound>,
    /// Keyboard or gamepad focus moves to a control; null plays `hover`'s.
    pub focus: Option<Sound>,
    /// A control is pressed: by the pointer, Enter, Space or the gamepad's A.
    pub press: Option<Sound>,
    /// A dialog opens.
    pub open: Option<Sound>,
    /// A dialog closes.
    pub close: Option<Sound>,
    /// A success toast.
    pub success: Option<Sound>,
    /// A refused press or a danger toast.
    pub error: Option<Sound>,
}

/// What the UI draws with, read-only: the style pack's theme (the default pack with the game's over it) in the contrast in effect, in the design tokens' own names, and the player's settings in effect.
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
    /// The configured style's name; empty for the default style.
    pub style: String,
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

/// Set how the UI looks (fonts, style, sounds, motion…), typically in GameDesc.start; it takes effect from the next tick. The desc is a partial: a field left out keeps the last UiDesc's value, the one an earlier call or project.ts's `ui` gave it, so a settings screen that configures sounds or reducedMotion keeps the style and the fonts; null clears a field to its default (`style: null` goes back to the default style). A UI left with no font at all (no font, no style with fonts, no fallback or locale font) warns: it would draw no text.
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

/// The style values the UI draws with.
pub fn theme(
    /// The world.
    world: World,
) -> UiTheme {
}

/// The resolved UI layout (screen arrangements, HUD docking slots, touch clearance, density) for this tick's viewport.
pub fn layout(
    /// The world.
    world: World,
) -> UiLayout {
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
    /// Each cell's name, in reading order: a document's `<og-icon>` draws a cell by its name.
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

/// The UI's clock in seconds: frames built over the tick rate (simulation time, never the wall clock).
pub fn seconds() -> f64 {}

/// The writing direction of the frame being built, `ltr` or `rtl` (og.i18n's locale sets it): code that draws its own arrows, chevrons or progress along a line mirrors them by it; layout mirrors rows and insets itself.
pub fn frameDirection() -> String {}

/// The style values of the frame being built: og.ui.theme without the world, for code that only builds UI (the components and patterns).
pub fn frameTheme() -> UiTheme {}

/// The resolved UI layout of the frame being built: og.ui.layout without the world, for ScreenStage, HudStage and layout hooks.
pub fn frameLayout() -> UiLayout {}

/// A pad's virtual cursor (docs/ui.md §2.1). The zero value moves at 900 units a second, takes a quarter second from a fine start to full speed, has a half-strength magnet and scrolls 1200 units a second.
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

/// Play a UI event's feedback (docs/ui.md §3.1): the style pack's pack-wide sound for it (pack.json `sounds`, or og.ui.configure's; confirm and back fall back to press), one of its clips at random with volume and pitch from its ranges, and the event's haptic pattern at the player's strength (setHaptics). Events with a haptic: press, select, cancel, back, tab, toggleOn, toggleOff, sliderTick, confirm, notification, warning, error, success, reward and revealUncommon to revealMythic. Choices use UI state and replay deterministically. An event the pack gives no sound and no haptic plays nothing.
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

/// Lay the UI out for another play surface (a phone in portrait at 3x, a notch) until cleared with null: for headless previews and playtests of responsive layouts. Render at width x dpr by height x dpr (`og run --size`).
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
