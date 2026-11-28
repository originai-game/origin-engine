<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-StandardMaterialDesc"></a>

### `StandardMaterialDesc` (desc struct)

A physically based metallic-roughness material with three.js MeshStandardMaterial parameter names.

It is og-render's reflected StandardMaterial field for field. Its tangents come from the model (the cook generates MikkTSpace ones where a glTF has none) or are generated when the geometry is made; normals follow a non-uniform scale correctly.

A desc: every field may be omitted and takes its default; `{}` is valid.

#### Surface

The metallic-roughness surface and its maps.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The base colour. |
| `map` | `Texture \| null` | `null` | — | — | — | The base colour texture. |
| `metalness` | `number` | `0` | 0 … 1 | — | — | How metallic the surface is. |
| `metalnessMap` | `Texture \| null` | `null` | — | — | — | Metalness from the texture's blue channel (a glTF metallic-roughness texture, the same as roughnessMap's). |
| `roughness` | `number` | `1` | 0 … 1 | — | — | How rough the surface is. |
| `roughnessMap` | `Texture \| null` | `null` | — | — | — | Roughness from the texture's green channel. |
| `normalMap` | `Texture \| null` | `null` | — | — | — | A tangent-space normal map in glTF's tangent frame: red tilts towards +u, green up the image. Cook it with `texture { kind normal }` in its import settings (linear); a colour texture here is read wrong and is a warning in the log. |
| `normalScale` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How strongly the normal map bends the normal, per tangent axis. |
| `aoMap` | `Texture \| null` | `null` | — | — | — | Ambient occlusion from the texture's red channel. |
| `aoMapIntensity` | `number` | `1` | ≥ 0 | — | — | How strongly aoMap darkens the ambient light. |
| `emissive` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | The emitted colour. |
| `emissiveIntensity` | `number` | `1` | ≥ 0 | — | — | A multiplier on the emitted colour. |
| `emissiveMap` | `Texture \| null` | `null` | — | — | — | The emitted colour texture. |
| `envMapIntensity` | `number` | `1` | ≥ 0 | — | — | A multiplier on image-based lighting. |

#### Alpha and faces

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `opacity` | `number` | `1` | 0 … 1 | — | — | The opacity; below 1 only with transparent. |
| `transparent` | `boolean` | `false` | — | — | — | Blend instead of writing opaque pixels, composited as RenderOptions.transparency says. |
| `alphaTest` | `number` | `0` | 0 … 1 | — | — | Above 0, discard pixels whose alpha is below this. |
| `alphaToCoverage` | `boolean` | `false` | — | — | — | With MSAA (antialias msaa4), an alpha-tested material turns alpha into sample coverage instead of a hard cut at alphaTest, as three.js alphaToCoverage. Without MSAA it cuts half a pixel's change of alpha below alphaTest (where coverage reaches 0): an edge keeps a few more pixels. |
| `side` | `Side` | `"front"` | — | — | — | Which faces are drawn. |
| `flatShading` | `boolean` | `false` | — | — | — | Shade with face normals. |

#### Stylised

Unlit, toon, rim, hit flash, dissolve and outline, all off at their defaults; og.MaterialStyle fills the ones a material leaves at their defaults (styled).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `unlit` | `boolean` | `false` | — | — | — | No lighting at all, as three.js MeshBasicMaterial: the colour (times map) plus emissive. |
| `toon` | `boolean` | `false` | — | — | — | Cel shading, as three.js MeshToonMaterial: light is quantized by gradientMap (three built-in bands without one), highlights are hard. |
| `gradientMap` | `Texture \| null` | `null` | — | — | — | The toon ramp: a texture whose first row maps the light's angle (left dark, right lit) to the light received, read without filtering. |
| `rimColor` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Rim (fresnel) light added at grazing angles, unshadowed (linear). |
| `rimIntensity` | `number` | `0` | ≥ 0 | — | — | The rim light's strength; 0 is none. |
| `rimPower` | `number` | `3` | ≥ 0.1 | — | — | How tight the rim is (higher: thinner). |
| `flashColor` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The colour a hit flash mixes towards (linear, may exceed 1). |
| `flash` | `number` | `0` | 0 … 1 | — | — | How far the final colour is mixed towards flashColor (0 none, 1 flat): animate it per tick for a hit flash. |
| `dissolve` | `number` | `0` | 0 … 1 | — | — | The dissolved fraction: 0 whole, 1 gone. Pixels whose noise is below it are discarded (shadows too); the band just above glows with dissolveEdgeColor. |
| `dissolveMap` | `Texture \| null` | `null` | — | — | — | The dissolve noise from the texture's red channel; without one, value noise over the object-space position. |
| `dissolveEdgeColor` | `Color` | `{ r: 4, g: 1.5, b: 0.375 }` | — | — | — | The glowing edge (linear, usually above 1 so it blooms). |
| `dissolveEdgeWidth` | `number` | `0.0625` | 0 … 1 | — | — | The width of the glowing band in noise units. |
| `dissolveScale` | `number` | `4` | ≥ 0 | — | — | The frequency of the built-in noise (cells per object-space unit). |
| `outlineColor` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | This material's outline colour (linear). |
| `outlineWidth` | `number` | `0` | 0 … 31 | — | — | This material's hull outline width in pixels; 0 is none (PostEffects.outline outlines everything). It lines the silhouette, where one part passes in front of another and creases against other objects, never edges between its own faces; a face at a grazing angle is lined only where it ends. |
| `styled` | `boolean` | `true` | — | — | — | Whether og.MaterialStyle (a look's scene-wide stylised fields) reaches this material; false keeps it as declared under any look. A material with a physical lobe (any Physical layers field, or ior not 1.5) keeps that shading under the style's toon and takes the rest; its own toon still applies. |

#### Physical layers

MeshPhysicalMaterial's fields under three.js's names and glTF's KHR_materials_* meanings, all off at their defaults; drawn on every backend, ignored by unlit and toon materials.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `clearcoat` | `number` | `0` | 0 … 1 | `ratio` | — | A clear lacquer over the surface, as three.js MeshPhysicalMaterial.clearcoat: a second, 4 % reflective specular layer on the surface's normal before normalMap (car paint, varnished wood, wet plastic); 0 is none. |
| `clearcoatRoughness` | `number` | `0` | 0 … 1 | `ratio` | — | How rough the clear coat is, as three.js MeshPhysicalMaterial.clearcoatRoughness. |
| `clearcoatMap` | `Texture \| null` | `null` | — | — | — | The coat's strength from the texture's red channel, times clearcoat (MeshPhysicalMaterial.clearcoatMap). |
| `clearcoatRoughnessMap` | `Texture \| null` | `null` | — | — | — | The coat's roughness from the texture's green channel, times clearcoatRoughness. |
| `clearcoatNormalMap` | `Texture \| null` | `null` | — | — | — | A tangent-space normal map of the coat alone; the base keeps normalMap (MeshPhysicalMaterial.clearcoatNormalMap). |
| `clearcoatNormalScale` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How strongly clearcoatNormalMap bends the coat's normal, per tangent axis. |
| `sheen` | `number` | `0` | 0 … 1 | `ratio` | — | A velvet layer brightening grazing angles, as MeshPhysicalMaterial.sheen (KHR_materials_sheen): Estevez and Kulla's Charlie fibres with shadowing and a soft terminator, lit by the environment through its directional albedo, its light taken from the surface below. Strength times sheenColor; 0 none. |
| `sheenColor` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | The sheen's colour (linear), times sheenColorMap; black is none. |
| `sheenRoughness` | `number` | `1` | 0 … 1 | `ratio` | — | How rough the sheen is: low keeps it to a thin rim, high spreads it over the surface. |
| `sheenColorMap` | `Texture \| null` | `null` | — | — | — | The sheen's colour from the texture's RGB (sRGB). |
| `sheenRoughnessMap` | `Texture \| null` | `null` | — | — | — | The sheen's roughness from the texture's alpha channel. |
| `transmission` | `number` | `0` | 0 … 1 | `ratio` | — | How much light passes through, as MeshPhysicalMaterial.transmission (glass, water): drawn after the opaque scene, back to front with the transparent ones, it refracts what was drawn before it (not other transmissive or transparent objects), blurred by roughness; 0 is none. It keeps its reflections. |
| `transmissionMap` | `Texture \| null` | `null` | — | — | — | Transmission from the texture's red channel. |
| `thickness` | `number` | `0` | ≥ 0 | — | — | Fallback volume thickness in mesh units, scaled with it (KHR_materials_volume). 0 is a thin wall; positive marks a volume. Closed volumes use real entry-to-exit depth for refraction and absorption; open, off-screen or occluded exits use thickness times thicknessMap for both. |
| `thicknessMap` | `Texture \| null` | `null` | — | — | — | Multiplies thickness by the texture's green channel where the engine cannot measure the volume's exit. Closed volumes use their real depth for both refraction and absorption instead. |
| `attenuationDistance` | `number` | `0` | ≥ 0 | — | — | The distance light travels in the volume before it is tinted to attenuationColor (world units); 0 is no absorption, three.js's Infinity. |
| `attenuationColor` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The colour white light becomes after attenuationDistance in the volume (linear). |
| `ior` | `number` | `1.5` | 1 … 2.333 | — | — | The index of refraction (glTF KHR_materials_ior): the reflectance of a dielectric, ((ior - 1) / (ior + 1))^2 (4 % at 1.5), and how far transmission refracts. |
| `specularIntensity` | `number` | `1` | 0 … 1 | `ratio` | — | Scales a dielectric's specular reflection (three.js MeshPhysicalMaterial.specularIntensity, glTF KHR_materials_specular); 1 is full Fresnel, 0 suppresses dielectric specular. |
| `specularColor` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Tints a dielectric's F0 specular reflection (three.js MeshPhysicalMaterial.specularColor, glTF KHR_materials_specular, linear). |
| `dispersion` | `number` | `0` | 0 … 10 | — | — | Chromatic dispersion through a transmissive volume (three.js MeshPhysicalMaterial.dispersion, glTF KHR_materials_dispersion): splits refracted red, green and blue wavelengths; 0 is none. |
| `iridescence` | `number` | `0` | 0 … 1 | `ratio` | — | A thin-film interference layer, as MeshPhysicalMaterial.iridescence (soap bubbles, oil, beetle shells); 0 is none. |
| `iridescenceIOR` | `number` | `1.3` | 1 … 2.333 | — | — | The film's index of refraction. |
| `iridescenceThicknessRange` | `Vector2` | `{ x: 100, y: 400 }` | — | — | — | The film's thickness in nanometres: x where iridescenceThicknessMap is black, y where it is white and everywhere without the map (three.js's [100, 400]). |
| `iridescenceMap` | `Texture \| null` | `null` | — | — | — | Iridescence from the texture's red channel. |
| `iridescenceThicknessMap` | `Texture \| null` | `null` | — | — | — | The film's thickness between iridescenceThicknessRange's ends from the texture's green channel. |
| `anisotropy` | `number` | `0` | 0 … 1 | `ratio` | — | Stretches the specular highlight along a direction of the surface, as MeshPhysicalMaterial.anisotropy (brushed metal, hair, satin); 0 is none, 1 fully stretched. Needs the geometry's tangents (generated when it has none). |
| `anisotropyRotation` | `number` | `0` | — | `rad` | — | The stretch's direction from the tangent (+u) towards the bitangent. |
| `anisotropyMap` | `Texture \| null` | `null` | — | — | — | The stretch's direction in red and green (-1 to 1 in the tangent frame, turned by anisotropyRotation) and its strength in blue, times anisotropy. |
| `subsurface` | `number` | `0` | 0 … 1 | `ratio` | — | How much of the diffuse light spreads under the surface before it leaves (skin, wax, marble, jade, milk): the shading softens past the terminator where the surface curves, and with a thickness, light from behind comes through. 0 is none. |
| `subsurfaceRadius` | `Vector3` | `{ x: 0.0037, y: 0.0014, z: 0.0007 }` | ≥ 0 | `m` | — | How far light of the red, green and blue channel travels under the surface: skin's by default, red farthest. |
| `hair` | `number` | `0` | 0 … 1 | `ratio` | — | How much of the surface is strands of hair, running along v with their roots at the top of the image (turned by anisotropyRotation): a white highlight across them, a second in the hair's color nearer the tips, and with a thickness the light behind them comes through. 0 is none. |
| `irisRadius` | `number` | `0` | 0 … 0.5 | — | — | An eye: the radius of the iris in uv, round the centre of the uv square. The base colour within it lies under the cornea and is seen refracted by ior, so the iris has depth and stays in view from the side. 0 is no eye. |
| `irisDepth` | `number` | `0.4` | 0 … 2 | `ratio` | — | How deep the iris lies under the top of the cornea, in iris radii. |

#### Texture arrays

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mapArray` | `TextureArray \| null` | `null` | — | — | — | The base colour from layer mapLayer of a texture array (og.load.textureArray) instead of map, each Mesh picking its layer (Mesh.materialLayer), in one draw. With mapArray or normalMapArray, colour and normals come from arrays only (map and normalMap unread). Physical and shader materials take none. |
| `mapLayer` | `number` | `0` | — | — | — | The layer of mapArray drawn where the Mesh does not pick one (past the array's last layer: the last). |
| `normalMapArray` | `TextureArray \| null` | `null` | — | — | — | A tangent-space normal map from layer normalMapLayer of a texture array (linear: cook it with `kind normal`), the counterpart of mapArray. |
| `normalMapLayer` | `number` | `0` | — | — | — | The layer of normalMapArray read where the Mesh does not pick one. |

#### Texture transforms

Every map samples TEXCOORD_0; a glTF transform's own texCoord (a second uv set) is not read, and the cook notes it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mapOffset` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | The uv offset map is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs. |
| `mapRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times map repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells. |
| `mapRotation` | `number` | `0` | — | `rad` | — | The uv rotation of map, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation. |
| `metalnessMapOffset` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | The uv offset metalnessMap and roughnessMap (one glTF texture; a physical material's other maps and aoMap are packed with them and sampled here too) are sampled at, as mapOffset. A loaded glTF's transform is here unless the cook baked it into the model's uvs. |
| `metalnessMapRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times metalnessMap and roughnessMap (and the maps packed with them, as metalnessMapOffset) repeat across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells. |
| `metalnessMapRotation` | `number` | `0` | — | `rad` | — | The uv rotation of metalnessMap and roughnessMap (and the maps packed with them, as metalnessMapOffset), counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation. |
| `normalMapOffset` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | The uv offset normalMap is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs. |
| `normalMapRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times normalMap repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells. |
| `normalMapRotation` | `number` | `0` | — | `rad` | — | The uv rotation of normalMap, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation. |
| `emissiveMapOffset` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | The uv offset emissiveMap is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs. |
| `emissiveMapRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times emissiveMap repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells. |
| `emissiveMapRotation` | `number` | `0` | — | `rad` | — | The uv rotation of emissiveMap, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation. |
| `aoMapOffset` | `Vector2` | `{ x: 0, y: 0 }` | — | — | — | The uv offset aoMap is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs. |
| `aoMapRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times aoMap repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells. |
| `aoMapRotation` | `number` | `0` | — | `rad` | — | The uv rotation of aoMap, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation. |

#### Wireframe

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `wireframe` | `boolean` | `false` | — | — | — | Draw the edges of the mesh's triangles instead of its faces, as three.js Material.wireframe: one CSS pixel wide lines, unlit, depth tested, in the surface's colour along each edge (color × map × vertex colour + emissive × emissiveMap) or wireframeColor. Its meshes cast no shadow. |
| `wireframeAngle` | `number` | `0` | 0 … 180 | `deg` | — | With wireframe: only the mesh's feature edges, its open borders and the edges whose two faces meet at more than this angle (welded by position, so uv seams and split hard edges do not show): a box's 12 edges, nothing across a smooth sphere but where it ends. 0 is every triangle edge. |
| `wireframeColor` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | With wireframe: one colour for every edge (linear, above 1 blooms) instead of the colour the surface shows along it; black (the zero value) is the surface's. |

#### Surface variation

Authored surface aging, independent of the weather. Zero amounts leave the surface unchanged.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `grime` | `number` | `0` | 0 … 1 | — | — | Ground-up dirt cover. Its height is -TEXCOORD_0.v in metres before texture transforms: v=0 at the base, negative upwards, as district grammars emit it. |
| `grimeColor` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | The linear colour of the dirt; black when omitted. |
| `grimeHeight` | `number` | `0` | ≥ 0 | `m` | — | The height in metres at which ground-up dirt fades out. Zero disables grime. |
| `stains` | `number` | `0` | 0 … 1 | — | — | Dry rain-run stains on vertical surfaces, fixed in world space, even with weathering 0 and no WeatherState. |
| `stochastic` | `number` | `0` | 0 … 1 | — | — | Histogram-preserving randomized tiling strength for ordinary 2D maps (not mapArray or normalMapArray). Fades to ordinary mip sampling under minification. Keep it zero on structured facade modules, lettering and atlases. |

#### Leaves, paint and weather

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `foliage` | `FoliageDesc` | `{}` | — | — | — | Leaf shading; omitted parameters keep their values on updateMaterial. The reflected foliage vector stores translucency in x and domeNormals in y. |
| `paintDetail` | `number` | `0` | 0 … 1 | `ratio` | — | How much of its detail the painterly filter (Stylise.paintRadius) keeps on this material, times Stylise.paintDetail: 0 painted at the full radius, 1 kept as drawn (a face, a hand, a sign's lettering). |
| `weathering` | `number` | `1` | 0 … 1 | `ratio` | — | How much og.WeatherState reaches this material: its wetness, rain streaks, puddles, snow and dust (1 all of it, 0 none). 0 for what the weather never touches: an indoor floor seen through a door, a screen, a hero kept clean, a surface a game wets itself; between for a coat that sheds some. |

```rust
/// A physically based metallic-roughness material with three.js MeshStandardMaterial parameter names.
/// It is og-render's reflected StandardMaterial field for field. Its tangents come from the model (the cook generates MikkTSpace ones where a glTF has none) or are generated when the geometry is made; normals follow a non-uniform scale correctly.
#[og::desc]
pub struct StandardMaterialDesc {
    #[og::group("Surface", "The metallic-roughness surface and its maps.")]
    /// The base colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The base colour texture.
    pub map: Option<Texture>,
    /// How metallic the surface is.
    #[og::min(0)]
    #[og::max(1)]
    pub metalness: f32,
    /// Metalness from the texture's blue channel (a glTF metallic-roughness texture, the same as roughnessMap's).
    pub metalnessMap: Option<Texture>,
    /// How rough the surface is.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub roughness: f32,
    /// Roughness from the texture's green channel.
    pub roughnessMap: Option<Texture>,
    /// A tangent-space normal map in glTF's tangent frame: red tilts towards +u, green up the image. Cook it with `texture { kind normal }` in its import settings (linear); a colour texture here is read wrong and is a warning in the log.
    pub normalMap: Option<Texture>,
    /// How strongly the normal map bends the normal, per tangent axis.
    #[og::default(1, 1)]
    pub normalScale: Vector2,
    /// Ambient occlusion from the texture's red channel.
    pub aoMap: Option<Texture>,
    /// How strongly aoMap darkens the ambient light.
    #[og::default(1)]
    #[og::min(0)]
    pub aoMapIntensity: f32,
    /// The emitted colour.
    pub emissive: Color,
    /// A multiplier on the emitted colour.
    #[og::default(1)]
    #[og::min(0)]
    pub emissiveIntensity: f32,
    /// The emitted colour texture.
    pub emissiveMap: Option<Texture>,
    /// A multiplier on image-based lighting.
    #[og::default(1)]
    #[og::min(0)]
    pub envMapIntensity: f32,
    #[og::group("Alpha and faces")]
    /// The opacity; below 1 only with transparent.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// Blend instead of writing opaque pixels, composited as RenderOptions.transparency says.
    pub transparent: bool,
    /// Above 0, discard pixels whose alpha is below this.
    #[og::min(0)]
    #[og::max(1)]
    pub alphaTest: f32,
    /// With MSAA (antialias msaa4), an alpha-tested material turns alpha into sample coverage instead of a hard cut at alphaTest, as three.js alphaToCoverage. Without MSAA it cuts half a pixel's change of alpha below alphaTest (where coverage reaches 0): an edge keeps a few more pixels.
    pub alphaToCoverage: bool,
    /// Which faces are drawn.
    pub side: Side,
    /// Shade with face normals.
    pub flatShading: bool,
    #[og::group(
        "Stylised",
        "Unlit, toon, rim, hit flash, dissolve and outline, all off at their defaults; og.MaterialStyle fills the ones a material leaves at their defaults (styled)."
    )]
    /// No lighting at all, as three.js MeshBasicMaterial: the colour (times map) plus emissive.
    pub unlit: bool,
    /// Cel shading, as three.js MeshToonMaterial: light is quantized by gradientMap (three built-in bands without one), highlights are hard.
    pub toon: bool,
    /// The toon ramp: a texture whose first row maps the light's angle (left dark, right lit) to the light received, read without filtering.
    pub gradientMap: Option<Texture>,
    /// Rim (fresnel) light added at grazing angles, unshadowed (linear).
    #[og::default(1, 1, 1)]
    pub rimColor: Color,
    /// The rim light's strength; 0 is none.
    #[og::min(0)]
    pub rimIntensity: f32,
    /// How tight the rim is (higher: thinner).
    #[og::default(3)]
    #[og::min(0.1)]
    pub rimPower: f32,
    /// The colour a hit flash mixes towards (linear, may exceed 1).
    #[og::default(1, 1, 1)]
    pub flashColor: Color,
    /// How far the final colour is mixed towards flashColor (0 none, 1 flat): animate it per tick for a hit flash.
    #[og::min(0)]
    #[og::max(1)]
    pub flash: f32,
    /// The dissolved fraction: 0 whole, 1 gone. Pixels whose noise is below it are discarded (shadows too); the band just above glows with dissolveEdgeColor.
    #[og::min(0)]
    #[og::max(1)]
    pub dissolve: f32,
    /// The dissolve noise from the texture's red channel; without one, value noise over the object-space position.
    pub dissolveMap: Option<Texture>,
    /// The glowing edge (linear, usually above 1 so it blooms).
    #[og::default(4, 1.5, 0.375)]
    pub dissolveEdgeColor: Color,
    /// The width of the glowing band in noise units.
    #[og::default(0.0625)]
    #[og::min(0)]
    #[og::max(1)]
    pub dissolveEdgeWidth: f32,
    /// The frequency of the built-in noise (cells per object-space unit).
    #[og::default(4)]
    #[og::min(0)]
    pub dissolveScale: f32,
    /// This material's outline colour (linear).
    pub outlineColor: Color,
    /// This material's hull outline width in pixels; 0 is none (PostEffects.outline outlines everything). It lines the silhouette, where one part passes in front of another and creases against other objects, never edges between its own faces; a face at a grazing angle is lined only where it ends.
    #[og::min(0)]
    #[og::max(31)]
    pub outlineWidth: f32,
    /// Whether og.MaterialStyle (a look's scene-wide stylised fields) reaches this material; false keeps it as declared under any look. A material with a physical lobe (any Physical layers field, or ior not 1.5) keeps that shading under the style's toon and takes the rest; its own toon still applies.
    #[og::default(true)]
    pub styled: bool,
    #[og::group(
        "Physical layers",
        "MeshPhysicalMaterial's fields under three.js's names and glTF's KHR_materials_* meanings, all off at their defaults; drawn on every backend, ignored by unlit and toon materials."
    )]
    /// A clear lacquer over the surface, as three.js MeshPhysicalMaterial.clearcoat: a second, 4 % reflective specular layer on the surface's normal before normalMap (car paint, varnished wood, wet plastic); 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub clearcoat: f32,
    /// How rough the clear coat is, as three.js MeshPhysicalMaterial.clearcoatRoughness.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub clearcoatRoughness: f32,
    /// The coat's strength from the texture's red channel, times clearcoat (MeshPhysicalMaterial.clearcoatMap).
    pub clearcoatMap: Option<Texture>,
    /// The coat's roughness from the texture's green channel, times clearcoatRoughness.
    pub clearcoatRoughnessMap: Option<Texture>,
    /// A tangent-space normal map of the coat alone; the base keeps normalMap (MeshPhysicalMaterial.clearcoatNormalMap).
    pub clearcoatNormalMap: Option<Texture>,
    /// How strongly clearcoatNormalMap bends the coat's normal, per tangent axis.
    #[og::default(1, 1)]
    pub clearcoatNormalScale: Vector2,
    /// A velvet layer brightening grazing angles, as MeshPhysicalMaterial.sheen (KHR_materials_sheen): Estevez and Kulla's Charlie fibres with shadowing and a soft terminator, lit by the environment through its directional albedo, its light taken from the surface below. Strength times sheenColor; 0 none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sheen: f32,
    /// The sheen's colour (linear), times sheenColorMap; black is none.
    pub sheenColor: Color,
    /// How rough the sheen is: low keeps it to a thin rim, high spreads it over the surface.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sheenRoughness: f32,
    /// The sheen's colour from the texture's RGB (sRGB).
    pub sheenColorMap: Option<Texture>,
    /// The sheen's roughness from the texture's alpha channel.
    pub sheenRoughnessMap: Option<Texture>,
    /// How much light passes through, as MeshPhysicalMaterial.transmission (glass, water): drawn after the opaque scene, back to front with the transparent ones, it refracts what was drawn before it (not other transmissive or transparent objects), blurred by roughness; 0 is none. It keeps its reflections.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub transmission: f32,
    /// Transmission from the texture's red channel.
    pub transmissionMap: Option<Texture>,
    /// Fallback volume thickness in mesh units, scaled with it (KHR_materials_volume). 0 is a thin wall; positive marks a volume. Closed volumes use real entry-to-exit depth for refraction and absorption; open, off-screen or occluded exits use thickness times thicknessMap for both.
    #[og::min(0)]
    pub thickness: f32,
    /// Multiplies thickness by the texture's green channel where the engine cannot measure the volume's exit. Closed volumes use their real depth for both refraction and absorption instead.
    pub thicknessMap: Option<Texture>,
    /// The distance light travels in the volume before it is tinted to attenuationColor (world units); 0 is no absorption, three.js's Infinity.
    #[og::min(0)]
    pub attenuationDistance: f32,
    /// The colour white light becomes after attenuationDistance in the volume (linear).
    #[og::default(1, 1, 1)]
    pub attenuationColor: Color,
    /// The index of refraction (glTF KHR_materials_ior): the reflectance of a dielectric, ((ior - 1) / (ior + 1))^2 (4 % at 1.5), and how far transmission refracts.
    #[og::default(1.5)]
    #[og::min(1)]
    #[og::max(2.333)]
    pub ior: f32,
    /// Scales a dielectric's specular reflection (three.js MeshPhysicalMaterial.specularIntensity, glTF KHR_materials_specular); 1 is full Fresnel, 0 suppresses dielectric specular.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub specularIntensity: f32,
    /// Tints a dielectric's F0 specular reflection (three.js MeshPhysicalMaterial.specularColor, glTF KHR_materials_specular, linear).
    #[og::default(1, 1, 1)]
    pub specularColor: Color,
    /// Chromatic dispersion through a transmissive volume (three.js MeshPhysicalMaterial.dispersion, glTF KHR_materials_dispersion): splits refracted red, green and blue wavelengths; 0 is none.
    #[og::min(0)]
    #[og::max(10)]
    pub dispersion: f32,
    /// A thin-film interference layer, as MeshPhysicalMaterial.iridescence (soap bubbles, oil, beetle shells); 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub iridescence: f32,
    /// The film's index of refraction.
    #[og::default(1.3)]
    #[og::min(1)]
    #[og::max(2.333)]
    pub iridescenceIOR: f32,
    /// The film's thickness in nanometres: x where iridescenceThicknessMap is black, y where it is white and everywhere without the map (three.js's [100, 400]).
    #[og::default(100, 400)]
    pub iridescenceThicknessRange: Vector2,
    /// Iridescence from the texture's red channel.
    pub iridescenceMap: Option<Texture>,
    /// The film's thickness between iridescenceThicknessRange's ends from the texture's green channel.
    pub iridescenceThicknessMap: Option<Texture>,
    /// Stretches the specular highlight along a direction of the surface, as MeshPhysicalMaterial.anisotropy (brushed metal, hair, satin); 0 is none, 1 fully stretched. Needs the geometry's tangents (generated when it has none).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub anisotropy: f32,
    /// The stretch's direction from the tangent (+u) towards the bitangent.
    #[og::unit(rad)]
    pub anisotropyRotation: f32,
    /// The stretch's direction in red and green (-1 to 1 in the tangent frame, turned by anisotropyRotation) and its strength in blue, times anisotropy.
    pub anisotropyMap: Option<Texture>,
    /// How much of the diffuse light spreads under the surface before it leaves (skin, wax, marble, jade, milk): the shading softens past the terminator where the surface curves, and with a thickness, light from behind comes through. 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub subsurface: f32,
    /// How far light of the red, green and blue channel travels under the surface: skin's by default, red farthest.
    #[og::default(0.0037, 0.0014, 0.0007)]
    #[og::min(0)]
    #[og::unit(m)]
    pub subsurfaceRadius: Vector3,
    /// How much of the surface is strands of hair, running along v with their roots at the top of the image (turned by anisotropyRotation): a white highlight across them, a second in the hair's color nearer the tips, and with a thickness the light behind them comes through. 0 is none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub hair: f32,
    /// An eye: the radius of the iris in uv, round the centre of the uv square. The base colour within it lies under the cornea and is seen refracted by ior, so the iris has depth and stays in view from the side. 0 is no eye.
    #[og::min(0)]
    #[og::max(0.5)]
    pub irisRadius: f32,
    /// How deep the iris lies under the top of the cornea, in iris radii.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(ratio)]
    pub irisDepth: f32,
    #[og::group("Texture arrays")]
    /// The base colour from layer mapLayer of a texture array (og.load.textureArray) instead of map, each Mesh picking its layer (Mesh.materialLayer), in one draw. With mapArray or normalMapArray, colour and normals come from arrays only (map and normalMap unread). Physical and shader materials take none.
    pub mapArray: Option<TextureArray>,
    /// The layer of mapArray drawn where the Mesh does not pick one (past the array's last layer: the last).
    pub mapLayer: u32,
    /// A tangent-space normal map from layer normalMapLayer of a texture array (linear: cook it with `kind normal`), the counterpart of mapArray.
    pub normalMapArray: Option<TextureArray>,
    /// The layer of normalMapArray read where the Mesh does not pick one.
    pub normalMapLayer: u32,
    #[og::group(
        "Texture transforms",
        "Every map samples TEXCOORD_0; a glTF transform's own texCoord (a second uv set) is not read, and the cook notes it."
    )]
    /// The uv offset map is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub mapOffset: Vector2,
    /// How many times map repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub mapRepeat: Vector2,
    /// The uv rotation of map, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub mapRotation: f32,
    /// The uv offset metalnessMap and roughnessMap (one glTF texture; a physical material's other maps and aoMap are packed with them and sampled here too) are sampled at, as mapOffset. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub metalnessMapOffset: Vector2,
    /// How many times metalnessMap and roughnessMap (and the maps packed with them, as metalnessMapOffset) repeat across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub metalnessMapRepeat: Vector2,
    /// The uv rotation of metalnessMap and roughnessMap (and the maps packed with them, as metalnessMapOffset), counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub metalnessMapRotation: f32,
    /// The uv offset normalMap is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub normalMapOffset: Vector2,
    /// How many times normalMap repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub normalMapRepeat: Vector2,
    /// The uv rotation of normalMap, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub normalMapRotation: f32,
    /// The uv offset emissiveMap is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub emissiveMapOffset: Vector2,
    /// How many times emissiveMap repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub emissiveMapRepeat: Vector2,
    /// The uv rotation of emissiveMap, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub emissiveMapRotation: f32,
    /// The uv offset aoMap is sampled at, as three.js Texture.offset and glTF KHR_texture_transform: uv' = offset + rotation(rotation) * (repeat * uv), glTF's order. A loaded glTF's transform is here unless the cook baked it into the model's uvs.
    pub aoMapOffset: Vector2,
    /// How many times aoMap repeats across the uvs, as three.js Texture.repeat (glTF's scale): tiling and atlas cells.
    #[og::default(1, 1)]
    pub aoMapRepeat: Vector2,
    /// The uv rotation of aoMap, counter-clockwise in uv space about the uv origin, as glTF KHR_texture_transform's rotation.
    #[og::unit(rad)]
    pub aoMapRotation: f32,
    #[og::group("Wireframe")]
    /// Draw the edges of the mesh's triangles instead of its faces, as three.js Material.wireframe: one CSS pixel wide lines, unlit, depth tested, in the surface's colour along each edge (color × map × vertex colour + emissive × emissiveMap) or wireframeColor. Its meshes cast no shadow.
    pub wireframe: bool,
    /// With wireframe: only the mesh's feature edges, its open borders and the edges whose two faces meet at more than this angle (welded by position, so uv seams and split hard edges do not show): a box's 12 edges, nothing across a smooth sphere but where it ends. 0 is every triangle edge.
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub wireframeAngle: f32,
    /// With wireframe: one colour for every edge (linear, above 1 blooms) instead of the colour the surface shows along it; black (the zero value) is the surface's.
    pub wireframeColor: Color,
    #[og::group(
        "Surface variation",
        "Authored surface aging, independent of the weather. Zero amounts leave the surface unchanged."
    )]
    /// Ground-up dirt cover. Its height is -TEXCOORD_0.v in metres before texture transforms: v=0 at the base, negative upwards, as district grammars emit it.
    #[og::min(0)]
    #[og::max(1)]
    pub grime: f32,
    /// The linear colour of the dirt; black when omitted.
    pub grimeColor: Color,
    /// The height in metres at which ground-up dirt fades out. Zero disables grime.
    #[og::min(0)]
    #[og::unit(m)]
    pub grimeHeight: f32,
    /// Dry rain-run stains on vertical surfaces, fixed in world space, even with weathering 0 and no WeatherState.
    #[og::min(0)]
    #[og::max(1)]
    pub stains: f32,
    /// Histogram-preserving randomized tiling strength for ordinary 2D maps (not mapArray or normalMapArray). Fades to ordinary mip sampling under minification. Keep it zero on structured facade modules, lettering and atlases.
    #[og::min(0)]
    #[og::max(1)]
    pub stochastic: f32,
    #[og::group("Leaves, paint and weather")]
    /// Leaf shading; omitted parameters keep their values on updateMaterial. The reflected foliage vector stores translucency in x and domeNormals in y.
    pub foliage: FoliageDesc,
    /// How much of its detail the painterly filter (Stylise.paintRadius) keeps on this material, times Stylise.paintDetail: 0 painted at the full radius, 1 kept as drawn (a face, a hand, a sign's lettering).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub paintDetail: f32,
    /// How much og.WeatherState reaches this material: its wetness, rain streaks, puddles, snow and dust (1 all of it, 0 none). 0 for what the weather never touches: an indoor floor seen through a door, a screen, a hero kept clean, a surface a game wets itself; between for a coat that sheds some.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub weathering: f32,
}
```

<sub>Module `render` line 313</sub>
