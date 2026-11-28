<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-StyliseSpace"></a>

### `StyliseSpace` (enum)

Where Stylise lays a pattern (the paint canvas, the hatching, the halftone).

A string: one of the variants below. The zero value is `"screen"`.

| Variant | Doc |
|---|---|
| `"screen"` | Over the frame in logical pixels, as a print or a sheet of paper over the screen: the pattern stays put while the camera moves and the scene slides under it. |
| `"surface"` | On the surfaces, through the depth-normal prepass's position and normal (three world planes blended by the normal): the pattern sticks to the scene as the camera moves and wraps round forms. The frame runs the prepass. |
| `"object"` | As surface, but in each mesh instance's own space (three planes blended by the instance's normal, in metres along its axes): a moving, turning, scaled or skinned object carries its pattern. Terrain, scattered copies and shader-moved vertices keep the world pattern. It adds an object pass. |

```rust
/// Where Stylise lays a pattern (the paint canvas, the hatching, the halftone).
pub enum StyliseSpace {
    /// Over the frame in logical pixels, as a print or a sheet of paper over the screen: the pattern stays put while the camera moves and the scene slides under it.
    screen,
    /// On the surfaces, through the depth-normal prepass's position and normal (three world planes blended by the normal): the pattern sticks to the scene as the camera moves and wraps round forms. The frame runs the prepass.
    surface,
    /// As surface, but in each mesh instance's own space (three planes blended by the instance's normal, in metres along its axes): a moving, turning, scaled or skinned object carries its pattern. Terrain, scattered copies and shader-moved vertices keep the world pattern. It adds an object pass.
    object,
}
```

<sub>Module `render` line 1902</sub>
