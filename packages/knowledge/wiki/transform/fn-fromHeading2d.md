<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="fn-fromHeading2d"></a>

### `og.transform.fromHeading2d`

The rotation of a 2D thing facing a heading: a turn about +Z from +X towards +Y, so 0 faces +X and half pi faces +Y (up).

Also known as: 2D angle to rotation, rotate a sprite by an angle, Unity Quaternion.Euler(0, 0, z), Godot Node2D.rotation

```ts
og.transform.fromHeading2d(heading: number): Quaternion
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `heading` | `number` | no | The 2D heading in radians. |

**Returns** `Quaternion`.

Binding symbol `og_transform_from_heading2d` · publish builds: kept

```rust
/// The rotation of a 2D thing facing a heading: a turn about +Z from +X towards +Y, so 0 faces +X and half pi faces +Y (up).
#[og::aliases(
    "2D angle to rotation, rotate a sprite by an angle, Unity Quaternion.Euler(0, 0, z), Godot Node2D.rotation"
)]
pub fn fromHeading2d(
    /// The 2D heading in radians.
    heading: f32,
) -> Quaternion {
}
```

<sub>Module `transform` line 275</sub>
