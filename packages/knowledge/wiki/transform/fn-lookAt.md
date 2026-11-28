<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="fn-lookAt"></a>

### `og.transform.lookAt`

The rotation that points -Z from an eye towards a target, as three.js Object3D.lookAt for cameras and lights. An object (a character, a vehicle) faces a target with og.transform.face.

Also known as: face, aim at, rotate towards, Unity Transform.LookAt, Godot look_at, three.js lookAt

```ts
og.transform.lookAt(eye: Vector3, target: Vector3, up?: Vector3): Quaternion
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `eye` | `Vector3` | no | Where the viewer is. |
| `target` | `Vector3` | no | What it looks at. |
| `up` | `Vector3` | yes | The up direction; the zero vector means +Y. |

**Returns** `Quaternion`.

Binding symbol `og_transform_look_at` · publish builds: kept

```rust
/// The rotation that points -Z from an eye towards a target, as three.js Object3D.lookAt for cameras and lights. An object (a character, a vehicle) faces a target with og.transform.face.
#[og::aliases(
    "face, aim at, rotate towards, Unity Transform.LookAt, Godot look_at, three.js lookAt"
)]
pub fn lookAt(
    /// Where the viewer is.
    eye: Vector3,
    /// What it looks at.
    target: Vector3,
    /// The up direction; the zero vector means +Y.
    #[og::optional]
    up: Vector3,
) -> Quaternion {
}
```

<sub>Module `transform` line 155</sub>
