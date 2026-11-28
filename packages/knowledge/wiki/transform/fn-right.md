<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="fn-right"></a>

### `og.transform.right`

An object's right: its local -X, as a unit vector (forward × up). A camera's or a light's is og.transform.cameraRight.

Also known as: strafe direction, side vector, Unity transform.right

```ts
og.transform.right(quaternion: Quaternion): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `quaternion` | `Quaternion` | no | The object's rotation. |

**Returns** `Vector3`.

Binding symbol `og_transform_right` · publish builds: kept

```rust
/// An object's right: its local -X, as a unit vector (forward × up). A camera's or a light's is og.transform.cameraRight.
#[og::aliases("strafe direction, side vector, Unity transform.right")]
pub fn right(
    /// The object's rotation.
    quaternion: Quaternion,
) -> Vector3 {
}
```

<sub>Module `transform` line 193</sub>
