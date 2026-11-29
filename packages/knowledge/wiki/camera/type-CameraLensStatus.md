<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="type-CameraLensStatus"></a>

### `CameraLensStatus` (enum)

The main camera's resolved projection source.

A string: one of the variants below. The zero value is `"artistic"`.

| Variant | Doc |
|---|---|
| `"artistic"` | The existing fov projection. |
| `"physical"` | A valid physical lens or held lens crossfade. |
| `"invalid"` | An incomplete physical lens: projection falls back to fov. |
| `"orthographic"` | Orthographic height owns projection; perspective lens settings are inactive. |

```rust
/// The main camera's resolved projection source.
pub enum CameraLensStatus {
    /// The existing fov projection.
    artistic,
    /// A valid physical lens or held lens crossfade.
    physical,
    /// An incomplete physical lens: projection falls back to fov.
    invalid,
    /// Orthographic height owns projection; perspective lens settings are inactive.
    orthographic,
}
```

<sub>Module `camera` line 275</sub>
