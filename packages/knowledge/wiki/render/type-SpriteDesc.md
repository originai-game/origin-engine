<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-SpriteDesc"></a>

### `SpriteDesc` (desc struct)

A textured or solid quad in the world's xy plane facing +z (or turned to the camera, `facing`), drawn this frame only (immediate mode, as og.render.text): submit it every tick it should show. Sprites and text are sorted by layer and drawn over the 3D scene.

A desc: every field may be omitted and takes its default; `{}` is valid.

#### Image

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `texture` | `Texture \| null` | `null` | — | — | — | The texture from og.load.texture; null draws a solid quad of the colour. |
| `array` | `TextureArray \| null` | `null` | — | — | — | Draw from a layer of this texture array (og.load.textureArray) instead of `texture`: every sprite of one array is one draw whichever layer each shows. World and screen sprites alike, with flash, glow, blend and 2D lighting as a textured sprite. null uses `texture`. |
| `arrayLayer` | `number` | `0` | — | — | — | With `array`: the layer drawn, 0 to the array's layers minus 1 (refused past it). `uv` is the region within the layer. |

#### Placement

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where the anchor point is. |
| `width` | `number` | `1` | ≥ 0 | `m` | — | Its width in world units. |
| `height` | `number` | `1` | ≥ 0 | `m` | — | Its height in world units. |
| `anchor` | `Vector2` | `{ x: 0.5, y: 0.5 }` | — | — | — | The point of the quad at `position`, as a fraction of its size from the bottom-left corner: (0.5, 0.5) is the centre. |
| `rotation` | `number` | `0` | — | `rad` | — | Counter-clockwise rotation about the anchor. |

#### Colour

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | A linear colour multiplied with the texture. |
| `opacity` | `number` | `1` | 0 … 1 | — | — | The alpha. |
| `uv` | `[number, number, number, number] \| null` | `null` | — | — | — | The texture region drawn, [u0, v0, u1, v1] with v down; null is the whole texture (a sheet's frame for animation). |

#### Order

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `layer` | `number` | `0` | — | — | — | Draw order among sprites and text; higher draws on top. |

#### Effects

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flash` | `number` | `0` | 0 … 1 | — | — | A hit flash: the colour mixed towards flashColor by this much, keeping the alpha. |
| `flashColor` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The flash's linear colour. |
| `glow` | `number` | `0` | ≥ 0 | — | — | Strength in the 2D glow buffer (PostEffects.glow); 0 none. |
| `blend` | `Blend` | `"alpha"` | — | — | — | Alpha (the default) or additive. |

#### Shadows and light

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `castShadow` | `boolean` | `false` | — | — | — | Block 2D light (Lighting2D) with the sprite's rectangle. |
| `dropShadow` | `number` | `0` | 0 … 1 | — | — | A drop shadow this dark (0 none, 0.5 typical): the sprite's shape in black, flattened along the sun (the og.DirectionalLight drawn) onto the ground (dropShadowHeight, or the og.Terrain), drawn before its layer's sprites, faded in the sun's shadow; none with the sun set. |
| `dropShadowHeight` | `number` | `0` | — | `m` | — | The height of the level ground the drop shadow lies on (a floor, a deck, a step); 0 with no terrain is y = 0. Where an og.Terrain under the anchor is higher, the shadow lies on it: on the plane fitted to its slope, or bent over a hollow or a ridge narrower than the shadow. |
| `toneMapped` | `boolean` | `true` | — | — | — | As three.js Material.toneMapped: true draws the sprite through exposure, bloom and the tone curve. false keeps its colours as given (clamped 0 to 1), still placed, depth tested and sorted, outside exposure, bloom, fog and the curve; grade and screen effects apply. Additive sprites always tone map. |

#### Billboard and flips

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `facing` | `SpriteFacing` | `"none"` | — | — | — | A billboard: none keeps the quad in the world's xy plane; camera turns it into the view plane of each camera that draws it; cameraY stands it upright turned about y towards the camera. World sprites only; see SpriteFacing for sorting, culling and its drop shadow. |
| `flipX` | `boolean` | `false` | — | — | — | Mirror the region left to right. |
| `flipY` | `boolean` | `false` | — | — | — | Mirror the region top to bottom. |

#### Sort

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sortY` | `boolean` | `false` | — | — | — | Within its layer, draw by y: lower on the screen draws in front (top-down games). |

#### Nine-slice

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `slice` | `[number, number, number, number] \| null` | `null` | — | — | — | Nine-slice: [left, top, right, bottom] insets in texture pixels of the region; the corners keep their size (sliceScale world units per pixel), edges and centre stretch. null draws it whole. |
| `sliceScale` | `number` | `0.0625` | ≥ 0 | — | — | Nine-slice: world units (CSS pixels on screen) per texture pixel of the insets. |

#### Screen space

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `screen` | `boolean` | `false` | — | — | — | Draw in screen space over the finished frame: position in CSS pixels from the top left, y down, width and height in CSS pixels, anchor from the top left, rotation clockwise; never tone mapped, blurred or depth tested. flash, glow, blend and castShadow are world-only. UI_LAYER splits it from og.ui. |
| `clip` | `[number, number, number, number] \| null` | `null` | — | — | — | Screen sprites: cut to [x, y, width, height] in CSS pixels; null draws it whole. |

```rust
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
```

<sub>Module `render` line 2860</sub>
