<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="fn-heading"></a>

### `og.transform.heading`

The heading an object with this rotation faces: the angle about +Y from +Z towards +X of its forward, so 0 faces +Z and half pi faces +X. The heading of a direction is math.atan2(x, z).

Also known as: yaw, facing angle, compass direction, Unity eulerAngles.y, three.js rotation.y

```ts
og.transform.heading(quaternion: Quaternion): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `quaternion` | `Quaternion` | no | The object's rotation. |

**Returns** `number`: The heading in radians, from -π to π.

Binding symbol `og_transform_heading` · publish builds: kept

```rust
/// The heading an object with this rotation faces: the angle about +Y from +Z towards +X of its forward, so 0 faces +Z and half pi faces +X. The heading of a direction is math.atan2(x, z).
#[og::aliases("yaw, facing angle, compass direction, Unity eulerAngles.y, three.js rotation.y")]
#[og::returns("The heading in radians, from -π to π.")]
pub fn heading(
    /// The object's rotation.
    quaternion: Quaternion,
) -> f32 {
}
```

<sub>Module `transform` line 225</sub>
