<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-Viewpoint"></a>

### `Viewpoint` (struct)

A camera to capture from (captureViews), in world units.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Where the eye is. |
| `target` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The point it looks at. |
| `up` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | optional | Up; `[0, 1, 0]` when absent. |
| `fov` | `number` | `50` | — | `deg` | — | Vertical field of view in degrees, for a perspective view. |
| `height` | `number \| null` | `null` | — | — | optional | An orthographic view's height in world units; null is perspective. |
| `near` | `number \| null` | `null` | — | — | optional | The near plane; null keeps og.Camera's. |
| `far` | `number \| null` | `null` | — | — | optional | The far plane; null keeps og.Camera's. |

```rust
/// A camera to capture from (captureViews), in world units.
pub struct Viewpoint {
    /// Where the eye is.
    pub position: Vector3,
    /// The point it looks at.
    pub target: Vector3,
    /// Up; `[0, 1, 0]` when absent.
    #[og::optional]
    pub up: Vector3,
    /// Vertical field of view in degrees, for a perspective view.
    #[og::default(50)]
    #[og::unit(deg)]
    pub fov: f32,
    /// An orthographic view's height in world units; null is perspective.
    #[og::optional]
    pub height: Option<f32>,
    /// The near plane; null keeps og.Camera's.
    #[og::optional]
    pub near: Option<f32>,
    /// The far plane; null keeps og.Camera's.
    #[og::optional]
    pub far: Option<f32>,
}
```

<sub>Module `probe` line 416</sub>
