//! A game's art contract: what every asset of its style holds, as seven resources a look sets beside the render ones: ArtPalette, ArtPixels, ArtTexels, ArtShape, ArtLine, ArtMotion and ArtCamera. A style is the assets, not a filter on the frame.
//! Every field is no constraint at its zero value, so a look without these blocks cooks and draws as before. Writing them changes neither the frame nor the simulation; the cook reads the contract of project.ts's `look`.
#![og::module(art, core(ArtRotation, ArtFilter, ArtMips, ArtNormals))]

/// How the style's pixel art turns (ArtPixels.rotation).
pub enum ArtRotation {
    /// No constraint: sprites turn with their texture's filter.
    free,
    /// Rotated with nearest sampling: pixels stay square and hard, with the jagged edges of a rotated grid.
    nearest,
    /// Rotated through the cleanEdge filter (torcado, MIT): no blur and no jaggies, the edges of the art redrawn at the angle.
    cleanEdge,
    /// Rotations baked into the sheet, ArtPixels.rotationSteps of them per turn, each redrawn as pixel art: the sprite shows the nearest one and never turns between.
    prerotated,
}

/// An ArtRotation field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ArtRotation)]
pub struct ArtRotation;

/// How the style's textures are sampled (ArtTexels.filter).
pub enum ArtFilter {
    /// No constraint: each texture's own import settings.
    any,
    /// Nearest: texels stay square and crisp up close, as low-resolution 3D and pixel art.
    nearest,
    /// Linear: texels blend smoothly.
    linear,
}

/// An ArtFilter field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ArtFilter)]
pub struct ArtFilter;

/// The mip maps of the style's textures (ArtTexels.mips).
pub enum ArtMips {
    /// No constraint: each texture's own import settings.
    any,
    /// A full mip chain: no shimmer in the distance.
    full,
    /// The base level only: texels stay as crisp far away as near, as on early 3D hardware.
    none,
}

/// An ArtMips field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ArtMips)]
pub struct ArtMips;

/// How the style's models are shaded across their faces (ArtShape.normals).
pub enum ArtNormals {
    /// No constraint: each model's own normals.
    any,
    /// Smooth: vertex normals averaged over the faces that share them, soft forms.
    smooth,
    /// Flat: one normal per face, every facet visible (faceted low poly, paper craft, voxels).
    flat,
    /// Split where neighbouring faces meet at more than ArtShape.normalAngle: hard edges stay hard, curves stay smooth.
    angle,
}

/// An ArtNormals field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ArtNormals)]
pub struct ArtNormals;

/// Where the style's line lies against a shape (ArtLine.place).
pub enum ArtLinePlace {
    /// Round the shape: the line grows the silhouette by its width.
    outside,
    /// On the shape's own edge pixels: its size is unchanged.
    inside,
    /// Centred on the edge: half outside, half inside.
    both,
}

/// An ArtLinePlace field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ArtLinePlace)]
pub struct ArtLinePlace;

/// The brush a sprite's baked line is drawn with (ArtLine.brush), as Pixelorama's outline effect draws it: which texels within ArtLine.width of the shape's edge take the line.
pub enum ArtBrush {
    /// The texels within width steps along the grid (|dx| + |dy| at most width): a 1-pixel line touches the four sides and leaves the corners, the classic pixel-art outline.
    diamond,
    /// The texels within a disc of radius width + 0.5: rounder corners on wide lines.
    circle,
    /// Every texel within width across and down: the line fills the corners, so a 1-pixel line touches all eight neighbours.
    square,
}

/// An ArtBrush field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ArtBrush)]
pub struct ArtBrush;

/// The projection of the style's camera (ArtCamera.projection).
pub enum ArtProjection {
    /// No constraint: the camera as the game makes it.
    any,
    /// Perspective: far things smaller.
    perspective,
    /// Orthographic: every distance at one scale (2D, isometric, top-down tactics).
    orthographic,
}

/// An ArtProjection field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ArtProjection)]
pub struct ArtProjection;

/// The style's colours: the palette the assets' texels sit on, how many a single asset may use, how many shades a hue ramps through, which colours are kept for signals, and how two colours mix where a tone falls between them. The frame's own quantise is Stylise.palette; this is what the assets are made of, 2D and 3D alike. Every field is no constraint at its zero value.
#[og::aliases(
    "colour palette, color palette, limited palette, palette lock, colour scheme, swatches"
)]
#[og::resource]
pub struct ArtPalette {
    /// The palette (og.load.palette of a `.hex` or GIMP `.gpl` file; a look names one under assets/ or a built-in `@palettes/<name>`); 0 is none, any colour.
    pub colors: Palette,
    /// Every opaque texel is exactly a colour of colors (indexed colour, as hand-placed pixel art); false lets texels between them (shading, filtering) and holds only the hues to the palette.
    pub strict: bool,
    /// The most distinct colours one asset (a sprite sheet, a texture, a model's colours) may use; 0 is no limit.
    #[og::min(0)]
    #[og::max(256)]
    pub maxColors: u32,
    /// The most shades one hue ramps through from its shadow to its highlight (3 or 4 for 8-bit art, 4 to 6 for 16-bit); 0 is no limit.
    #[og::min(0)]
    #[og::max(32)]
    pub rampSteps: u32,
    /// The colours of colors kept for signals (the player, danger, the goal, a pickup), by their index in the palette (0 its first colour): scenery and backgrounds stay off them. A look gives them on one line (`accents 3 7`); empty keeps none.
    pub accents: List<u32, 8>,
    /// How an asset mixes the two nearest colours where a tone falls between them: none in flat bands (the zero value), or an ordered or noise pattern as Stylise.dither.
    pub dither: DitherPattern,
}

/// The style's pixel grid for 2D art: one logical pixel size for every sprite, tile and backdrop, the resolution the art is drawn for, the cell sizes sprites come in, how pixel art turns and whether it stands on whole pixels. The frame's grid is Stylise.pixelHeight; this is what the assets are drawn at. Every field is no constraint at its zero value.
#[og::resource]
pub struct ArtPixels {
    /// Logical pixels per metre (per world unit in 2D): one pixel of every sprite, tile and backdrop covers 1/unit metres, so no two assets show pixels of different sizes (16 with 16-pixel tiles one metre wide); 0 is no constraint.
    #[og::min(0)]
    #[og::max(4096)]
    pub unit: f32,
    /// The rows of the logical resolution the art is drawn for, as Stylise.pixelHeight counts them (180, 224, 240); 0 is no constraint.
    #[og::min(0)]
    #[og::max(2160)]
    pub logicalHeight: u32,
    /// The cell sizes, in logical pixels, a sprite, a flipbook frame or a tile may have: each side is one of them (`spriteSizes 16 32` takes 16 x 16, 16 x 32 and 32 x 32). A look gives them on one line; empty is any size.
    pub spriteSizes: List<u32, 8>,
    /// How pixel art turns: free (no constraint), nearest, cleanEdge, or prerotated in rotationSteps.
    pub rotation: ArtRotation,
    /// With rotation prerotated: the rotations baked per full turn (8 is one every 45 degrees); 0 is none.
    #[og::min(0)]
    #[og::max(64)]
    pub rotationSteps: u32,
    /// Sprites and tiles stand on whole logical pixels: their positions are multiples of 1/unit metres, so no pixel of the art lies between two of the grid.
    pub snap: bool,
}

/// The style's texel density on 3D surfaces: one density for the whole world, so no model is sharper or blurrier than its neighbours, the largest texture, and how textures are filtered and mipped. Every field is no constraint at its zero value.
#[og::resource]
pub struct ArtTexels {
    /// Texels per metre on the surfaces of 3D models (a 2 m character at 64 texels per metre takes a 128-texel-tall texture); 0 is no constraint.
    #[og::min(0)]
    #[og::max(16384)]
    pub density: f32,
    /// The longest side of any texture of the style, in texels (256 for low-resolution 3D); 0 is no limit.
    #[og::min(0)]
    #[og::max(16384)]
    pub maxSize: u32,
    /// How the style's textures are sampled: any (no constraint), nearest or linear.
    pub filter: ArtFilter,
    /// Their mip maps: any (no constraint), full or none.
    pub mips: ArtMips,
}

/// The style's shape language for 3D models: triangle budgets, how faces are shaded, bevelled edges, a voxel grid and the smallest feature a silhouette keeps. Every field is no constraint at its zero value (normalAngle matters only with normals angle).
#[og::resource]
pub struct ArtShape {
    /// The most triangles one prop may have (50 to 500 for faceted low poly); 0 is no budget. An effect's mesh (`conform effect` in its import settings) has none.
    #[og::min(0)]
    pub propFaces: u32,
    /// The most triangles one character may have; 0 is no budget.
    #[og::min(0)]
    pub characterFaces: u32,
    /// How models are shaded across their faces: any (no constraint), smooth, flat, or angle (split past normalAngle).
    pub normals: ArtNormals,
    /// With normals angle: the angle between two faces past which their edge is shaded hard.
    #[og::default(30)]
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub normalAngle: f32,
    /// Hard edges rounded by a chamfer of this radius (clay, toys, diorama pieces); 0 is none.
    #[og::min(0)]
    #[og::unit(m)]
    pub bevel: f32,
    /// With normals flat: neighbouring faces within this angle of their facet's normal shade as one facet, one normal and one baked colour, so a gently curved ground is a few broad planes, not a pattern of triangles. 0 is every triangle its own facet.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub facetAngle: f32,
    /// Models built of cubes of this edge (voxel worlds); 0 is no voxel grid.
    #[og::min(0)]
    #[og::unit(m)]
    pub voxel: f32,
    /// The thinnest feature a model's silhouette keeps at the style's scale: thinner detail does not read and is left out; 0 is no constraint.
    #[og::min(0)]
    #[og::unit(m)]
    pub silhouette: f32,
    /// How soft the volumes of generated shapes are, 0 to 1: crowns in full round lobes, rocks and cliffs with worn, swelling faces, hills without small folds. 0 is as the material breaks or is cut. With simplicity and exaggeration it is the style's shape language: every generator the cook runs (file.model plants, props and rocks, file.terrain) builds its shapes from the three, so one description makes a realistic oak or a storybook one.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub roundness: f32,
    /// How much secondary detail generated shapes leave out, 0 to 1, and with it triangles: twigs, chips, cracks, small ledges. 0 is all of it, 1 only the shapes that read from afar. From 0.8 a tree's or shrub's crown is a few masses edged with leaves, not leaves.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub simplicity: f32,
    /// How far generated shapes push their proportions, 0 to 1: a stout trunk under a wide crown, large flowers, broad beds in a cliff. 0 is life's.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub exaggeration: f32,
}

/// The style's line: the outline round its sprites and meshes, its colour, where it lies against the shape and how it thins with distance. The frame's own lines are MaterialStyle.outlineWidth and Stylise.ink; this is the line the assets carry. Every field is no constraint at its zero value (color matters only with a width).
#[og::resource]
pub struct ArtLine {
    /// The line's width: in logical pixels round a sprite (1 is one dark pixel round the shape), in pixels at distanceFalloff round a mesh (as MaterialStyle.outlineWidth); 0 is no line.
    #[og::min(0)]
    #[og::max(32)]
    pub width: f32,
    /// The line's colour (linear; a look may write an sRGB "#rrggbb").
    #[og::default(0.02, 0.02, 0.03)]
    pub color: Color,
    /// Where the line lies against the shape: outside (the zero value), inside, or both.
    pub place: ArtLinePlace,
    /// Round a mesh: the distance at which the line is width wide, nearer wider and farther thinner (as MaterialStyle.outlineDistance); 0 keeps one width.
    #[og::min(0)]
    #[og::unit(m)]
    pub distanceFalloff: f32,
    /// Round a sprite: the brush the cook draws the line into its cells with: diamond (the zero value), circle or square.
    pub brush: ArtBrush,
}

/// The style's motion: animation held on steps as hand animation is, how many frames a clip may hold, and how much squash and stretch its movement takes. Every field is no constraint at its zero value.
#[og::resource]
pub struct ArtMotion {
    /// Clips and flipbooks advance this many times a second whatever the tick, holding each pose between (12 is on twos at 24 fps, 8 on threes); 0 is smooth, no constraint.
    #[og::min(0)]
    #[og::max(120)]
    #[og::unit(hz)]
    pub stepFps: f32,
    /// The most frames one clip or flipbook may hold; 0 is no limit.
    #[og::min(0)]
    pub maxFrames: u32,
    /// The default squash and stretch of the style's movement: og.tween.squash's impact where a call leaves it out, 0.5 the preset's own (1.25, 0.8), 1 as rubber hose (1.5, 0.6); 0 is no constraint (the preset's own).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub squash: f32,
}

/// The style's camera: its projection, a fixed angle (side-on, top-down, the isometric presets), the range of its field of view and whether a 2D camera moves by whole pixels. Every field is no constraint at its zero value (pitch and yaw matter only with fixedAngle).
#[og::resource]
pub struct ArtCamera {
    /// The projection: any (no constraint), perspective or orthographic.
    pub projection: ArtProjection,
    /// The camera keeps one angle, pitch and yaw: false is no constraint.
    pub fixedAngle: bool,
    /// With fixedAngle: how far below the horizon the camera looks (0 side-on, 90 straight down, 30 the 2:1 pixel isometric, 35.264 true isometric).
    #[og::min(-90)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub pitch: f32,
    /// With fixedAngle: its turn about the vertical axis (45 for isometric).
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub yaw: f32,
    /// The narrowest vertical field of view a perspective camera of the style takes; 0 is no limit.
    #[og::min(0)]
    #[og::max(179)]
    #[og::unit(deg)]
    pub fovMin: f32,
    /// The widest vertical field of view a perspective camera of the style takes; 0 is no limit.
    #[og::min(0)]
    #[og::max(179)]
    #[og::unit(deg)]
    pub fovMax: f32,
    /// A 2D camera moves and zooms by whole logical pixels only (ArtPixels.unit), as Stylise.pixelSnap does the frame's: pixel art never shimmers as it scrolls.
    pub pixelPerfect: bool,
}
