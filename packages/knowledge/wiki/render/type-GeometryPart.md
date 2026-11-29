<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-GeometryPart"></a>

### `GeometryPart` (desc struct)

A geometry placed as an Object3D is (scale, then rotate, then move), then mirrored: one part of og.render.mergeGeometries or an operand of og.render.csgGeometry.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `geometry` | `Geometry` | `0` | — | — | — | Any geometry: made, a primitive or a loaded glTF's. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it goes. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | How it turns. |
| `scale` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | — | — | — | Its scale (a negative component mirrors it as `mirror` does). |
| `mirror` | `MirrorAxis` | `"none"` | — | — | — | Mirror it along a world axis after placing it: a symmetric prop is one half twice, the second mirrored. |

```rust
/// A geometry placed as an Object3D is (scale, then rotate, then move), then mirrored: one part of og.render.mergeGeometries or an operand of og.render.csgGeometry.
#[og::desc]
pub struct GeometryPart {
    /// Any geometry: made, a primitive or a loaded glTF's.
    pub geometry: Geometry,
    /// Where it goes.
    #[og::unit(m)]
    pub position: Vector3,
    /// How it turns.
    pub quaternion: Quaternion,
    /// Its scale (a negative component mirrors it as `mirror` does).
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// Mirror it along a world axis after placing it: a symmetric prop is one half twice, the second mirrored.
    pub mirror: MirrorAxis,
}
```

<sub>Module `render` line 4346</sub>
