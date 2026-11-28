<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="fn-up"></a>

### `og.transform.up`

An object's, a camera's or a light's up: its local +Y, as a unit vector.

Also known as: up vector, Unity transform.up

```ts
og.transform.up(quaternion: Quaternion): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `quaternion` | `Quaternion` | no | The rotation. |

**Returns** `Vector3`.

Binding symbol `og_transform_up` · publish builds: kept

```rust
/// An object's, a camera's or a light's up: its local +Y, as a unit vector.
#[og::aliases("up vector, Unity transform.up")]
pub fn up(
    /// The rotation.
    quaternion: Quaternion,
) -> Vector3 {
}
```

<sub>Module `transform` line 201</sub>
