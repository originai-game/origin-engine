<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Sprite"></a>

### `og.Sprite` (component)

A sprite drawn every frame at the entity's MatrixWorld (its xy and z, its rotation about z, in the xy plane or turned to the camera by `facing`; its scale multiplies width and height, so squash and stretch is a tween of og.Transform.scale). With an og.Flipbook on the entity, the texture (or an `array true` sheet's texture array layer), region and anchor come from the flipbook's current frame.

Sorted with the immediate sprites and text by layer, then (sortY) by y, then texture: one draw per run of one texture. Tile layers draw before the sprites of their layer.

Also known as: 2D image, SpriteRenderer, Sprite2D

Token `og.Sprite`, registered under the schema name `og.Sprite`; its value type is `Sprite`.

#### Image

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `texture` | `Texture` | `0` | — | — | — | The texture (og.load.texture); 0 draws a solid quad of the colour. |
| `array` | `TextureArray` | `0` | — | — | — | Draw from a layer of this texture array (og.load.textureArray) instead of `texture`; 0 uses `texture`. Every sprite of one array is one draw whichever layer each shows. While the array's streaming group is not resident the sprite draws nothing. |
| `arrayLayer` | `number` | `0` | — | — | — | With `array`: the layer drawn (past the last layer, the last). uvMin and uvMax are the region within the layer; a nine-slice measures the layer. |

#### Size and anchor

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `1` | ≥ 0 | `m` | tunable | Its width in world units (times Transform.scale.x). |
| `height` | `number` | `1` | ≥ 0 | `m` | tunable | Its height in world units (times Transform.scale.y). |
| `anchor` | `Vector2` | `{ x: 0.5, y: 0.5 }` | — | — | worldspace `none` | The point of the quad at the entity's position, as a fraction from the bottom-left corner: (0.5, 0) stands it on its feet. A flipbook frame's pivot replaces it. |

#### Colour and region

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | A linear colour multiplied with the texture. |
| `opacity` | `number` | `1` | 0 … 1 | — | tunable | The alpha. |
| `uvMin` | `Vector2` | `{ x: 0, y: 0 }` | — | — | worldspace `none` | The texture region's top-left corner, v down. |
| `uvMax` | `Vector2` | `{ x: 1, y: 1 }` | — | — | worldspace `none` | The texture region's bottom-right corner, v down. |

#### Order and facing

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `layer` | `number` | `0` | — | — | — | Draw order among sprites, tiles and text; higher draws on top. |
| `sortY` | `boolean` | `false` | — | — | — | Within its layer, lower y draws in front: top-down characters, props and trees overlap by their feet. |
| `facing` | `SpriteFacing` | `"none"` | — | — | — | A billboard (SpriteDesc.facing): none keeps the quad in the world's xy plane; camera turns it into each camera's view plane; cameraY stands it upright turned about y towards the camera, for trees and characters in a 3D set. Its afterimages face as it does; its blob shadow stays flat. |
| `flipX` | `boolean` | `false` | — | — | — | Mirror left to right (a character facing left). |
| `flipY` | `boolean` | `false` | — | — | — | Mirror top to bottom. |

#### Effects

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flash` | `number` | `0` | 0 … 1 | — | tunable | A hit flash: the colour mixed towards flashColor by this much (og.tween.flash fades it out). |
| `flashColor` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The flash's linear colour. |
| `glow` | `number` | `0` | ≥ 0 | — | — | Strength in the 2D glow buffer (PostEffects.glow); 0 none. |
| `blend` | `Blend` | `"alpha"` | — | — | — | Alpha (the default) or additive. |

#### 2D light

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `castShadow` | `boolean` | `false` | — | — | — | Block 2D light (Lighting2D) with the sprite's rectangle. |

#### Nine-slice

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sliceX` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | Nine-slice: the left and right insets in texture pixels of the region (0 0 with sliceY 0 0 draws it whole). World panels, health bars, speech bubbles. |
| `sliceY` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | Nine-slice: the top and bottom insets in texture pixels. |
| `sliceScale` | `number` | `0.0625` | ≥ 0 | — | — | Nine-slice: world units per texture pixel of the insets. |

#### Shadows

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shadow` | `number` | `0` | 0 … 1 | — | tunable | A soft blob shadow on the ground under the sprite's anchor, this dark (0 none, 0.4 typical), drawn under every sprite of its layer. |
| `shadowSize` | `Vector2` | `{ x: 0, y: 0 }` | ≥ 0 | `m` | — | The blob's width and height; 0 0 is 0.8 by 0.3 of the sprite's width. |
| `shadowOffset` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | — | The blob's centre relative to the anchor. |
| `dropShadow` | `number` | `0` | 0 … 1 | — | tunable | A drop shadow this dark (0 none, 0.5 typical): the sprite's shape flattened along the sun onto the ground under it (dropShadowHeight, or the og.Terrain there), faded where that ground lies in the sun's shadow, drawn before every sprite of its layer (SpriteDesc.dropShadow). |
| `dropShadowHeight` | `number` | `0` | — | `m` | — | The height of the level ground the drop shadow lies on; where an og.Terrain under the anchor is higher, the terrain (SpriteDesc.dropShadowHeight). |

#### Visibility

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `toneMapped` | `boolean` | `true` | — | — | — | As three.js Material.toneMapped: false keeps the sprite's colours as given, outside exposure, bloom, fog and the tone curve, still placed and depth tested in the world (SpriteDesc.toneMapped): speech bubbles and markers that must not blow out at dusk. Alpha blending only. |
| `visible` | `boolean` | `true` | — | — | — | Whether it is drawn. |
| `layers` | `number` | `1` | — | — | — | Three.js layers, as Mesh.layers: a world sprite is drawn by the cameras whose masks share a bit with it (a screen sprite draws on every camera's frame). |

#### Outline

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `outline` | `number` | `0` | 0 … 4 | — | — | A pixel outline this many logical pixels wide round the texture's opaque texels (a diamond of whole pixels). A logical pixel is 1 / ArtPixels.unit world units, else a texel. 0 is none, or ArtLine.width under a contract with a unit for a texture the cook did not line. Untextured sprites take none. |
| `outlineColor` | `Color` | `{ r: 0.02, g: 0.02, b: 0.03 }` | — | — | — | The outline's linear colour; at its default, the art contract's ArtLine.color when the line comes from the contract. |

#### Palette swap

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `palette` | `Texture` | `0` | — | — | — | A palette swap: a texture of N rows of colours (load it as `kind pixel`), texel i of row r the colour of index i. The sprite draws its texture's index texture (the cook's `<id>#index`) through row paletteRow; flipbook frames swap too. 0 is none; a texture without one draws as it is, with a warning. |
| `paletteRow` | `number` | `0` | — | — | — | The row of `palette` drawn (past the last, the last). |

#### Shader

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `material` | `Material` | `0` | — | — | — | Draw through a material shader's hooks: a material from og.render.shaderMaterial (a shader of `mode hooks` or `mode sprite`). vertex_offset moves the quad's corners, surface_color changes its colour before the 2D light, surface_emissive adds light after it; surface_normal is not called. 0 is none. |

#### Wind

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sway` | `number` | `0` | 0 … 2 | — | tunable | How much og.Wind moves the sprite's parts: 0 still, 1 as it blows. Its texture is cooked with `sway` in its import settings; the wood stands, the leaves lean and loop downwind (whole texels on pixel art). A flipbook, slices, a palette or a material draw it whole. Visual only. |

```rust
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
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
}
```

<sub>Module `render` line 2965</sub>
