<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-DebugView"></a>

### `DebugView` (enum)

What the debug overlay shows besides og.debug's draws (og.debug.setView, RenderOptions.debugView, `debug:<view>`), drawn over the finished frame; the lit image's views (cascades, ao, albedo, iblDiffuse, iblSpecular, direct, aoDepth, aoRaw) draw in place of the lit image instead, for looking at one term of the lighting. Streams add views as they add what to show.

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | Only og.debug's draws. |
| `"physics"` | The colliders' shapes, joints and contacts as the last physics step left them. |
| `"nav"` | The navigation grids (blocked cells) and navmeshes (polygon edges), and every og.NavAgent's path. |
| `"bounds"` | Every drawn mesh's bounds (its geometry's box at its transform). |
| `"lod"` | Every og.Model tinted by the level of detail it draws (green the full mesh, yellow level 1, orange level 2, red level 3 and beyond), so the levels' distances read in one frame. |
| `"cascades"` | In place of the lit image: each lit pixel coloured by the directional light's shadow cascade that covers it (red, green, blue, yellow for cascades 0 to 3; black beyond the last). |
| `"ao"` | In place of the lit image: the screen-space ambient occlusion term (white unoccluded), with PostEffects.ao set. |
| `"albedo"` | In place of the lit image: the lit materials' base colour after their maps and hooks, unlit. |
| `"iblDiffuse"` | In place of the lit image: the diffuse image-based light (Environment's map or sky) each lit material receives. |
| `"iblSpecular"` | In place of the lit image: the specular image-based light each lit material reflects. |
| `"direct"` | In place of the lit image: the direct light (directional, point and spot lights, shadows applied) each lit material receives. |
| `"aoDepth"` | The ao view with the depth the ambient occlusion pass reads in place of its term, as its fraction of a metre (one ramp per metre), to check the depth the AO sees. |
| `"aoRaw"` | The ao view before the term's depth-aware blur, to tell the search's noise from the blur's. |
| `"terrain"` | Terrain projection weights: XYZ as RGB (green is planar XZ). Dark lines show clipmap cells and white marks the outer morph band. dump_entity reports the clipmap regions and their triangle spacing. |
| `"terrainLayers"` | Terrain's strongest raw layer (control times slope and altitude), coloured by index; magenta means the first-layer fallback. Brightness shows its share before height blending. |
| `"terrainMip"` | Terrain normal-map mip footprint: one colour per estimated isotropic mip, darkening between levels. This is a derivative-based estimate, not the hardware anisotropic mip selection. |
| `"terrainProjection"` | Dominant raw terrain layer's actual projection weights, XYZ as RGB, without cell or morph overlays. Planar layers are green (top-down Y projection). |
| `"terrainDensity"` | Dominant raw terrain layer's vertical albedo texel footprints for X/Y/Z projections as RGB, each linear channel d/(1+d) for d base-level texels per vertical screen pixel (0.5: one texel per pixel), measured before projection weighting; a missing albedo shows the unsupported checker. |

```rust
/// What the debug overlay shows besides og.debug's draws (og.debug.setView, RenderOptions.debugView, `debug:<view>`), drawn over the finished frame; the lit image's views (cascades, ao, albedo, iblDiffuse, iblSpecular, direct, aoDepth, aoRaw) draw in place of the lit image instead, for looking at one term of the lighting. Streams add views as they add what to show.
pub enum DebugView {
    /// Only og.debug's draws.
    none,
    /// The colliders' shapes, joints and contacts as the last physics step left them.
    physics,
    /// The navigation grids (blocked cells) and navmeshes (polygon edges), and every og.NavAgent's path.
    nav,
    /// Every drawn mesh's bounds (its geometry's box at its transform).
    bounds,
    /// Every og.Model tinted by the level of detail it draws (green the full mesh, yellow level 1, orange level 2, red level 3 and beyond), so the levels' distances read in one frame.
    lod,
    /// In place of the lit image: each lit pixel coloured by the directional light's shadow cascade that covers it (red, green, blue, yellow for cascades 0 to 3; black beyond the last).
    cascades,
    /// In place of the lit image: the screen-space ambient occlusion term (white unoccluded), with PostEffects.ao set.
    ao,
    /// In place of the lit image: the lit materials' base colour after their maps and hooks, unlit.
    albedo,
    /// In place of the lit image: the diffuse image-based light (Environment's map or sky) each lit material receives.
    iblDiffuse,
    /// In place of the lit image: the specular image-based light each lit material reflects.
    iblSpecular,
    /// In place of the lit image: the direct light (directional, point and spot lights, shadows applied) each lit material receives.
    direct,
    /// The ao view with the depth the ambient occlusion pass reads in place of its term, as its fraction of a metre (one ramp per metre), to check the depth the AO sees.
    aoDepth,
    /// The ao view before the term's depth-aware blur, to tell the search's noise from the blur's.
    aoRaw,
    /// Terrain projection weights: XYZ as RGB (green is planar XZ). Dark lines show clipmap cells and white marks the outer morph band. dump_entity reports the clipmap regions and their triangle spacing.
    terrain,
    /// Terrain's strongest raw layer (control times slope and altitude), coloured by index; magenta means the first-layer fallback. Brightness shows its share before height blending.
    terrainLayers,
    /// Terrain normal-map mip footprint: one colour per estimated isotropic mip, darkening between levels. This is a derivative-based estimate, not the hardware anisotropic mip selection.
    terrainMip,
    /// Dominant raw terrain layer's actual projection weights, XYZ as RGB, without cell or morph overlays. Planar layers are green (top-down Y projection).
    terrainProjection,
    /// Dominant raw terrain layer's vertical albedo texel footprints for X/Y/Z projections as RGB, each linear channel d/(1+d) for d base-level texels per vertical screen pixel (0.5: one texel per pixel), measured before projection weighting; a missing albedo shows the unsupported checker.
    terrainDensity,
}
```

<sub>Module `render` line 190</sub>
