<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="fn-cameraForward"></a>

### `og.transform.cameraForward`

The way a camera or a light with this rotation looks: its local -Z, as a unit vector.

Also known as: view direction, look direction, camera front, three.js Camera.getWorldDirection

```ts
og.transform.cameraForward(quaternion: Quaternion): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `quaternion` | `Quaternion` | no | The camera's or the light's rotation (og.Camera.quaternion). |

**Returns** `Vector3`.

Binding symbol `og_transform_camera_forward` · publish builds: kept

```rust
/// The way a camera or a light with this rotation looks: its local -Z, as a unit vector.
#[og::aliases("view direction, look direction, camera front, three.js Camera.getWorldDirection")]
pub fn cameraForward(
    /// The camera's or the light's rotation (og.Camera.quaternion).
    quaternion: Quaternion,
) -> Vector3 {
}
```

<sub>Module `transform` line 209</sub>
