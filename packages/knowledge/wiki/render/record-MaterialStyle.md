<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-MaterialStyle"></a>

### `og.MaterialStyle` (resource)

Stylised defaults for a whole scene: toon shading and its ramp, a coloured shadow side, rim light, outlines, flat facets, made surfaces and wireframe. Each applies to a lit material that leaves that field at its own default; the terrain, grass, scattered copies, impostors and crowds take toon (built-in bands), shadowTint and shadowDarkness. Unlit and shader materials, StandardMaterialDesc.styled false, sprites and the UI are untouched. All off is no change. A look sets it; RenderCapabilities.stylise names what this renderer draws. Read after each tick; it never feeds the simulation.

Token `og.MaterialStyle`, registered under the schema name `og.MaterialStyle`; its value type is `MaterialStyle`.

#### Toon

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `toon` | `boolean` | `false` | — | — | — | Cel shading for every lit material, as StandardMaterialDesc.toon: light quantised by the ramp, hard highlights. A material with a physical lobe (clearcoat, transmission and the rest) keeps its physical shading; set its own toon to make it toon anyway. |
| `gradientMap` | `Texture` | `0` | — | — | — | The toon ramp for materials without their own (StandardMaterialDesc.gradientMap, og.load.texture): its first row maps the light's angle to the light received, read without filtering; 0 is three built-in bands. |

#### Shadow side

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shadowTint` | `Color` | `{ r: 0.18, g: 0.16, b: 0.32 }` | — | — | — | The colour the shadowed side of a toon or lit surface moves towards instead of black (linear): the cool or warm shadow of illustration. |
| `shadowTintAmount` | `number` | `0` | 0 … 1 | `ratio` | tunable | How far shadowed light moves towards shadowTint; 0 is off. |
| `shadowDarkness` | `number` | `0` | 0 … 1 | `ratio` | tunable | How far shadowed surfaces fall towards black: where the sun does not reach, a surface loses this share of the sun's ramp and of the ambient light (1: solid black shadows). Point, spot and rect lights and the emissive still show inside it; shadowTint's light is added after it. 0 is off. |

#### Rim light

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `rimColor` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Rim (fresnel) light for materials without their own (linear). |
| `rimIntensity` | `number` | `0` | ≥ 0 | — | tunable | The rim light's strength; 0 is none. |
| `rimPower` | `number` | `3` | ≥ 0.1 | — | — | How tight the rim is (higher: thinner). |

#### Outlines

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `outlineColor` | `Color` | `{ r: 0.02, g: 0.02, b: 0.03 }` | — | — | — | The outline colour for materials without their own (linear). |
| `outlineWidth` | `number` | `0` | 0 … 31 | — | tunable | The outline width in pixels at outlineDistance for materials without their own; 0 is none. A hull outline (StandardMaterialDesc.outlineWidth): silhouettes and creases against other objects, never the faces of one. A surface seen at a grazing angle is lined only where it ends. |
| `outlineDistance` | `number` | `0` | ≥ 0 | `m` | — | Distance in metres at which outlines have their base width. Nearer they grow up to outlineNearCap times that width (default 4); farther they thin proportionally. 0 keeps a constant width. Foliage never grows beyond its base width and fades below a pixel. |
| `outlineNearCap` | `number` | `4` | 1 … 4 | `ratio` | — | Near-camera width limit as a multiple of the base width, with outlineDistance > 0. Default 4 preserves existing growth; 1 caps near lines at base width while retaining far falloff. Also applies to material and ArtLine outlines. Foliage and orthographic cameras keep their existing rules. |

#### Facets

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flatShading` | `boolean` | `false` | — | — | — | Shade every lit material with face normals, as StandardMaterialDesc.flatShading: visible facets for low-poly, paper-craft and voxel looks. |

#### Made surface

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `surface` | `MaterialSurface` | `"none"` | — | — | — | A made surface on every lit material (clay, paper, plastic): its normal detail, colour grain and light response, in each mesh's own space; none is no change. Unlit materials, materials with StandardMaterialDesc.styled false and those with a MeshPhysicalMaterial lobe keep their own shading. |
| `surfaceStrength` | `number` | `1` | 0 … 1 | `ratio` | tunable | How strongly the surface shows: its bumps, grain and wrapped light; 0 is none. |
| `surfaceScale` | `number` | `0` | ≥ 0 | `m` | — | The size of the surface's pattern in metres of the mesh's own space (a clay lump, the paper's fibre); 0 takes the surface's own (clay 0.12, paper 0.15, plastic 0.3). |

#### Toon shading

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `toonAmbient` | `number` | `0` | 0 … 1 | `ratio` | tunable | How smooth a toon material's ambient light (the Environment and its hemisphere light) and reflection stay: 0 one flat colour, the light from above and below averaged (MToon's equalised ambient), so the bands sit on flat colour; 1 the smooth PBR ambient and reflections. |
| `toonSoftness` | `number` | `1` | 0 … 4 | — | tunable | The toon bands' and highlight's edges, anti-aliased over this many pixels (lilToon's screen-space smoothing); 0 hard steps that only TAA softens. |

#### Outline placement

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `outlinePlace` | `OutlinePlace` | `"inside"` | — | — | — | Where outlines lie against an object's silhouette: inside (the zero value, its own edge pixels), outside (round it, at any width, anti-aliased) or both. Creases between objects stay inside. |

#### Wireframe

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `wireframe` | `boolean` | `false` | — | — | — | Draw every lit material's feature edges over its faces (StandardMaterialDesc.wireframe's; this style's angle and colour where it sets none), in the colour the surface shows along each edge or wireframeColor; the faces hide the edges behind them. A material's own wireframe draws its edges alone. |
| `wireframeAngle` | `number` | `30` | 0 … 180 | `deg` | — | The crease angle wireframe draws past (StandardMaterialDesc.wireframeAngle); 0 every triangle edge. |
| `wireframeColor` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | The look's line colour for wireframe (StandardMaterialDesc.wireframeColor), linear, above 1 blooms; black (the zero value) draws each edge in the colour its surface shows there. |

```rust
/// Stylised defaults for a whole scene: toon shading and its ramp, a coloured shadow side, rim light, outlines, flat facets, made surfaces and wireframe. Each applies to a lit material that leaves that field at its own default; the terrain, grass, scattered copies, impostors and crowds take toon (built-in bands), shadowTint and shadowDarkness. Unlit and shader materials, StandardMaterialDesc.styled false, sprites and the UI are untouched. All off is no change. A look sets it; RenderCapabilities.stylise names what this renderer draws. Read after each tick; it never feeds the simulation.
#[og::resource]
pub struct MaterialStyle {
    #[og::group("Toon")]
    /// Cel shading for every lit material, as StandardMaterialDesc.toon: light quantised by the ramp, hard highlights. A material with a physical lobe (clearcoat, transmission and the rest) keeps its physical shading; set its own toon to make it toon anyway.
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
    /// Rim (fresnel) light for materials without their own (linear).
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
    /// The outline colour for materials without their own (linear).
    #[og::default(0.02, 0.02, 0.03)]
    pub outlineColor: Color,
    /// The outline width in pixels at outlineDistance for materials without their own; 0 is none. A hull outline (StandardMaterialDesc.outlineWidth): silhouettes and creases against other objects, never the faces of one. A surface seen at a grazing angle is lined only where it ends.
    #[og::min(0)]
    #[og::max(31)]
    #[og::tunable]
    pub outlineWidth: f32,
    /// Distance in metres at which outlines have their base width. Nearer they grow up to outlineNearCap times that width (default 4); farther they thin proportionally. 0 keeps a constant width. Foliage never grows beyond its base width and fades below a pixel.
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
    #[og::group("Outline placement")]
    /// Where outlines lie against an object's silhouette: inside (the zero value, its own edge pixels), outside (round it, at any width, anti-aliased) or both. Creases between objects stay inside.
    pub outlinePlace: OutlinePlace,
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
```

<sub>Module `render` line 2250</sub>
