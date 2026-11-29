<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-SweepGeometryDesc"></a>

### `SweepGeometryDesc` (desc struct)

A section swept along a path, scaled and twisted over it: horns, tusks, handles, blades, tapered pipes, twisted columns (img2threejs's tapered sweep; three.js has no class for it). The section's x lies along the path's normal and y along its binormal (three.js's Frenet frames), rings evenly spaced along the path's length; u runs along the path, v round the section (flipped to run down the image), the sides smooth. An open path's ends are capped.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `section` | `Path2 \| readonly Vector2[] \| ShapePoints \| null` | `null` | — | — | — | The section's outline: an og.Shape or og.Path2 (flattened by curveSegments; holes are not swept), its points, at least three, either winding, or a ShapePoints (its holes are not swept). |
| `path` | `Path` | `0` | — | — | — | The path (og.path.create or og.path.find). |
| `steps` | `number` | `64` | ≥ 1 | — | — | Rings along the path, less one. |
| `scale` | `readonly SweepKey[]` | `[]` | — | — | — | The section's scale over the path (none: 1 throughout). A horn: [{ t: 0, value: 1 }, { t: 1, value: 0.05 }]. |
| `twist` | `readonly SweepKey[]` | `[]` | — | — | — | The section's turn round the path over its length, in radians (none: 0). |
| `caps` | `boolean` | `true` | — | — | — | Close the ends of an open path. |
| `curveSegments` | `number` | `12` | ≥ 1 | — | — | Points per curve when an og.Shape section is flattened. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). |
| `physics` | `boolean` | `true` | — | — | — | Register it as a physics mesh too. |
| `dynamic` | `boolean` | `false` | — | — | — | Whether og.render.updateGeometry may rewrite it later. |

```rust
/// A section swept along a path, scaled and twisted over it: horns, tusks, handles, blades, tapered pipes, twisted columns (img2threejs's tapered sweep; three.js has no class for it). The section's x lies along the path's normal and y along its binormal (three.js's Frenet frames), rings evenly spaced along the path's length; u runs along the path, v round the section (flipped to run down the image), the sides smooth. An open path's ends are capped.
#[og::desc]
pub struct SweepGeometryDesc {
    /// The section's outline: an og.Shape or og.Path2 (flattened by curveSegments; holes are not swept), its points, at least three, either winding, or a ShapePoints (its holes are not swept).
    pub section: Option<OneOf<Path2, OneOf<List<Vector2>, ShapePoints>>>,
    /// The path (og.path.create or og.path.find).
    pub path: Path,
    /// Rings along the path, less one.
    #[og::default(64)]
    #[og::min(1)]
    pub steps: u32,
    /// The section's scale over the path (none: 1 throughout). A horn: [{ t: 0, value: 1 }, { t: 1, value: 0.05 }].
    pub scale: List<SweepKey>,
    /// The section's turn round the path over its length, in radians (none: 0).
    pub twist: List<SweepKey>,
    /// Close the ends of an open path.
    #[og::default(true)]
    pub caps: bool,
    /// Points per curve when an og.Shape section is flattened.
    #[og::default(12)]
    #[og::min(1)]
    pub curveSegments: u32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}
```

<sub>Module `render` line 4230</sub>
