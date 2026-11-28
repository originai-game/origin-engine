<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="fn-fromAxisAngle"></a>

### `og.transform.fromAxisAngle`

A rotation about an axis, as three.js Quaternion.setFromAxisAngle.

```ts
og.transform.fromAxisAngle(axis: Vector3, angle: number): Quaternion
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `axis` | `Vector3` | no | A unit axis. |
| `angle` | `number` | no | The angle in radians. |

**Returns** `Quaternion`.

Binding symbol `og_transform_from_axis_angle` · publish builds: kept

```rust
/// A rotation about an axis, as three.js Quaternion.setFromAxisAngle.
pub fn fromAxisAngle(
    /// A unit axis.
    axis: Vector3,
    /// The angle in radians.
    angle: f32,
) -> Quaternion {
}
```

<sub>Module `transform` line 285</sub>
