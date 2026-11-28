<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="fn-cameraRight"></a>

### `og.transform.cameraRight`

A camera's or a light's right: its local +X, the right of the screen, as a unit vector.

Also known as: screen right, camera strafe direction

```ts
og.transform.cameraRight(quaternion: Quaternion): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `quaternion` | `Quaternion` | no | The camera's or the light's rotation (og.Camera.quaternion). |

**Returns** `Vector3`.

Binding symbol `og_transform_camera_right` · publish builds: kept

```rust
/// A camera's or a light's right: its local +X, the right of the screen, as a unit vector.
#[og::aliases("screen right, camera strafe direction")]
pub fn cameraRight(
    /// The camera's or the light's rotation (og.Camera.quaternion).
    quaternion: Quaternion,
) -> Vector3 {
}
```

<sub>Module `transform` line 217</sub>
