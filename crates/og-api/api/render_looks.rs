#![og::part(render)]

/// A colour palette for Stylise.palette, from og.load.palette (a `.hex` or GIMP `.gpl` file of up to 256 colours).
#[og::handle]
pub struct Palette;

/// A cooked file.look TypeScript declaration loaded by canonical content ID: the frame's whole art direction as data, applied with og.render.applyLook.
#[og::handle]
pub struct Look;

/// A Palette handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = Palette)]
pub struct Palette;

/// A Look handle field (0 is none): a look og.load.look answered, kept for og.render.applyLook.
#[og::column(array = Uint32Array, stride = 2, value = Look)]
pub struct Look;

/// The threshold pattern Stylise.dither spreads the steps of posterize and palette with.
pub enum DitherPattern {
    /// No dither: every pixel rounds to its nearest step or colour, in flat bands.
    none,
    /// Ordered dither by a 2 by 2 Bayer matrix: the coarsest checker, as on early handhelds.
    bayer2,
    /// Ordered dither by a 4 by 4 Bayer matrix: the cross-hatched ramps of 8- and 16-bit art.
    bayer4,
    /// Ordered dither by an 8 by 8 Bayer matrix: finer ramps with 64 levels between two colours.
    bayer8,
    /// Blue noise: an even grain without a visible grid (a 64 by 64 void-and-cluster tile the engine ships, repeated), fixed per pixel so a still frame does not crawl.
    blueNoise,
    /// Interleaved gradient noise: computed per pixel without a texture; a finer diagonal structure than blueNoise up close.
    interleavedGradient,
}

/// A DitherPattern field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = DitherPattern)]
pub struct DitherPattern;

/// A made surface MaterialStyle.surface lays on every lit material: the hand-made materials of the shape styles, drawn by the material's shading itself (its normal, its colour and how it takes the light) in each mesh's own space, so a moving object carries it.
pub enum MaterialSurface {
    /// No surface: each material as declared.
    none,
    /// Modelling clay: soft lumps and thumb-pressed dimples bend the normal, the light wraps past the terminator as through a soft body and warms there, and the surface stays matte (roughness at least 0.75).
    clay,
    /// Paper and card: a fibre grain darkens and lifts the colour in fine streaks and bends the normal so lit faces catch it, the light wraps a little as through a sheet, and the surface is fully rough.
    paper,
    /// Toy plastic or painted wood: a satin sheen (roughness held between 0.3 and 0.45, no metal), a soft wrap of the light and a faint moulding ripple, so pieces read as small and handled.
    plastic,
}

/// A MaterialSurface field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = MaterialSurface)]
pub struct MaterialSurface;

/// Where MaterialStyle's outlines lie against an object's silhouette (MaterialStyle.outlinePlace).
pub enum OutlinePlace {
    /// On the object's own edge pixels, inside its silhouette: its size is unchanged.
    inside,
    /// On the pixels round the object (a jump flood finds each pixel's nearest outlined silhouette), so the shape keeps its own pixels whole and a far character is not blacked out by its own line; round at the corners and anti-aliased at any width.
    outside,
    /// Centred on the silhouette: half the width inside, half outside.
    both,
}

/// An OutlinePlace field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = OutlinePlace)]
pub struct OutlinePlace;

/// Where Stylise lays a pattern (the paint canvas, the hatching, the halftone).
pub enum StyliseSpace {
    /// Over the frame in logical pixels, as a print or a sheet of paper over the screen: the pattern stays put while the camera moves and the scene slides under it.
    screen,
    /// On the surfaces, through the depth-normal prepass's position and normal (three world planes blended by the normal): the pattern sticks to the scene as the camera moves and wraps round forms. The frame runs the prepass.
    surface,
    /// As surface, but in each mesh instance's own space (three planes blended by the instance's normal, in metres along its axes): a moving, turning, scaled or skinned object carries its pattern. Terrain, scattered copies and shader-moved vertices keep the world pattern. It adds an object pass.
    object,
}

/// A StyliseSpace field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = StyliseSpace)]
pub struct StyliseSpace;

/// How Stylise.posterize steps a colour.
pub enum PosterizeMode {
    /// Each display channel rounded to its own step, the classic posterize: a colour off the grey axis can change hue as light moves it across one channel's step before the others.
    channel,
    /// The colour's value (its largest channel) and its tint (the channels over that value) stepped apart, each to posterize's steps: a change of light, exposure or mood moves a colour's value and never its hue, so a near-grey stays grey and a gradient of one hue stays that hue.
    tone,
}

/// A PosterizeMode field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = PosterizeMode)]
pub struct PosterizeMode;

/// How Stylise.halftone inks the frame.
pub enum HalftoneMode {
    /// One ink (halftoneColor) on paper: dots larger where the image is darker.
    ink,
    /// Four-colour process print, as comics were printed: the colour split into cyan, magenta, yellow and black (grey component replacement), each a dot screen at its classic angle from halftoneAngle, the inks multiplied on white paper.
    cmyk,
}

/// A HalftoneMode field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = HalftoneMode)]
pub struct HalftoneMode;

/// Which tones Stylise.halftone prints on.
pub enum HalftoneRegion {
    /// Every tone.
    all,
    /// The shade only: Ben-Day dots in the shadows while lit tones keep their colour (Hi-Fi Rush, Spider-Verse).
    shade,
    /// The highlights only.
    highlight,
    /// Where the sun does not reach toon surfaces and the terrain, whatever the tone there: a dark door in the sun stays clear. Round dots of one size, flat on the picture, each the surface's own colour times halftoneColor; they stand still as the camera moves. StandardMaterialDesc.paintDetail 1 keeps a material clear of them, as a building's doors are; so is whatever is seen through glass.
    shadow,
}

/// A HalftoneRegion field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = HalftoneRegion)]
pub struct HalftoneRegion;

/// Stylisation primitives that move the frame away from the photographic: a pixel art grid, fewer tones or a fixed palette through a dither, halftone dots, cross-hatching, paint and watercolour, ink lines on tonal edges, colour bands by depth, and early 3D's vertex snapping, affine textures and coarse depth. Every primitive is off at its zero value (0, false, none) and then costs nothing. RenderCapabilities.stylise names the primitives this renderer draws; a field it does not name is carried and read back but not drawn. Read after each tick; it never feeds back into the simulation.
#[og::resource]
pub struct Stylise {
    #[og::group("Pixel grid")]
    /// Pixel art resolution in rows. The width follows the screen aspect. Use pixelHeight: 240 for a 240-line scene with a native-resolution HUD; 0 renders at output resolution.
    #[og::min(0)]
    #[og::max(2160)]
    pub pixelHeight: u32,
    /// Fullscreen pixel art: 0 fills the screen without borders using nearest filtering. At fractional scales texels can differ by one screen pixel. For uniform square pixels set an integer scale (e.g. 3), capped at the largest that fits, centred with Camera.background around it.
    #[og::min(0)]
    #[og::max(16)]
    pub pixelUpscale: u32,
    /// Snap the camera, world sprites and sprite particles to the logical pixel grid, so a moving orthographic camera scrolls by whole pixels and sprites in a 3D world keep their edges (pixel sprites in 3D sets).
    #[og::default(true)]
    pub pixelSnap: bool,
    #[og::group("Tones and palette")]
    /// Tones per colour channel after tone mapping (2 to 64): smooth gradients become flat steps; 0 is off.
    #[og::min(0)]
    #[og::max(64)]
    pub posterize: u32,
    /// How posterize steps a colour: each channel apart (channel), or its value and its tint apart so light never changes its hue (tone).
    pub posterizeMode: PosterizeMode,
    /// Quantise every pixel to the nearest colour of this palette (og.load.palette), measured in a perceptual space after posterize; 0 is none.
    pub palette: Palette,
    /// How the steps of posterize and palette are mixed: none rounds every pixel, an ordered or blue-noise pattern alternates the two nearest steps in proportion.
    pub dither: DitherPattern,
    /// The dither's amplitude in steps: 1 spreads exactly one step, less keeps flatter bands.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub ditherStrength: f32,
    /// The size of one dither cell in logical pixels.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(8)]
    pub ditherScale: u32,
    #[og::group("Halftone")]
    /// Halftone print: tones become dots on a rotated grid, larger where the image is darker; 0 is off, 1 dots only.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub halftone: f32,
    /// The dot grid's pitch in logical pixels.
    #[og::default(6)]
    #[og::min(2)]
    #[og::max(64)]
    pub halftoneSize: f32,
    /// The dot grid's angle.
    #[og::default(45)]
    #[og::unit(deg)]
    pub halftoneAngle: f32,
    /// The ink of the dots (linear).
    #[og::default(0.02, 0.02, 0.03)]
    pub halftoneColor: Color,
    /// Where the dots lie: screen, a grid over the frame; surface, grids on the surfaces that stay on them as the camera moves and wrap round forms (halftoneSize is then about the pitch in pixels where they lie); object, the same grids in each instance's own space, so a moving object carries its dots.
    pub halftoneSpace: StyliseSpace,
    #[og::group("Hatching")]
    /// Pencil or ink cross-hatching from a tonal art map: darker tones add strokes in more directions over a paper-light ground, each set thinning and fading in from clean paper at its tone; 0 is off, 1 strokes only.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub hatching: f32,
    /// The spacing of hatch lines in logical pixels.
    #[og::default(6)]
    #[og::min(2)]
    #[og::max(64)]
    pub hatchingScale: f32,
    /// How many tones the hatching distinguishes, each adding one stroke direction or density (1 to 6).
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(6)]
    pub hatchingLevels: u32,
    /// The direction of the first stroke set.
    #[og::default(45)]
    #[og::unit(deg)]
    pub hatchingAngle: f32,
    /// The stroke colour (linear): graphite, sepia or ink.
    #[og::default(0.04, 0.035, 0.03)]
    pub hatchingColor: Color,
    /// The paper the strokes lie on (linear): one-ink hatching lifts the ground's light tones towards it, and under hatchingKeepColor the wash lies on the paper's colour at the wash's own lightness (a cream sketchbook, a grey card, a blue print); white keeps the frame's own.
    #[og::default(1, 1, 1)]
    pub hatchingPaper: Color,
    /// Where the strokes lie: screen, stripes over the frame that follow the tone alone; surface, strokes on the surfaces that follow the tone and the form and stay on them as the camera moves (hatchingScale is then about the spacing in pixels where they lie); object, the same in each instance's own space.
    pub hatchingSpace: StyliseSpace,
    /// Hatching from depth as well as luminance: the depth-normal prepass's silhouettes and creases (inkDepthThreshold's and inkNormalThreshold's edges) darken the tone the strokes follow at this strength, so strokes gather along contours and folds. 0 is the tone alone; above 0 the frame runs the prepass.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub hatchingDepth: f32,
    /// Aerial perspective: view depth in metres at which stroke width and ink strength halve, thinning exponentially into bare paper. 0 is off. Above 0 runs the prepass in every pattern space and leaves the sky bare. The wash and contour weighting stay unchanged.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub hatchingDistance: f32,
    #[og::group("Paint")]
    /// Painterly smoothing (an anisotropic Kuwahara filter): flat regions and incoherent texture become strokes of one colour this many logical pixels across; edges and thin lines keep their shape; 0 is off. Under a 2D project's art contract the cook paints each texture and the frame draws neither pass.
    #[og::min(0)]
    #[og::max(8)]
    #[og::tunable]
    pub paintRadius: f32,
    /// How far the strokes follow the image's structure: 0 round brush cells, 0.5 the filter's classic ellipses, 1 thin strokes along every coherent contour, which keep a thin line's shape.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub paintAnisotropy: f32,
    /// Pigment pooling at the edges of colour regions, as wet watercolour dries darker at its rim; 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub paintEdgeDarkening: f32,
    /// Colour bleeding across edges into its neighbours, wet in wet; 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub paintBleed: f32,
    /// Brush strokes in the paint, sized by paintRadius: marks along each stroke (the image's structure, or a slowly turning lay over flat regions), their own light and dark, and ragged edges where strokes meet. 0 is none; 1 bold, visible at a glance.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub paintStrokes: f32,
    /// A tileable paper or canvas texture (og.load.texture) laid over the frame by paintCanvasStrength; 0 is none.
    pub paintCanvas: Texture,
    /// How much the canvas texture modulates the frame: 0 none, 1 its full grain.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub paintCanvasStrength: f32,
    /// Canvas texels per logical pixel, with paintCanvasSpace screen (and on the sky).
    #[og::default(1)]
    #[og::min(0.125)]
    #[og::max(8)]
    pub paintCanvasScale: f32,
    /// Where the canvas lies: screen, over the frame (the scene slides under the paper as the camera moves); surface, on the surfaces, so the grain sticks to the scene, foreshortened with the floor and walls; object, in each instance's own space, so a moving object carries its grain.
    pub paintCanvasSpace: StyliseSpace,
    /// Canvas texels per metre with paintCanvasSpace surface: 128 repeats a 256-texel canvas every two metres.
    #[og::default(128)]
    #[og::min(1)]
    #[og::max(4096)]
    pub paintCanvasWorldScale: f32,
    #[og::group("Ink")]
    /// Ink lines where the tone changes sharply (luminance edges), over every surface, sprite and texture alike: comic and storybook contours without PostEffects.outline's depth prepass. inkDepth adds the prepass's silhouettes and creases.
    pub ink: bool,
    /// The luminance step that counts as an edge (0 to 1 in display units): lower draws more lines.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub inkThreshold: f32,
    /// The line width in logical pixels.
    #[og::default(1)]
    #[og::min(0.5)]
    #[og::max(8)]
    #[og::tunable]
    pub inkWidth: f32,
    /// The line colour (linear).
    #[og::default(0.02, 0.02, 0.03)]
    pub inkColor: Color,
    /// With ink: lines also where the depth-normal prepass breaks (silhouettes against what is behind, creases between faces), at this strength: comic contours round flat colours that luminance alone misses. 0 is luminance only; above 0 the frame runs the prepass PostEffects.outline uses.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub inkDepth: f32,
    /// With inkDepth: the relative depth step to a farther neighbour that counts as a silhouette (0.04 is 4 %), as PostEffects.outlineDepthThreshold: lower inks smaller steps.
    #[og::default(0.04)]
    #[og::min(0)]
    pub inkDepthThreshold: f32,
    /// With inkDepth: the normal change between neighbours of about the same depth that counts as a crease (1 - cos of the angle; 0.4 is about 53 degrees), as PostEffects.outlineNormalThreshold: lower inks gentler folds.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(2)]
    pub inkNormalThreshold: f32,
    #[og::group("Depth bands")]
    /// Colour bands by depth (2 to 8), interpolating depthBandsNearColor to depthBandsFarColor in lightness, chroma and hue. By default the layers divide depthBandsNear..depthBandsFar evenly; depthBandsFit instead fits logarithmic layers to visible geometry. 0 is off.
    #[og::min(0)]
    #[og::max(8)]
    pub depthBands: u32,
    /// Fit logarithmic bands to the full visible non-sky depth range, measured each drawn frame. Nearer layers span less distance than farther ones. Ignores depthBandsNear and depthBandsFar; false keeps their absolute linear layers. The farthest layer still merges geometry within it.
    pub depthBandsFit: bool,
    /// Where the first band starts, unless depthBandsFit is true.
    #[og::default(5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub depthBandsNear: f32,
    /// Where the last band ends; the far colour starts one band's depth before it and continues beyond it. Ignored when depthBandsFit is true.
    #[og::default(60)]
    #[og::min(0)]
    #[og::unit(m)]
    pub depthBandsFar: f32,
    /// The nearest band's colour (linear), the same by day and at night: auto exposure does not scale it.
    #[og::default(0.02, 0.02, 0.03)]
    pub depthBandsNearColor: Color,
    /// The farthest band's colour (linear), the same by day and at night: auto exposure does not scale it.
    #[og::default(0.55, 0.6, 0.7)]
    pub depthBandsFarColor: Color,
    /// How far a band replaces the surfaces' own shading: 1 flat silhouettes in the band's colour; 0 a tint over the lit scene, its colours times the band's at unit luminance (a coloured filter: the shading, the value and the surfaces' own hues show through); between, a mix of the two.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub depthBandsFlatten: f32,
    #[og::group("Early 3D")]
    /// Snap every vertex of the 3D scene to a screen grid this many logical pixels wide, as fixed-point hardware did: geometry jitters by whole steps as it moves; 0 is off.
    #[og::min(0)]
    #[og::max(16)]
    pub vertexSnap: f32,
    /// How far texture coordinates are interpolated without perspective correction: 1 fully affine, so textures warp and swim across large polygons as on early consoles; 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub affineTexturing: f32,
    /// Quantise depth to this many bits, for the coarse depth buffers of early 3D (12 to 16 are period-like: distant surfaces fight); 0 keeps full precision.
    #[og::min(0)]
    #[og::max(24)]
    pub depthBits: u32,
    #[og::group("Paint detail")]
    /// How far detail keeps its shape under paintRadius: a pixel's radius shrinks by its detail (its material's StandardMaterialDesc.paintDetail, or paintCharacterDetail on a skinned mesh) times this, and no stroke crosses an object's edge. Above 0 the frame runs the prepass; 0 paints every pixel alike.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub paintDetail: f32,
    /// The detail of a skinned mesh's pixels (a character's face and hands) where its material sets less: 0 painted as the rest, 1 kept as drawn.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub paintCharacterDetail: f32,
    #[og::group("Watercolour")]
    /// The wash's dark rim, drawn after paintRadius's strokes: pigment pooled two to three pixels wide at a wash's outer boundary (a colour step wider than a line, or a silhouette against something farther), the colour there raised to one plus the strength. Seams and creases get none; 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub watercolorEdgeDarkening: f32,
    /// Pigment settling into the paper's grain: a density from the paper's relief (paintCanvas, else a noise) thins each colour towards watercolorPaper on the peaks and thickens it in the pits, weighed by the pigment load so the paper and pale washes stay clean; the wash keeps its mean value. 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub watercolorGranulation: f32,
    /// Pigment drifting as the wash dries: the same density from a slow noise about a hundred canvas texels across, laid where the canvas lies (paintCanvasSpace) and seeded by the object under the pixel so no blotch spans two washes, weighed by the pigment load; 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub watercolorTurbulence: f32,
    /// A dry brush skipping over the paper's tooth: its peaks (the relief past half its spread, in the paper's own clusters) left bare as the paper (watercolorPaper) in the rim at a wash's outer boundary (watercolorEdgeDarkening's) and on the light-catching tones, the brightest washes first; 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub watercolorDryBrush: f32,
    /// The painted frame displaced by the paper's relief, up to this many logical pixels, so every edge wavers with the tooth as a wash's does (MNPR's substrate distortion); 0 is none.
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub watercolorWobble: f32,
    /// The wash thinned with water: the pigment over watercolorPaper is this much less dense, so darks lift towards the paper, hues keep and the paper stays the paper. About 0.3 to 0.45 turns a lit scene's heavy darks into pale washes; 0 leaves the frame's tones as lit.
    #[og::min(0)]
    #[og::max(0.9)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub watercolorDilution: f32,
    /// The paper's colour (linear): what the wash thins towards and the dry brush leaves bare.
    #[og::default(1, 1, 1)]
    pub watercolorPaper: Color,
    #[og::group("Dither placement")]
    /// Where the dither's cells lie: screen, a grid over the frame (it crawls as the camera moves); surface, cells on the surfaces at least ditherScale pixels on the screen each way, the sky's on a cube round the camera; object, in each mesh instance's own space. Off screen the frame runs the prepass.
    pub ditherSpace: StyliseSpace,
    #[og::group("Halftone print")]
    /// How the halftone inks: one ink (halftoneColor) or four-colour process print (cmyk).
    pub halftoneMode: HalftoneMode,
    /// With halftoneMode cmyk: how far the cyan, magenta and yellow plates sit off the black one, in logical pixels, as a cheap print's colour slips past its line art; 0 is in register.
    #[og::min(0)]
    #[og::max(8)]
    #[og::tunable]
    pub halftoneMisregistration: f32,
    /// Where the halftone prints: on all tones, the shade only or the highlights only (the darkest or lightest third of the tones), or in the shadow, where the sun does not reach. Under a region the dots are Ben-Day dots, a tint over the region's own colour at most 0.4 of a cell wide. They fade to flat ink on surfaces turned away from the camera.
    pub halftoneRegion: HalftoneRegion,
    #[og::group("Colour hatching")]
    /// Colour hatching: the ground is a light wash of its own colour and each stroke is that colour darkened towards hatchingColor, so hue and chroma stay under the strokes; false lays strokes of hatchingColor over a paper-light ground.
    pub hatchingKeepColor: bool,
}

/// Stylised defaults for a whole scene: toon shading and its ramp, a coloured shadow side, rim light, outlines, flat facets, made surfaces and wireframe. Each applies to a lit material that leaves that field at its own default; the terrain, grass, scattered copies, impostors and crowds take toon (built-in bands), shadowTint and shadowDarkness. Unlit and shader materials, StandardMaterialDesc.styled false, sprites and the UI are untouched. All off is no change. A look sets it; RenderCapabilities.stylise names what this renderer draws. Read after each tick; it never feeds the simulation.
#[og::resource]
pub struct MaterialStyle {
    #[og::group("Toon")]
    /// Cel shading for every lit material, as StandardMaterialDesc.toon: light quantised by the ramp, hard highlights on metal and on what is smoother than roughness 0.5 alone. A material with a physical lobe (clearcoat, transmission and the rest) keeps its physical shading; set its own toon to make it toon anyway.
    pub toon: bool,
    /// The toon ramp for materials without their own (StandardMaterialDesc.gradientMap, og.load.texture): its first row maps the light's angle to the light received, read without filtering; 0 is three built-in bands.
    pub gradientMap: Texture,
    #[og::group("Shadow side")]
    /// The colour the shadowed side of a toon or lit surface moves towards instead of black (linear): the cool or warm shadow of illustration.
    #[og::default(0.18, 0.16, 0.32)]
    pub shadowTint: Color,
    /// How far shadowed light moves towards shadowTint; 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shadowTintAmount: f32,
    /// How far shadowed surfaces fall towards black: where the sun does not reach, a surface loses this share of the sun's ramp and of the ambient light (1: solid black shadows). Point, spot and rect lights and the emissive still show inside it; shadowTint's light is added after it. 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shadowDarkness: f32,
    #[og::group("Rim light")]
    /// Rim light for materials without their own, as Material.rimColor (linear).
    #[og::default(1, 1, 1)]
    pub rimColor: Color,
    /// The rim light's strength; 0 is none.
    #[og::min(0)]
    #[og::tunable]
    pub rimIntensity: f32,
    /// How tight the rim is (higher: thinner).
    #[og::default(3)]
    #[og::min(0.1)]
    pub rimPower: f32,
    #[og::group("Outlines")]
    /// The outline colour for materials without their own (linear), the same by day and at night: auto exposure does not scale it.
    #[og::default(0.02, 0.02, 0.03)]
    pub outlineColor: Color,
    /// The outline width in pixels at outlineDistance for materials without their own; 0 is none. A hull outline (StandardMaterialDesc.outlineWidth): silhouettes and creases against other objects, never the faces of one. A surface seen at a grazing angle is lined only where it ends.
    #[og::min(0)]
    #[og::max(31)]
    #[og::tunable]
    pub outlineWidth: f32,
    /// Distance in metres at which outlines have their base width. Nearer they grow up to outlineNearCap times that width (default 4); farther they thin proportionally. 0 keeps a constant width. Foliage never grows beyond its base width, keeps a pixel far off and fades once it would be an eighth of one.
    #[og::min(0)]
    #[og::unit(m)]
    pub outlineDistance: f32,
    /// Near-camera width limit as a multiple of the base width, with outlineDistance > 0. Default 4 preserves existing growth; 1 caps near lines at base width while retaining far falloff. Also applies to material and ArtLine outlines. Foliage and orthographic cameras keep their existing rules.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(4)]
    #[og::unit(ratio)]
    pub outlineNearCap: f32,
    #[og::group("Facets")]
    /// Shade every lit material with face normals, as StandardMaterialDesc.flatShading: visible facets for low-poly, paper-craft and voxel looks.
    pub flatShading: bool,
    #[og::group("Made surface")]
    /// A made surface on every lit material (clay, paper, plastic): its normal detail, colour grain and light response, in each mesh's own space; none is no change. Unlit materials, materials with StandardMaterialDesc.styled false and those with a MeshPhysicalMaterial lobe keep their own shading.
    pub surface: MaterialSurface,
    /// How strongly the surface shows: its bumps, grain and wrapped light; 0 is none.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub surfaceStrength: f32,
    /// The size of the surface's pattern in metres of the mesh's own space (a clay lump, the paper's fibre); 0 takes the surface's own (clay 0.12, paper 0.15, plastic 0.3).
    #[og::min(0)]
    #[og::unit(m)]
    pub surfaceScale: f32,
    #[og::group("Toon shading")]
    /// How smooth a toon material's ambient light (the Environment and its hemisphere light) and reflection stay: 0 one flat colour, the light from above and below averaged (MToon's equalised ambient), so the bands sit on flat colour; 1 the smooth PBR ambient and reflections.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub toonAmbient: f32,
    /// The toon bands' and highlight's edges, anti-aliased over this many pixels (lilToon's screen-space smoothing); 0 hard steps that only TAA softens.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub toonSoftness: f32,
    /// How softly the built-in bands run into each other, in the cosine of the light's angle either side of an edge: 0 cel shading's clean steps, 0.2 a brush's two or three tones without a line between them.
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::tunable]
    pub toonBlend: f32,
    #[og::group("Outline placement")]
    /// Where outlines lie against an object's silhouette: inside (the zero value, its own edge pixels), outside (round it, at any width, anti-aliased) or both. Creases between objects stay inside.
    pub outlinePlace: OutlinePlace,
    /// Lines along an object's own folds and steps too (a window's frame, a wall's corner), this share of its outline's width; 0 is none. They thin with outlineDistance down to nothing, so a far facade does not fill with ink. Above 0 every line lies centred on its edge, whatever outlinePlace says.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub outlineFolds: f32,
    #[og::group("Wireframe")]
    /// Draw every lit material's feature edges over its faces (StandardMaterialDesc.wireframe's; this style's angle and colour where it sets none), in the colour the surface shows along each edge or wireframeColor; the faces hide the edges behind them. A material's own wireframe draws its edges alone.
    pub wireframe: bool,
    /// The crease angle wireframe draws past (StandardMaterialDesc.wireframeAngle); 0 every triangle edge.
    #[og::default(30)]
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub wireframeAngle: f32,
    /// The look's line colour for wireframe (StandardMaterialDesc.wireframeColor), linear, above 1 blooms; black (the zero value) draws each edge in the colour its surface shows there.
    pub wireframeColor: Color,
}

/// A loaded look: where it came from and what applying it sets.
pub struct LookInfo {
    /// Its handle.
    pub look: Look,
    /// Its asset id.
    pub path: String,
    /// Its name (the declaration's `name`, else its content stem).
    pub name: String,
    /// The looks it builds on, nearest first: asset ids under assets/ and built-in preset slugs.
    pub extends: List<String>,
    /// The mood it is drawn in (bright, dark, warm, cold, soft or high-contrast): a preset's own, or the one the game's look asked for, whose layer the cook laid over the preset; unset for a look that names none.
    pub mood: Option<String>,
    /// The resources it sets, by IDL name (RenderSettings, PostEffects, Stylise, MaterialStyle, Fog, Sky, DayNight, Aurora, WindowLight, Environment, GlobalIllumination, and the art contract's ArtPalette, ArtPixels, ArtTexels, ArtShape, ArtLine, ArtMotion, ArtCamera). Applying it replaces each whole.
    pub resources: List<String>,
    /// The antialiasing it asks for. GameDesc.look's is the renderer's when GameDesc.render leaves antialias out; a running renderer keeps its method.
    pub antialias: Option<Antialias>,
}

/// 2D lighting of the sprite layers minLayer to maxLayer (sprites, 2D particles and og.Tilemap layers there, a map layer unless its `lit` property is false): their colour is multiplied by ambient plus every Light2D reaching the pixel, shadowed by Occluder2Ds and sprites with castShadow. A texture with a normal map (`normal auto` or `normal "file.png"` in its import settings' texture block) is shaded by where its surface faces each light, which stands Light2D.height above the plane; a flat area keeps exactly the light it had. Other layers (and the overlay) are drawn as authored. Off by default.
#[og::resource]
pub struct Lighting2D {
    /// Light the layers.
    pub enabled: bool,
    /// Light everywhere (0 is darkness outside the lights).
    #[og::default(0.15, 0.15, 0.15)]
    pub ambient: Color,
    /// The lowest lit sprite layer.
    #[og::default(-1000000)]
    pub minLayer: i32,
    /// The highest lit sprite layer (above it: UI and HUD layers stay unlit).
    #[og::default(99)]
    pub maxLayer: i32,
    /// The light map's resolution as a fraction of the target.
    #[og::default(0.5)]
    #[og::min(0.25)]
    #[og::max(1)]
    pub resolution: f32,
    /// The angular resolution of each shadow-casting light's shadow: how many directions around it are traced against the occluders (more keeps a small occluder far from a large light sharp, at more cost).
    #[og::default(1024)]
    #[og::min(64)]
    #[og::max(4096)]
    pub shadowAngles: u32,
}

/// What shape of light a Light2D is.
pub enum Light2DKind {
    /// Light all around its position, to radius.
    point,
    /// A cone along the entity's local +x (turned with its Transform about z), innerAngle to outerAngle either side of the axis, to distance.
    spot,
    /// Light on every lit pixel of its layers at full intensity, from the direction of the entity's local +x at height (for normal maps); no distance and no shadows.
    global,
}

/// A Light2DKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = Light2DKind)]
pub struct Light2DKind;

/// A light in the 2D plane at the entity's position (z ignored): color times intensity at its centre, falling to zero at distance with (1 - d/distance)^falloff (faded over its last tenth, so even a falloff below 1 ends without a rim), shadowed by occluders when castShadows. Lighting2D.enabled turns 2D lighting on; at most 64 are drawn.
#[og::component]
pub struct Light2D {
    /// The light's linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The brightness at the centre.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Where the light reaches zero, in world units.
    #[og::default(5)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The exponent of the fade.
    #[og::default(2)]
    #[og::min(0.1)]
    pub falloff: f32,
    /// The light's own size: larger gives softer shadows.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(m)]
    pub sourceRadius: f32,
    /// Occluders between the light and a pixel shade it (point and spot lights).
    #[og::default(true)]
    pub castShadows: bool,
    /// Point, spot or global.
    pub kind: Light2DKind,
    /// A spot's half-angle at full intensity.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(3.14159)]
    #[og::unit(rad)]
    pub innerAngle: f32,
    /// A spot's half-angle where it reaches zero (at least innerAngle).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(3.14159)]
    #[og::unit(rad)]
    pub outerAngle: f32,
    /// How far above the 2D plane the light is, in world units: the slant normal-mapped sprites see it at (0 grazes the surface).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// The light layers it lights: a bit per layer, matched against each sprite's, rig's or tilemap's og.LightMask2D (layer 0, bit 1, without one).
    #[og::default(4294967295)]
    pub layers: u32,
}

/// A shape that blocks 2D light (walls, crates, characters), centred on the entity's position and turned and scaled with it about z: a width by height rectangle, or the polygon `points` gives. Pixels inside it are not shadowed by it. At most 128 are drawn.
#[og::component]
pub struct Occluder2D {
    /// Its width in world units (without points).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// Its height in world units (without points).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// A polygon instead of the rectangle: up to 16 vertices as x, y pairs in the entity's frame, in order around it; concave is fine. Fewer than three vertices keeps the rectangle.
    pub points: List<f32, 32>,
    /// The light layers whose lights it blocks (a bit per layer, as Light2D.layers).
    #[og::default(4294967295)]
    pub layers: u32,
}

/// The light layers that light the entity's sprite, flipbook, 2D rig or tilemap: a Light2D lights it when their `layers` share a bit. Without one an entity is on layer 0 (bit 1). At most four different masks are lit in one frame; any further mask is lit as layer 0.
#[og::component]
pub struct LightMask2D {
    /// A bit per light layer.
    #[og::default(1)]
    pub layers: u32,
}

/// A projected decal (scorch marks, blood, posters, bullet holes): the entity's unit box (-0.5 to 0.5 on each axis, scaled by its Transform) projected along its local -Z onto every lit opaque surface inside it, shaded with the surface. Its image is the uvMin to uvMax region of its texture (without one, a soft round mark of its colour); the same region of normalMap is a tangent-space normal map. Later decals blend over earlier ones; at most 255 overlap at one place (the newest are kept).
#[og::component]
pub struct Decal {
    /// The image (og.load.texture): its colour times color, its alpha the coverage. A sheet of several marks is one texture, each decal a uvMin to uvMax region of it. 0 is a soft round mark of its colour.
    pub texture: Texture,
    /// A tangent-space normal map over the same region (og.load.texture; glTF's convention: +X along u, +Y up the image) that bends the surface under the decal: a crack, a bullet hole's rim, embossed lettering. 0 is none.
    pub normalMap: Texture,
    /// A linear colour multiplied with the texture.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The decal's opacity.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub opacity: f32,
    /// The top-left corner of the decal's region of texture and normalMap, v down.
    #[og::worldspace(none)]
    pub uvMin: Vector2,
    /// The region's bottom-right corner, v down.
    #[og::default(1, 1)]
    #[og::worldspace(none)]
    pub uvMax: Vector2,
    /// Linear light added where the decal covers (glowing runes, lava).
    pub emissive: Color,
    /// How far auto exposure scales emissive. 0: not at all, so a rune glows as bright at night as by day. 1: it is the scene's own light, which a night's exposure brightens by thousands (a lit sign among lamps).
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1)]
    pub exposureWeight: f32,
    /// The surface roughness under the decal; -1 keeps the surface's.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    pub roughness: f32,
    /// The surface metalness under the decal; -1 keeps the surface's.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    pub metallic: f32,
    /// Multiply the receiver's albedo by the decal colour and blend its normal toward the decal's normal (flat without a map), using opacity as coverage. Set roughness low for standing water. False keeps the colour mix and additive normal bend.
    #[og::default(false)]
    pub wet: bool,
    /// Surfaces turned further than this from the projection direction are not covered (the last 15 degrees fade).
    #[og::default(75)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub angleFade: f32,
    /// How strongly normalMap bends the surface, as three.js normalScale.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub normalScale: f32,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
}

/// ParticleSystem.startTick's default: never written. A looping emitter emits as if started at tick 0; a one-shot (`looping false`) emits nothing until its startTick is written, so a burst spawned in `start` waits for its first use. Write it back to re-arm a one-shot without firing it.
pub const PARTICLES_ARMED: u32 = 4294967295;

/// Add to a ParticleSystem or Vfx to emit its mesh-shaped layers from an animated Model. Tick-simulated ParticleEvent systems sample the fixed tick's joint pose, blendshapes and transforms, without interpolation or drawn cloth. Visual layers follow the drawn surface including cloth. A missing or hidden primitive uses the emitter's authored mesh for new births.
#[og::component]
pub struct ParticleSurface {
    /// Entity with the animated Model. Zero uses this entity.
    pub source: Entity,
    /// Zero-based skinned primitive in the model asset.
    pub primitive: u32,
}

/// Emits particles from an og.load.emitter asset at the entity's MatrixWorld. The renderer simulates them from (seed, startTick, the tick), so they are deterministic and replay, and they never feed back into the simulation; with og.TimeGroup they run at the group's scale, read as the frame is drawn. An emitter's `collision` line bounces them off the drawn depth or the scene's colliders. An emitter with an `events` line is simulated in the tick once the game names og.ParticleEvent, so gameplay reads the particles shown, and snapshots carry them. The emitter's `look` says what its colours are: a medium's (smoke, dust, steam: the default) and a mesh's surface are lit by the scene, an emissive look's are the light it gives off (fire, sparks, magic); every look but multiply and subtract is composited in depth order with the other blended surfaces.
#[og::component]
pub struct ParticleSystem {
    /// The emitter asset; 0 draws nothing.
    pub emitter: ParticleEmitter,
    /// The random seed: systems with different seeds differ.
    pub seed: u32,
    /// The tick emission started: write the tick (`world.tick`) to fire a one-shot burst, or to restart one. Its default, PARTICLES_ARMED, is never written: a looping emitter emits as if started at tick 0, a one-shot (`looping false`) emits nothing until a tick is written.
    #[og::default(4294967295)]
    #[og::unit(tick)]
    pub startTick: u32,
    /// The tick emission stops (the particles live out); 0 keeps emitting while the emitter loops.
    pub stopTick: u32,
    /// Whether it is drawn (a hidden system loses its particles).
    #[og::default(true)]
    pub visible: bool,
    /// Three.js layers, as Mesh.layers: its particles (billboards and 2D sprite particles alike) are drawn by the cameras whose masks share a bit with it (og.Camera, og.CameraView, og.Mirror).
    #[og::default(1)]
    pub layers: u32,
    /// Multiplies the colour of the system's particles (linear; above 1 brightens).
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// The share of the emitter's particles that are born (0 to 1): 0 pauses new spawns while living particles play out.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub emission: f32,
    /// How much of its cover every particle of the system keeps, those already in the air with them (0 to 1): bring it down to clear what hangs there, the dust a car raised as it drives into water; 0 draws none. New particles take it too, so bring it back up before `emission`.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// Turns the hue of the system's particles about the grey axis after `tint`: the same fire blue for ice (~3.1) or green for poison.
    #[og::unit(rad)]
    pub hue: f32,
}

/// What happened to a particle (og.ParticleEvent.kind; an emitter's `events` and `subEmitter` lines name them).
pub enum ParticleEventKind {
    /// It was spawned.
    birth,
    /// It reached the end of its lifetime (a particle the emitter's ring reuses before then sends none).
    death,
    /// It hit a collider faster than 0.5 m/s into it (one settling on the ground sends none): what og.physics.raycast would meet there, any enabled solid og.Collider, terrains and meshes included (the emitter's `collision` line, where the particle is drawn in either simulation space). One born inside a collider leaves it freely; one the surface of a moving collider passes over goes with that surface.
    collision,
}

/// A particle of an og.ParticleSystem was born, died or hit something in the last tick (read in the tick after, like every event): a bullet's spark that lands, a firework's shell that bursts, debris that rings a bell. Sent only for systems whose emitter names the kind on its `events` line; such systems are simulated in the tick (og.particles), with the engine's randomness, so the events replay. Registered when a game first names it: a world that never does keeps its hash. Sub-emitters' particles send none.
#[og::event]
pub struct ParticleEvent {
    /// The entity with the og.ParticleSystem.
    pub entity: Entity,
    /// What happened.
    pub kind: ParticleEventKind,
    /// The particle's index in its system's spawn order (counting from 0 at startTick).
    pub index: u32,
    /// Where, in the world.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub position: Vector3,
    /// Its velocity then, in the world (before a bounce).
    #[og::unit(mps)]
    pub velocity: Vector3,
}

/// A streak behind the entity: its world positions over the last `lifetime` seconds as a camera-facing strip, from widthStart and color at the head to widthEnd and colorEnd at the tail.
#[og::component]
pub struct Trail {
    /// How long a position stays in the trail.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub lifetime: f32,
    /// A new point is kept when the head has moved this far.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::unit(m)]
    pub minDistance: f32,
    /// The width at the head.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub widthStart: f32,
    /// The width at the tail.
    #[og::min(0)]
    #[og::unit(m)]
    pub widthEnd: f32,
    /// The linear colour at the head; above 1 blooms.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha at the head.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// The linear colour at the tail.
    #[og::default(1, 1, 1)]
    pub colorEnd: Color,
    /// The alpha at the tail.
    #[og::min(0)]
    #[og::max(1)]
    pub opacityEnd: f32,
    /// A texture along the strip; 0 is solid.
    pub texture: Texture,
    /// An effect material (og.load.effect) it is drawn with instead of its texture: scrolling, eroding and fresnel strips (a sword's slash). 0 none.
    pub effect: EffectMaterial,
    /// The texture repeats every this many world units; 0 stretches it once over the length.
    #[og::min(0)]
    #[og::unit(m)]
    pub uvTile: f32,
    /// How it draws: a glowing streak (emissive, the default), a lit medium (smoke, tyre marks), its colour solid, a multiply or a subtraction.
    #[og::default(emissive)]
    pub look: FxLook,
    /// Draw it in the 2D sprite order at `layer` (a sprite's trail over a tile background) instead of with the 3D scene.
    pub layered: bool,
    /// With layered: the sprite layer it is drawn in, before that layer's sprites.
    pub layer: i32,
}

/// A mesh drawn with an effect material (og.load.effect) at the entity's MatrixWorld: a shockwave dome, a slash arc, a portal's swirl, with the material's scrolling textures, erosion and fresnel. Its curves run on `life`, which the game or a tween drives from 0 to 1 (a composed effect's `mesh` element is one og.vfx drives). With a shader that defines `medium_at` (og api file.shader) and a 1 m box for its geometry, it is a volume: smoke, sand, plasma the camera can enter.
#[og::aliases("effect mesh, VFX mesh, shockwave mesh, Effekseer model, Niagara mesh renderer")]
#[og::component]
pub struct EffectMesh {
    /// The mesh (og.render's geometries, a glTF's); 0 draws nothing.
    pub geometry: Geometry,
    /// The material (og.load.effect); 0 draws nothing.
    pub effect: EffectMaterial,
    /// Where it is in its life, 0 to 1, for the material's curves: tween it from 0 to 1 for a one-shot.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub life: f32,
    /// A linear tint times the material's; above 1 blooms.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha it is multiplied by.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub opacity: f32,
    /// Its random value's seed (the material's `random` and noise offset).
    pub seed: u32,
    /// Its look when the material names none: a glow (emissive, the default), solid, a lit medium, a multiply or a subtraction.
    #[og::default(emissive)]
    pub look: FxLook,
    /// Turned to face the camera: its rotation and scale are taken in the camera's frame (x right, y up, z towards the eye), so a ring in its xy plane faces the eye from any side.
    pub billboard: bool,
}

/// A strip from the entity's position to `end` whose texture scrolls with the tick: lasers, tethers, lightning (jitter).
#[og::aliases("laser beam, laser, LineRenderer, tether, lightning bolt")]
#[og::component]
pub struct Beam {
    /// The far end, in world space.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub end: Vector3,
    /// The beam's width.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// The linear colour; above 1 blooms.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// An entity the far end follows (a tether's other end, a laser on its mark): its position each frame instead of `end`. 0 uses `end`; a despawned target draws no beam.
    pub target: Entity,
    /// A texture along the beam; 0 is solid.
    pub texture: Texture,
    /// An effect material (og.load.effect) it is drawn with instead of its texture. 0 none.
    pub effect: EffectMaterial,
    /// The texture repeats every this many world units along the beam, as a trail's; 0 stretches it once from the entity to `end`.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub uvTile: f32,
    /// Texture scroll in repeats per second (a whole beam is one repeat when uvTile is 0).
    #[og::tunable]
    pub scroll: f32,
    /// Segments: 1 is straight, more let jitter bend it.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(64)]
    pub segments: u32,
    /// How far it strays sideways: lightning. From 20 segments up it kinks finer too.
    #[og::min(0)]
    #[og::unit(m)]
    pub jitter: f32,
    /// New jagged paths a second, at most one a tick; 0 keeps one. Lightning reads best at 8 to 20.
    #[og::default(60)]
    #[og::min(0)]
    pub jitterRate: f32,
    /// Side branches that taper to nothing; they need segments of 4 or more.
    #[og::max(16)]
    pub forks: u32,
    /// The jitter's seed.
    pub seed: u32,
    /// How it draws: a glow (emissive, the default), solid, a lit medium, a multiply or a subtraction.
    #[og::default(emissive)]
    pub look: FxLook,
}

/// One point of a ribbon.
#[og::desc]
pub struct RibbonPoint {
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// The width there.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// The linear colour there.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha there.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
}

/// An explicit camera-facing strip through points, drawn this frame only (immediate mode, as og.render.sprite): submit it every tick it should show.
#[og::desc]
pub struct RibbonDesc {
    /// The points, in order (at least two).
    pub points: List<RibbonPoint>,
    /// A texture along the strip; null is solid.
    pub texture: Option<Texture>,
    /// The texture repeats every this many world units; 0 stretches it once.
    #[og::min(0)]
    #[og::unit(m)]
    pub uvTile: f32,
    /// How it draws: a glow (emissive, the default), solid, a lit medium, a multiply or a subtraction.
    #[og::default(emissive)]
    pub look: FxLook,
    /// Optional effect material (og.load.effect) applied along the ribbon.
    pub effect: Option<EffectMaterial>,
}

/// Draw a ribbon this frame. Systems and commands may call it; the list is cleared at every tick.
#[og::returns("Refused for a dead texture or fewer than two points.")]
pub fn ribbon(
    /// The world whose renderer draws it.
    world: World,
    /// The points and the look.
    desc: RibbonDesc,
) -> Result<Void> {
}

/// A line or block of text, drawn from the frame's glyph atlas, in the world's xy plane facing +z, drawn this frame only (immediate mode: submit it every tick it should show).
#[og::desc]
pub struct TextDesc {
    /// The font from og.load.font; null draws nothing.
    pub font: Option<Font>,
    /// The text; `\n` starts a new line.
    pub text: String,
    /// The baseline origin of the first line.
    #[og::unit(m)]
    pub position: Vector3,
    /// The em size in world units.
    #[og::default(1)]
    #[og::min(0)]
    pub size: f32,
    /// Rotation about +z.
    #[og::unit(rad)]
    pub rotation: f32,
    /// The linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// Draw order among sprites and text; higher draws on top.
    pub layer: i32,
    /// How each line sits on `position`: start puts its left end there, center its middle, end its right end.
    pub align: TextAlign,
    /// World text: an outline around the glyphs, as a fraction (0 to 1) of the widest the font's distance range allows (a font cooked with a larger px_range takes thicker outlines).
    #[og::min(0)]
    #[og::max(1)]
    pub outline: f32,
    /// The outline's linear colour.
    pub outlineColor: Color,
    /// World text as a billboard (SpriteFacing): none keeps it in the world's xy plane; camera turns it into each camera's view plane; cameraY stands it upright. It turns as one panel about `position`, sorts among the transparent meshes by that point's view depth and is not culled. Screen text ignores it.
    pub facing: SpriteFacing,
    /// Draw in screen space over the finished frame: position is the first baseline's origin in CSS pixels from the top left, y down, size in CSS pixels, rotation clockwise. With og.ui: under every UI element at a layer up to UI_LAYER (1000), over every one above it.
    pub screen: bool,
    /// Screen text: cut to [x, y, width, height] in CSS pixels, per pixel; null draws it whole.
    pub clip: Option<Array<f32, 4>>,
}

/// Text to measure with og.render.measureText, laid out as og.render.text lays it out.
#[og::desc]
pub struct TextMeasureDesc {
    /// The font from og.load.font.
    pub font: Option<Font>,
    /// The text; `\n` starts a new line.
    pub text: String,
    /// The em size in world units.
    #[og::default(1)]
    #[og::min(0)]
    pub size: f32,
}

/// The extent of a laid-out text, in world units.
pub struct TextMetrics {
    /// The widest line's advance.
    pub width: f32,
    /// Lines times the font's line height.
    pub height: f32,
    /// How many lines.
    pub lines: u32,
}

/// A textured or solid quad in the world's xy plane facing +z (or turned to the camera, `facing`), drawn this frame only (immediate mode, as og.render.text): submit it every tick it should show. Sprites and text are sorted by layer and drawn over the 3D scene.
#[og::desc]
pub struct SpriteDesc {
    #[og::group("Image")]
    /// The texture from og.load.texture; null draws a solid quad of the colour.
    pub texture: Option<Texture>,
    /// Draw from a layer of this texture array (og.load.textureArray) instead of `texture`: every sprite of one array is one draw whichever layer each shows. World and screen sprites alike, with flash, glow, blend and 2D lighting as a textured sprite. null uses `texture`.
    pub array: Option<TextureArray>,
    /// With `array`: the layer drawn, 0 to the array's layers minus 1 (refused past it). `uv` is the region within the layer.
    pub arrayLayer: u32,
    #[og::group("Placement")]
    /// Where the anchor point is.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its width in world units.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// Its height in world units.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// The point of the quad at `position`, as a fraction of its size from the bottom-left corner: (0.5, 0.5) is the centre.
    #[og::default(0.5, 0.5)]
    pub anchor: Vector2,
    /// Counter-clockwise rotation about the anchor.
    #[og::unit(rad)]
    pub rotation: f32,
    #[og::group("Colour")]
    /// A linear colour multiplied with the texture.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// The texture region drawn, [u0, v0, u1, v1] with v down; null is the whole texture (a sheet's frame for animation).
    pub uv: Option<Array<f32, 4>>,
    #[og::group("Order")]
    /// Draw order among sprites and text; higher draws on top.
    pub layer: i32,
    #[og::group("Effects")]
    /// A hit flash: the colour mixed towards flashColor by this much, keeping the alpha.
    #[og::min(0)]
    #[og::max(1)]
    pub flash: f32,
    /// The flash's linear colour.
    #[og::default(1, 1, 1)]
    pub flashColor: Color,
    /// Strength in the 2D glow buffer (PostEffects.glow); 0 none.
    #[og::min(0)]
    pub glow: f32,
    /// Alpha (the default) or additive.
    pub blend: Blend,
    #[og::group("Shadows and light")]
    /// Block 2D light (Lighting2D) with the sprite's rectangle.
    pub castShadow: bool,
    /// A drop shadow this dark (0 none, 0.5 typical): the sprite's shape in black, flattened along the sun (the og.DirectionalLight drawn) onto the ground (dropShadowHeight, or the og.Terrain), drawn before its layer's sprites, faded in the sun's shadow; none with the sun set.
    #[og::min(0)]
    #[og::max(1)]
    pub dropShadow: f32,
    /// The height of the level ground the drop shadow lies on (a floor, a deck, a step); 0 with no terrain is y = 0. Where an og.Terrain under the anchor is higher, the shadow lies on it: on the plane fitted to its slope, or bent over a hollow or a ridge narrower than the shadow.
    #[og::unit(m)]
    pub dropShadowHeight: f32,
    /// As three.js Material.toneMapped: true draws the sprite through exposure, bloom and the tone curve. false keeps its colours as given (clamped 0 to 1), still placed, depth tested and sorted, outside exposure, bloom, fog and the curve; grade and screen effects apply. Additive sprites always tone map.
    #[og::default(true)]
    pub toneMapped: bool,
    #[og::group("Billboard and flips")]
    /// A billboard: none keeps the quad in the world's xy plane; camera turns it into the view plane of each camera that draws it; cameraY stands it upright turned about y towards the camera. World sprites only; see SpriteFacing for sorting, culling and its drop shadow.
    pub facing: SpriteFacing,
    /// Mirror the region left to right.
    pub flipX: bool,
    /// Mirror the region top to bottom.
    pub flipY: bool,
    #[og::group("Sort")]
    /// Within its layer, draw by y: lower on the screen draws in front (top-down games).
    pub sortY: bool,
    #[og::group("Nine-slice")]
    /// Nine-slice: [left, top, right, bottom] insets in texture pixels of the region; the corners keep their size (sliceScale world units per pixel), edges and centre stretch. null draws it whole.
    pub slice: Option<Array<f32, 4>>,
    /// Nine-slice: world units (CSS pixels on screen) per texture pixel of the insets.
    #[og::default(0.0625)]
    #[og::min(0)]
    pub sliceScale: f32,
    #[og::group("Screen space")]
    /// Draw in screen space over the finished frame: position in CSS pixels from the top left, y down, width and height in CSS pixels, anchor from the top left, rotation clockwise; never tone mapped, blurred or depth tested. flash, glow, blend and castShadow are world-only. UI_LAYER splits it from og.ui.
    pub screen: bool,
    /// Screen sprites: cut to [x, y, width, height] in CSS pixels; null draws it whole.
    pub clip: Option<Array<f32, 4>>,
}

/// Draw a sprite this frame. Systems and commands may call it; the list is cleared at every tick, so submit it every tick the sprite should show.
#[og::aliases("draw a 2D image, immediate sprite, blit")]
#[og::returns("Refused for a dead texture.")]
pub fn sprite(
    /// The world whose renderer draws it.
    world: World,
    /// The texture, placement, region and colour.
    desc: SpriteDesc,
) -> Result<Void> {
}

/// A sprite drawn every frame at the entity's MatrixWorld (its xy and z, its rotation about z, in the xy plane or turned to the camera by `facing`; its scale multiplies width and height, so squash and stretch is a tween of og.Transform.scale). With an og.Flipbook on the entity, the texture (or an `array true` sheet's texture array layer), region and anchor come from the flipbook's current frame.
/// Sorted with the immediate sprites and text by layer, then (sortY) by y, then texture: one draw per run of one texture. Tile layers draw before the sprites of their layer.
#[og::aliases("2D image, SpriteRenderer, Sprite2D")]
#[og::component]
pub struct Sprite {
    #[og::group("Image")]
    /// The texture (og.load.texture); 0 draws a solid quad of the colour.
    pub texture: Texture,
    /// Draw from a layer of this texture array (og.load.textureArray) instead of `texture`; 0 uses `texture`. Every sprite of one array is one draw whichever layer each shows. While the array's streaming group is not resident the sprite draws nothing.
    pub array: TextureArray,
    /// With `array`: the layer drawn (past the last layer, the last). uvMin and uvMax are the region within the layer; a nine-slice measures the layer.
    pub arrayLayer: u32,
    #[og::group("Size and anchor")]
    /// Its width in world units (times Transform.scale.x).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// Its height in world units (times Transform.scale.y).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// The point of the quad at the entity's position, as a fraction from the bottom-left corner: (0.5, 0) stands it on its feet. A flipbook frame's pivot replaces it.
    #[og::default(0.5, 0.5)]
    #[og::worldspace(none)]
    pub anchor: Vector2,
    #[og::group("Colour and region")]
    /// A linear colour multiplied with the texture.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub opacity: f32,
    /// The texture region's top-left corner, v down.
    #[og::worldspace(none)]
    pub uvMin: Vector2,
    /// The texture region's bottom-right corner, v down.
    #[og::default(1, 1)]
    #[og::worldspace(none)]
    pub uvMax: Vector2,
    #[og::group("Order and facing")]
    /// Draw order among sprites, tiles and text; higher draws on top.
    pub layer: i32,
    /// Within its layer, lower y draws in front: top-down characters, props and trees overlap by their feet.
    pub sortY: bool,
    /// A billboard (SpriteDesc.facing): none keeps the quad in the world's xy plane; camera turns it into each camera's view plane; cameraY stands it upright turned about y towards the camera, for trees and characters in a 3D set. Its afterimages face as it does; its blob shadow stays flat.
    pub facing: SpriteFacing,
    /// Mirror left to right (a character facing left).
    pub flipX: bool,
    /// Mirror top to bottom.
    pub flipY: bool,
    #[og::group("Effects")]
    /// A hit flash: the colour mixed towards flashColor by this much (og.tween.flash fades it out).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub flash: f32,
    /// The flash's linear colour.
    #[og::default(1, 1, 1)]
    pub flashColor: Color,
    /// Strength in the 2D glow buffer (PostEffects.glow); 0 none.
    #[og::min(0)]
    pub glow: f32,
    /// Alpha (the default) or additive.
    pub blend: Blend,
    #[og::group("2D light")]
    /// Block 2D light (Lighting2D) with the sprite's rectangle.
    pub castShadow: bool,
    #[og::group("Nine-slice")]
    /// Nine-slice: the left and right insets in texture pixels of the region (0 0 with sliceY 0 0 draws it whole). World panels, health bars, speech bubbles.
    pub sliceX: Vector2,
    /// Nine-slice: the top and bottom insets in texture pixels.
    pub sliceY: Vector2,
    /// Nine-slice: world units per texture pixel of the insets.
    #[og::default(0.0625)]
    #[og::min(0)]
    pub sliceScale: f32,
    #[og::group("Shadows")]
    /// A soft blob shadow on the ground under the sprite's anchor, this dark (0 none, 0.4 typical), drawn under every sprite of its layer.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub shadow: f32,
    /// The blob's width and height; 0 0 is 0.8 by 0.3 of the sprite's width.
    #[og::min(0)]
    #[og::unit(m)]
    pub shadowSize: Vector2,
    /// The blob's centre relative to the anchor.
    #[og::unit(m)]
    pub shadowOffset: Vector2,
    /// A drop shadow this dark (0 none, 0.5 typical): the sprite's shape flattened along the sun onto the ground under it (dropShadowHeight, or the og.Terrain there), faded where that ground lies in the sun's shadow, drawn before every sprite of its layer (SpriteDesc.dropShadow).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub dropShadow: f32,
    /// The height of the level ground the drop shadow lies on; where an og.Terrain under the anchor is higher, the terrain (SpriteDesc.dropShadowHeight).
    #[og::unit(m)]
    pub dropShadowHeight: f32,
    #[og::group("Visibility")]
    /// As three.js Material.toneMapped: false keeps the sprite's colours as given, outside exposure, bloom, fog and the tone curve, still placed and depth tested in the world (SpriteDesc.toneMapped): speech bubbles and markers that must not blow out at dusk. Alpha blending only.
    #[og::default(true)]
    pub toneMapped: bool,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
    /// Three.js layers, as Mesh.layers: a world sprite is drawn by the cameras whose masks share a bit with it (a screen sprite draws on every camera's frame).
    #[og::default(1)]
    pub layers: u32,
    #[og::group("Outline")]
    /// A pixel outline this many logical pixels wide round the texture's opaque texels (a diamond of whole pixels). A logical pixel is 1 / ArtPixels.unit world units, else a texel. 0 is none, or ArtLine.width under a contract with a unit for a texture the cook did not line. Untextured sprites take none.
    #[og::min(0)]
    #[og::max(4)]
    pub outline: f32,
    /// The outline's linear colour; at its default, the art contract's ArtLine.color when the line comes from the contract.
    #[og::default(0.02, 0.02, 0.03)]
    pub outlineColor: Color,
    #[og::group("Palette swap")]
    /// A palette swap: a texture of N rows of colours (load it as `kind pixel`), texel i of row r the colour of index i. The sprite draws its texture's index texture (the cook's `<id>#index`) through row paletteRow; flipbook frames swap too. 0 is none; a texture without one draws as it is, with a warning.
    pub palette: Texture,
    /// The row of `palette` drawn (past the last, the last).
    pub paletteRow: u32,
    #[og::group("Shader")]
    /// Draw through a material shader's hooks: a material from og.render.shaderMaterial (a shader of `mode hooks` or `mode sprite`). vertex_offset moves the quad's corners, surface_color changes its colour before the 2D light, surface_emissive adds light after it; surface_normal is not called. 0 is none.
    pub material: Material,
    #[og::group("Wind")]
    /// How much og.Wind moves the sprite's parts: 0 still, 1 as it blows. Its texture is cooked with `sway` in its import settings; the wood stands, the leaves lean and loop downwind (whole texels on pixel art). A flipbook, slices, a palette or a material draw it whole. Visual only.
    #[og::min(0)]
    /// Wind sway strength on cooked vegetation parts.
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
    /// 2D parallax scroll factor relative to camera motion (1,1 = world-locked; 0,0 = screen-locked; 0.3,0.3 = distant backdrop).
    #[og::default(1, 1)]
    pub parallax: Vector2,
}

/// Ghosts of the entity's og.Sprite: every `intervalTicks` ticks its pose (position, rotation, scale, frame, flips) is kept, and the last `count` are drawn behind it, fading from `opacity` to 0, tinted by color. A dash, a speed-up, a teleport. The history is world state (the og.sprite state block).
#[og::component]
pub struct Afterimage {
    /// How many ghosts.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(16)]
    pub count: u32,
    /// Ticks between ghosts.
    #[og::default(3)]
    #[og::min(1)]
    #[og::unit(ticks)]
    pub intervalTicks: u32,
    /// The newest ghost's alpha.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub opacity: f32,
    /// A linear tint (above 1 with additive, a glow).
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Add the ghosts instead of blending them.
    pub additive: bool,
    /// Record new ghosts; false lets the existing ones fade out.
    #[og::default(true)]
    pub active: bool,
}

/// The size text takes when og.render.text draws it, for centring, wrapping and layout.
#[og::returns("Refused for a dead font.")]
pub fn measureText(
    /// The world whose renderer owns the font.
    world: World,
    /// The font, text and size.
    desc: TextMeasureDesc,
) -> Result<TextMetrics> {
}

/// A box centred at the origin, as three.js BoxGeometry(width, height, depth).
#[og::desc]
pub struct BoxGeometryDesc {
    /// Its extent along x.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// Its extent along y.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// Its extent along z.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f32,
    /// Metres per repeat of its textures: each face shows them by its own size, unstretched, a 6 x 3 m wall with `tile: 1.5` four across and two up. 0 (the default) fits one picture to every face, whatever its size.
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    pub tile: f32,
    /// How many times a texture repeats across it, along u and v: the same on every face (`tile` sizes them by face, and uvRepeat multiplies that): its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160.
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// A rectangle in the xy plane facing +z, centred at the origin, as three.js PlaneGeometry(width, height); turn it -pi/2 about x for a floor.
#[og::desc]
pub struct PlaneGeometryDesc {
    /// Its extent along x.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// Its extent along y.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// How many times a texture repeats across it, along u and v: its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160.
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// A UV sphere centred at the origin, as three.js SphereGeometry(radius, widthSegments, heightSegments).
#[og::desc]
pub struct SphereGeometryDesc {
    /// Its radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Segments around the equator.
    #[og::default(32)]
    #[og::min(3)]
    pub widthSegments: u32,
    /// Rings from pole to pole.
    #[og::default(16)]
    #[og::min(2)]
    pub heightSegments: u32,
    /// How many times a texture repeats across it, along u and v: its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160.
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// Make a box geometry for og.Mesh. Physics can use it as a convex or triangle-mesh Collider.mesh too. Free it with og.render.destroyGeometry.
#[og::aliases("cube mesh, box mesh, three.js BoxGeometry")]
pub fn boxGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its extents and texture repeat.
    desc: BoxGeometryDesc,
) -> Result<Geometry> {
}

/// Make a plane geometry for og.Mesh. Physics can use it as a triangle-mesh Collider.mesh too. Free it with og.render.destroyGeometry.
pub fn planeGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its extents and texture repeat.
    desc: PlaneGeometryDesc,
) -> Result<Geometry> {
}

/// Make a sphere geometry for og.Mesh (give its body a sphere Collider, not this mesh). Free it with og.render.destroyGeometry.
pub fn sphereGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius, tessellation and texture repeat.
    desc: SphereGeometryDesc,
) -> Result<Geometry> {
}

/// The most point and spot lights one frame draws, among those in view; past it the ones brightest at the camera are kept.
pub const MAX_LIGHTS: u32 = 256;

/// The most point and spot lights that shade one screen cluster (a 1/16 by 1/9 tile of the view and one of 24 depth slices); past it the ones brightest at the camera are kept there.
pub const MAX_CLUSTER_LIGHTS: u32 = 64;

/// The UI's layer among screen sprites and screen text (SpriteDesc and TextDesc with screen): those at or below it draw under every og.ui element, those above it over every one, modals, toasts and the screen transition included, in their layers' order either way.
pub const UI_LAYER: i32 = 1000;

/// What the renderer can do on this device. Backend limits are reported here, never by missing members.
pub struct RenderCapabilities {
    #[og::group("Device")]
    /// The backend (none without a renderer).
    pub backend: RenderBackend,
    /// The feature set the renderer was made for (full without a renderer).
    pub tier: RenderTier,
    /// What the device can do under tier.
    pub caps: RenderCaps,
    /// Whether compute passes run (GPU culling, GPU particles).
    pub compute: bool,
    /// The antialiasing the device resolved RenderOptions.antialias to.
    pub antialias: Antialias,
    /// Whether this surface can be configured for extended-range (HDR) output. This is surface-path support, not a measurement of the monitor or current OS HDR headroom. False without a surface.
    pub hdrSupported: bool,
    /// Whether the surface presents extended range (RenderOptions.output): the tone curve ends at the headroom instead of SDR white and `(dynamic-range: high)` matches. False without a surface. Paint, ink and quantization stay SDR; captures are clipped SDR previews.
    pub hdr: bool,
    /// Whether the surface presents the Display P3 gamut, at standard or extended range (RenderOptions.output): CSS colours outside sRGB (`color(display-p3 …)`, a wide `oklch()`) keep their gamut and the UI's `(color-gamut: p3)` matches. False without a surface.
    pub wideGamut: bool,
    #[og::group("Lights and shadows")]
    /// How many point and spot lights one frame draws (MAX_LIGHTS on every tier).
    pub maxLights: u32,
    /// How many point and spot lights cast shadows in one frame (8); past it, the shadowed lights brightest at the camera keep theirs.
    pub maxShadowedLights: u32,
    #[og::group("Antialiasing")]
    /// The samples per pixel the scene is multisampled at, which caps RenderSettings.msaaSamples: 4 where antialias resolved to msaa4 when the renderer was made, 1 where it resolved to taa, fxaa or off, 0 without a renderer. It stays 4 while RenderSettings.msaaSamples 1 draws FXAA.
    pub maxMsaaSamples: u32,
    #[og::group("Target")]
    /// The render target width in device pixels.
    pub width: u32,
    /// The render target height in device pixels.
    pub height: u32,
    #[og::group("Stylisation")]
    /// The Stylise and MaterialStyle primitive groups this renderer draws, by name (pixel, posterize, dither, paint, watercolor, surfaceSpace, toon, outline, wireframe, ...). A look that uses one this list lacks still applies; that primitive is not drawn.
    pub stylise: List<String>,
    #[og::group("Reflections and targets")]
    /// Whether PostEffects.ssr draws: true with a renderer, false without one.
    pub ssr: bool,
    /// How many og.ReflectionProbe components one frame can draw: 16 on the full tier, 8 in WebGPU's compatibility mode and the mini-game tier, 4 on GL; RenderSettings.reflectionLayers draws at most this many.
    pub reflectionProbes: u32,
    /// Whether a render target made with `depth` gets its view's depth drawn: true with a renderer, false without one. The depth comes from the view's own depth prepass of its opaque meshes into a linear-depth colour target, never from its depth buffer.
    pub renderTargetDepth: bool,
    /// The largest side of a render target (the device's largest 2D texture).
    pub maxRenderTargetSize: u32,
    #[og::group("Post and fog")]
    /// The most custom post passes a frame runs: 8 on every tier, PostEffects.custom's capacity.
    pub maxCustomPosts: u32,
    /// How the volumetric fog (og.Fog and og.FogVolume where RenderSettings.volumetricFog draws it) is drawn on this device: a froxel grid or a raymarch along each pixel's view ray, each lit by the sun through its shadows and by the point, spot and rect lights around each sample (up to volumetricLights of them) through their shadows and cookies.
    pub volumetricFog: VolumetricFog,
    /// The most point, spot and rect lights that light one sample of the volumetric fog: those of its screen cluster, MAX_CLUSTER_LIGHTS (64) in the froxel grid, 8 in the raymarch, the brightest at the camera first.
    pub volumetricLights: u32,
    #[og::group("Cookies")]
    /// The most light cookie layers one frame draws (24 on every tier): a SpotLight.cookie takes one, a PointLight.cookie six, and a texture lights of one kind share takes its layers once. Cookies past it, in the order of their lights' entities, are not drawn, and the log warns.
    pub maxLightCookies: u32,
    #[og::group("Timing")]
    /// Whether the device times each render pass on the GPU (timestamp queries: Vulkan, Metal and D3D12 adapters that have them, WebGPU with `timestamp-query`; never in a publish build, which leaves the queries out): ProbeTimings.gpuPasses and the trace's gpu thread are filled only where it is true.
    pub gpuTimestamps: bool,
    #[og::group("Filtering")]
    /// The anisotropic filtering of sprites and og.ui's images (never text): 16 where the device filters anisotropically (WebGPU, Vulkan, Metal, DX12), 1 where it has none and on a software rasterizer, 0 without a renderer. Above 1 an image squeezed along one axis keeps the other's detail; at 1 it blurs.
    pub spriteAnisotropy: u32,
    #[og::group("Water")]
    /// How many water surfaces draw a planar reflection in one frame: RenderOptions.planarReflections (1 by default, at most 2), 0 without a renderer. A surface past it that asks reflects by the screen-space and sky reflections instead.
    pub planarReflections: u32,
    #[og::group("Optional features")]
    /// The optional lit features the renderer was made without (RenderOptions.without), in LitFeature's order: none of its lit shaders carries them and a scene that uses one draws without it. Empty by default and without a renderer.
    pub without: List<LitFeature>,
    /// The Upscaler variants this device draws under TAA: taau with any renderer, fsr3 where it has compute (every tier but gl: it needs no shader-f16 or subgroups and fits WebGPU's default limits); empty without a renderer. auto draws one of these.
    pub upscalers: List<String>,
    #[og::group("Transparency")]
    /// What RenderOptions.transparency resolved to on this device: linkedList only where it was asked for and the device writes storage from fragment shaders with room for one more storage buffer in its lit pipelines; weighted otherwise and without a renderer.
    pub transparency: Transparency,
    #[og::group("Crowds")]
    /// Whether og.CrowdAnimation crowds are culled (frustum and occlusion), given their level of detail and drawn on the GPU, tens of thousands at a time. Where false, and without a renderer, the CPU culls them: the same members, levels and frame at a higher CPU cost.
    pub gpuCrowds: bool,
    #[og::group("Decoding")]
    /// Whether og.load.environmentData reads OpenEXR (.exr): true on the native host, false on the web, whose module carries no EXR decoder (a Radiance .hdr loads on every host, and a cooked environment's .exr is converted by the cook, so a shipped game never needs this). Known without a renderer.
    pub exrDecode: bool,
    #[og::group("Visibility buffer")]
    /// Whether the visibility buffer draws the camera's small clusters of clustered meshes (rasterised in compute). False without a renderer and once the device refused the resolve (visibilityBufferRefused): those clusters then draw on the hardware path. True until the first frame with a clustered mesh.
    pub visibilityBuffer: bool,
    /// What the device said when it refused the visibility buffer's resolve pipelines (Chrome on the Pixel 10's PowerVR D-Series answers VK_ERROR_UNKNOWN), or null.
    pub visibilityBufferRefused: Option<String>,
    #[og::group("Visual simulation")]
    /// Whether visual bodies (og.Cloth, og.SoftBody and og.Garment with simulation visual) simulate here: the device runs compute. Where false they draw their rest shape, as their points read in the tick; false without a renderer.
    pub visualSimulation: bool,
    #[og::group("3D world")]
    /// Whether the renderer draws the 3D world: terrain, planar water (og.Water), 3D fluids, scattered copies and volumetric fog. Always true: every build has it, 2D games included, and a published game loads it on first use.
    pub world3d: bool,
}

/// The most og.ReflectionProbe components one frame samples, nearest the camera first (RenderSettings.reflectionLayers within RenderCapabilities.reflectionProbes); the rest are skipped.
pub const MAX_REFLECTION_PROBES: u32 = 16;

/// When a reflection probe's cube is rendered.
pub enum ReflectionProbeMode {
    /// Use the map from `og bake probes` for a static room. Without a matching map, capture on the first frame, once more when the light bouncing in the room has settled (four to ten seconds, as the room is large), and again when live sky light changes by two stops. In play a new capture comes in over a second; after a camera cut it is there at once. Stale rooms use the environment until refreshed, nearest first, one per frame.
    baked,
    /// Again every `interval` ticks, so moving things show in it (a cost per update of six faces).
    realtime,
}

/// A ReflectionProbeMode field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ReflectionProbeMode)]
pub struct ReflectionProbeMode;

/// A local reflection of a room or alcove. Put the probe near the centre and fit og.Volume to the walls. What stands inside the box, such as a lamp, is reflected where it stands; a map from `og bake probes` holds no distances and spreads it over the box face, so in a long box with a lamp close to the probe keep the live capture. For wet ground outdoors start with the screen reflections of og.PostEffects.ssr; add a probe for each sheltered space that needs reflections from outside the view.
///
/// Every lit surface inside the box samples a cube captured at the entity, projected onto the box and fading into the environment over og.Volume.fade past its faces. The volume turns with the entity; without one the reflection is everywhere, at infinity. The smallest overlapping probe wins. The capture leaves out the probe itself and reflections from other probes. A mesh around the probe hides the room from it: for one shiny object, stand the probe beside it, not inside.
#[og::component]
pub struct ReflectionProbe {
    /// The side of each cube face in texels; it is rounded to a power of two.
    #[og::default(128)]
    #[og::min(16)]
    #[og::max(1024)]
    pub resolution: u32,
    /// baked (a baked map or a cached room capture) or realtime (every intervalTicks ticks).
    pub mode: ReflectionProbeMode,
    /// With realtime: ticks between updates (1 is every frame).
    #[og::default(30)]
    #[og::min(1)]
    #[og::unit(ticks)]
    pub intervalTicks: u32,
    /// A multiplier on the probe's light.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Whether it is sampled.
    #[og::default(true)]
    pub visible: bool,
}

/// Create a standard material. Free it with og.render.destroyMaterial.
#[og::aliases(
    "PBR material, MeshStandardMaterial, Unity Standard shader, Godot StandardMaterial3D"
)]
pub fn standardMaterial(
    /// The world whose renderer owns the material.
    world: World,
    /// The parameters; omitted ones take three.js defaults.
    desc: StandardMaterialDesc,
) -> Result<Material> {
}

/// Free a material og.render.standardMaterial or og.render.shaderMaterial made: its parameters, its shader's and the renderer's bind groups (the textures it sampled stay theirs). Its handle then names nothing and is never given to another material; updateMaterial and the other calls refuse it. Not in a snapshot: restoring one taken before the free does not bring it back, and an og.Mesh that names it then draws nothing. Call it between ticks, after despawning what draws with it.
#[og::aliases("free material, dispose material, delete material, Material.dispose")]
#[og::returns(
    "Refused for a material not made at run time (a loaded model's goes with its bundle: og.load.release) or one destroyed, inside a system, or while a record still names it (the refusal names the record)."
)]
pub fn destroyMaterial(
    /// The world whose renderer owns the material.
    world: World,
    /// The material.
    material: Material,
) -> Result<Void> {
}

/// Change some parameters of a standard material.
#[og::returns("Refused for a dead material.")]
pub fn updateMaterial(
    /// The world whose renderer owns the material.
    world: World,
    /// The material.
    material: Material,
    /// The parameters to change; omitted ones keep their values.
    desc: StandardMaterialDesc,
) -> Result<Void> {
}

/// A material shader from og.load.shader (a `file.shader` declaration): WGSL hooks of the lit shader, or with `mode full` its own vertex and fragment entries, and the parameters they read.
#[og::handle]
pub struct Shader;

/// A Shader handle field (0 is none): a material shader og.load.shader answered, kept for og.render.shaderMaterial.
#[og::column(array = Uint32Array, stride = 2, value = Shader)]
pub struct Shader;

/// Create a standard material that draws with a material shader's hooks (vertex_offset, surface_color, surface_normal, surface_emissive), its parameters at their defaults. The hooks apply to skinned meshes too, and shadows and the depth prepass (ambient occlusion, outlines, depth of field) see the mesh where vertex_offset moved it and cut where surface_color's alpha falls below alphaTest. Free it with og.render.destroyMaterial.
#[og::returns("Refused for a shader not loaded in this world.")]
pub fn shaderMaterial(
    /// The world whose renderer owns the material.
    world: World,
    /// The shader.
    shader: Shader,
    /// The base material; omitted parameters take three.js defaults. A dissolve sets alphaTest so that alpha below it is cut.
    desc: StandardMaterialDesc,
) -> Result<Material> {
}

/// Give an existing material a material shader, or take it away with null: a loaded model's material (GltfInfo.materials) draws its skinned or static meshes through the hooks, with the shader's parameters at their defaults. Every mesh drawn with that material changes.
#[og::returns("Refused for a dead material or a shader not loaded in this world.")]
pub fn setMaterialShader(
    /// The world whose renderer owns the material.
    world: World,
    /// The material, from og.render.standardMaterial, og.render.shaderMaterial or a loaded glTF.
    material: Material,
    /// The shader, or null to draw the material plain again.
    shader: Option<Shader>,
) -> Result<Void> {
}

/// Set a parameter of a shader material, by the name its shader declares: a list with one number for float, two to four for vec2, vec3, vec4 and color.
#[og::returns(
    "Refused for a material without a shader or a parameter its shader does not declare."
)]
pub fn setShaderParam(
    /// The world whose renderer owns the material.
    world: World,
    /// A material made by og.render.shaderMaterial or given a shader by og.render.setMaterialShader.
    material: Material,
    /// The parameter's name.
    name: String,
    /// Its value; missing components are 0.
    value: List<f32>,
) -> Result<Void> {
}

/// Apply a look: every resource the look names is replaced whole (the fields it sets take its values, the rest the engine's defaults for the world's profile, so in 3D SSR and GI stay on unless it names them; PostEffects.flash and GlobalIllumination.allowed keep their own). It never changes the UI: the UI's pack and seeds are project.ts's `ui`. Resources it does not name are left as they are. Inside a system, the system must declare those resources among its writes, except the art contract's, which are left as they are when undeclared. A look that switches the stylisation starts TAA's history over.
#[og::returns(
    "Refused for a look not loaded in this world, one in a streaming group that is not resident (the reason names it), or a resource the system did not declare."
)]
pub fn applyLook(
    /// The world whose look changes.
    world: World,
    /// The look, from og.load.look.
    look: Look,
) -> Result<Void> {
}

/// Apply a graphics preset: write its row of RenderSettings' quality fields (the rest of RenderSettings keeps its values) and record it in RenderSettings.quality. Writing the record alone does not apply a preset. The defaults differ from medium: for example, three shadow cascades instead of two. After a frame, dump_render.quality shows its fields after display overrides and automatic scaling. The device caps shadowedLights by RenderCapabilities.maxShadowedLights and msaaSamples by maxMsaaSamples; the fields keep the row's value. Inside a system, the system must declare RenderSettings among its writes.
#[og::aliases("graphics quality, low medium high graphics, graphics options menu, quality preset")]
#[og::returns(
    "Refused for a world that is not alive, or inside a system that did not declare RenderSettings among its writes."
)]
pub fn applyQuality(
    /// The world whose RenderSettings change.
    world: World,
    /// The preset.
    preset: GraphicsQuality,
) -> Result<Void> {
}

/// How many frames a second the display draws at most (DisplaySettings.frameCap). The simulation's fixed tick is the same at every cap: a capped frame runs the ticks its time owes, and input is read on every display frame, drawn or not.
pub enum FrameCap {
    /// The device class's default: 60 on a phone or tablet (a coarse pointer), which halves the GPU's work on a 120 Hz ProMotion display for a game whose tick is 60 Hz or less; the display's own rate on a desktop. 30 with batterySaver.
    auto,
    /// Every frame the display shows (requestAnimationFrame): 120 on ProMotion, 144 and more on gaming monitors.
    display,
    /// At most 60 a second.
    fps60,
    /// At most 30 a second: the battery's choice, and a steady rate for a GPU that cannot hold 60.
    fps30,
    /// At most 120 a second: a 144 Hz or faster monitor held to a rate its GPU keeps.
    fps120,
    /// At most 144 a second: a 240 Hz monitor held to the gaming rate.
    fps144,
}

/// Which GPU the browser's adapter is asked for (requestAdapter's powerPreference), on a laptop with two. The adapter is made once, at the boot: a change applies on the next load (DisplayInfo.restartNeeded), which the web shell keeps for the page.
pub enum PowerPreference {
    /// The discrete GPU where there is one: the frame rate's choice.
    highPerformance,
    /// The integrated GPU: the battery's choice, cooler and quieter.
    lowPower,
}

/// The player's graphics settings, as a settings page shows them and og.render.setDisplay sets them: the graphics preset, the frame cap, battery saver, render scale and automatic quality, fullscreen and the GPU's power preference. Presentation only: none of it is in the world, so hashes, snapshots, saves and replays never see it. A headless run draws at scale 1. A connected shared-frame window applies the render scale to the 3D scene and keeps the output and UI at the window size. og.render.display(world).settings is the whole object to save.
#[og::desc]
pub struct DisplaySettings {
    #[og::group("Preset and frame rate")]
    /// The player's graphics preset: its row of quality fields (og.render.applyQuality's table) is drawn in place of RenderSettings', which keep the game's values. Null draws the game's own RenderSettings quality.
    pub quality: Option<GraphicsQuality>,
    /// The most frames a second (auto: 60 on phones, the display's rate on desktops).
    pub frameCap: FrameCap,
    /// Save power: at most 30 frames a second whatever frameCap says, the render scale at most 0.75, and automatic quality as on. For a phone on battery or a player who asks for it.
    pub batterySaver: bool,
    #[og::group("Resolution and automatic quality")]
    /// The 3D scene's resolution as a fraction of the display's: below 1 it is drawn smaller and scaled up (bilinearly, or temporally under TAA), above 1 supersampled; the UI, screen text and screen sprites stay at the display's resolution. With autoQuality it is the most automatic quality draws at.
    #[og::default(1)]
    #[og::min(0.5)]
    #[og::max(2)]
    pub renderScale: f32,
    /// Lower the render scale (and then, where autoPresetSteps allows, the graphics preset) while frames take longer than the frame cap's interval, and raise them again when there is room, with hysteresis so it never oscillates. False draws at renderScale and RenderSettings exactly.
    #[og::default(true)]
    pub autoQuality: bool,
    /// The least render scale automatic quality lowers to.
    #[og::default(0.5)]
    #[og::min(0.5)]
    #[og::max(2)]
    pub autoMinScale: f32,
    /// Graphics preset steps automatic quality may take below the game's RenderSettings once the scale is at autoMinScale: 1 caps every quality field at the medium row, 2 at the low row; 0 never touches the quality. RenderSettings keeps its values: the cap applies when the frame is drawn.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    pub autoPresetSteps: u32,
    #[og::group("Comfort")]
    /// For eyes that flashes hurt. A full-screen flash (og.PostEffects.flash, a composed effect's `screen` element) lays at most a tenth of its colour over the picture; `screen` elements neither invert the picture nor move its brightness or contrast further than a tenth; a composed effect's lights swell and sink over a third of a second instead of flickering, and its lightning takes a new path at most three times a second; cameras shake a quarter as far. What else a game blinks (its own lights, particles, sprites) it still has to spare.
    pub reduceFlashing: bool,
    #[og::group("Cloth detail")]
    /// Draw segments per coarse Cloth or SoftBody edge where the device has compute and vertex storage: 0 selects two, 1 to 8 that many (its square of triangles per solve triangle, crack-free Phong tessellation). Points, snapshots and hashes are unchanged. Automatic quality caps it at two, then one.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(8)]
    pub clothSubdivisions: u32,
    #[og::group("Window and GPU")]
    /// The page fills the screen: the web shell asks for fullscreen (on the player's click on the settings page, or their next press when the browser wanted a gesture) and leaves it when false. The page leaving fullscreen itself (Escape) turns it off.
    pub fullscreen: bool,
    /// The GPU the next load asks for (highPerformance or lowPower): the adapter is chosen once, at the boot, so a change shows DisplayInfo.restartNeeded until the page loads again.
    pub powerPreference: PowerPreference,
}

/// The GPU memory the renderer holds, counted where it creates each texture and buffer (sizes as allocated, without the driver's alignment and padding).
pub struct GpuMemory {
    /// The scene's textures (every mip level as uploaded), texture arrays, environment maps, palettes, colour LUTs and the image-based light.
    #[og::unit(bytes)]
    pub textures: f64,
    /// The meshes' vertex and index buffers and their skins.
    #[og::unit(bytes)]
    pub meshes: f64,
    /// Textures drawn into: og.render.renderTarget's, the frame's targets at the scene's size (the render scale included), the output, TAA's history, the shadow maps, the UI's glass, the reflection probes' faces and the volumetric fog.
    #[og::unit(bytes)]
    pub renderTargets: f64,
    /// The renderer's own buffers: instances, uniforms, light tables.
    #[og::unit(bytes)]
    pub buffers: f64,
    /// Resident crowd impostor atlases including mips, already in textures.
    #[og::unit(bytes)]
    pub crowdAtlases: f64,
    /// Shared multisampled crowd bake workspace, already in renderTargets.
    #[og::unit(bytes)]
    pub crowdWorkspace: f64,
    /// Textures, meshes, render targets and buffers, counted once.
    #[og::unit(bytes)]
    pub total: f64,
    /// The total by what it is for, the largest first.
    pub parts: List<GpuMemoryPart>,
}

/// What one use of the GPU memory takes (GpuMemory.parts).
pub struct GpuMemoryPart {
    /// What it is for, as `mesh vertices`, `shadow maps` or `material packs`.
    pub name: String,
    /// What it takes.
    #[og::unit(bytes)]
    pub bytes: f64,
}

/// What the display draws now (og.render.display): the settings, and what they resolved to on this device.
pub struct DisplayInfo {
    /// The settings og.render.setDisplay last set (the defaults before).
    pub settings: DisplaySettings,
    /// Whether the host presents to a display, including a connected shared-frame window. False for headless runs.
    pub presenting: bool,
    /// The frame cap resolved: 30, 60, or 0 for the display's rate.
    pub maxFps: u32,
    /// The display's refresh rate as measured (requestAnimationFrame's interval); 0 where unknown.
    pub displayHz: f32,
    /// The render scale the scene is drawn at now (automatic quality's, within its bounds).
    pub renderScale: f32,
    /// The preset steps automatic quality has taken below RenderSettings (0: none).
    pub presetSteps: u32,
    /// The 3D scene's width in device pixels (the display's times the render scale).
    pub sceneWidth: u32,
    /// Its height.
    pub sceneHeight: u32,
    /// The frame time automatic quality reads, smoothed: the GPU's where timed, else the interval between frames; 0 before a frame.
    pub frameMs: f32,
    /// How many times the GPU device was lost and the renderer made again on a new one (iOS Safari loses it after the page was in the background or under memory pressure). The game goes on: the next frame draws the world as it is, every mesh and texture uploaded again from the loaded assets.
    pub deviceLosses: u32,
    /// The GPU memory the renderer holds; null without a renderer.
    pub gpu: Option<GpuMemory>,
    /// Whether the host synchronizes presentation with the display refresh. True for a browser canvas. A shared-frame producer reports false because the receiving window controls its own swapchain.
    pub vsync: bool,
    /// The page is fullscreen now, as the host last reported it.
    pub fullscreen: bool,
    /// The power preference the GPU adapter was made with at the boot (highPerformance on a native run).
    pub powerPreference: PowerPreference,
    /// settings.powerPreference differs from the adapter's: it applies on the next load (a settings page says so).
    pub restartNeeded: bool,
}

/// Set the player's graphics settings (DisplaySettings: preset, frame cap, battery saver, render scale, automatic quality, fullscreen, power preference). A call merges over the current settings: only the fields it names change, so a settings screen sets the one the player moved without restating the rest (og.render.resetDisplay goes back to the defaults). Applied from the next frame (the power preference at the next load); presentation only, so it is allowed inside any system and never changes the simulation.
#[og::returns("Refused for a world that is not alive.")]
pub fn setDisplay(
    /// The world whose display it is.
    world: World,
    /// The settings to change: fields left out keep their values (the defaults before any call), so a game that sets its frame cap keeps the player's render scale; quality null is the game's own.
    settings: DisplaySettings,
) -> Result<Void> {
}

/// Put every graphics setting back to its default (DisplaySettings' zero value: the game's own quality, frame cap auto, render scale 1, automatic quality on, no battery saver, windowed, high performance): a settings page's Reset to defaults. Applied from the next frame like og.render.setDisplay; a power preference that changes back applies at the next load.
#[og::returns("Refused for a world that is not alive.")]
pub fn resetDisplay(
    /// The world whose display it is.
    world: World,
) -> Result<Void> {
}

/// What the display draws now: the settings, the frame cap resolved, the render scale automatic quality chose, the scene's size, the device losses survived, the GPU memory, and what the browser decides (vsync, fullscreen now, the adapter's power preference and whether a restart is needed).
#[og::returns(
    "Null when the world has no engine, or when its renderer is in use and cannot be read at that moment."
)]
pub fn display(
    /// The world asked.
    world: World,
) -> Option<DisplayInfo> {
}

/// The look last applied (by og.render.applyLook or GameDesc.look), as og.load.lookInfo describes it; null before any.
pub fn look(
    /// The world asked.
    world: World,
) -> Option<LookInfo> {
}

/// The renderer's tier and limits on this device.
pub fn capabilities(
    /// The world whose renderer is asked.
    world: World,
) -> RenderCapabilities {
}

/// Draw text this frame. Systems and commands may call it; the list is cleared at every tick, so submit it every tick the text should show. Multi-page fonts are drawn page by page with one layout.
#[og::aliases("draw text, world text, label")]
#[og::returns("Refused for a dead font.")]
pub fn text(
    /// The world whose renderer draws it.
    world: World,
    /// The font, text, placement and colour.
    desc: TextDesc,
) -> Result<Void> {
}
