<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Decal"></a>

### `og.Decal` (component)

A projected decal (scorch marks, blood, posters, bullet holes): the entity's unit box (-0.5 to 0.5 on each axis, scaled by its Transform) projected along its local -Z onto every lit opaque surface inside it, shaded with the surface. Its image is the uvMin to uvMax region of its texture (a solid colour without one); the same region of normalMap is a tangent-space normal map. Later decals blend over earlier ones; at most 255 overlap at one place (the newest are kept).

Token `og.Decal`, registered under the schema name `og.Decal`; its value type is `Decal`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `texture` | `Texture` | `0` | — | — | — | The image (og.load.texture): its colour times color, its alpha the coverage. A sheet of several marks is one texture, each decal a uvMin to uvMax region of it. 0 is a solid colour. |
| `normalMap` | `Texture` | `0` | — | — | — | A tangent-space normal map over the same region (og.load.texture; glTF's convention: +X along u, +Y up the image) that bends the surface under the decal: a crack, a bullet hole's rim, embossed lettering. 0 is none. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | A linear colour multiplied with the texture. |
| `opacity` | `number` | `1` | 0 … 1 | — | tunable | The decal's opacity. |
| `uvMin` | `Vector2` | `{ x: 0, y: 0 }` | — | — | worldspace `none` | The top-left corner of the decal's region of texture and normalMap, v down. |
| `uvMax` | `Vector2` | `{ x: 1, y: 1 }` | — | — | worldspace `none` | The region's bottom-right corner, v down. |
| `emissive` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | Linear light added where the decal covers (glowing runes, lava). |
| `roughness` | `number` | `-1` | -1 … 1 | — | — | The surface roughness under the decal; -1 keeps the surface's. |
| `metallic` | `number` | `-1` | -1 … 1 | — | — | The surface metalness under the decal; -1 keeps the surface's. |
| `wet` | `boolean` | `false` | — | — | — | Multiply the receiver's albedo by the decal colour and blend its normal toward the decal's normal (flat without a map), using opacity as coverage. Set roughness low for standing water. False keeps the colour mix and additive normal bend. |
| `angleFade` | `number` | `75` | 0 … 90 | `deg` | — | Surfaces turned further than this from the projection direction are not covered (the last 15 degrees fade). |
| `normalScale` | `number` | `1` | 0 … 4 | — | tunable | How strongly normalMap bends the surface, as three.js normalScale. |
| `visible` | `boolean` | `true` | — | — | — | Whether it is drawn. |

```rust
/// A projected decal (scorch marks, blood, posters, bullet holes): the entity's unit box (-0.5 to 0.5 on each axis, scaled by its Transform) projected along its local -Z onto every lit opaque surface inside it, shaded with the surface. Its image is the uvMin to uvMax region of its texture (a solid colour without one); the same region of normalMap is a tangent-space normal map. Later decals blend over earlier ones; at most 255 overlap at one place (the newest are kept).
#[og::component]
pub struct Decal {
    /// The image (og.load.texture): its colour times color, its alpha the coverage. A sheet of several marks is one texture, each decal a uvMin to uvMax region of it. 0 is a solid colour.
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
```

<sub>Module `render` line 2490</sub>
