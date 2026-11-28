<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`play`](../play.md) · [index](../index.md)

<a id="type-VolumeShape"></a>

### `VolumeShape` (enum)

A hit or hurt volume's shape: og.HitVolume.shape and og.HurtVolume.shape.

A string: one of the variants below. The zero value is `"sphere"`.

| Variant | Doc |
|---|---|
| `"sphere"` | A sphere of `radius` (a circle in 2D). |
| `"capsule"` | A capsule along its local y of `radius`, with `height` between the cap centres (three.js CapsuleGeometry). |
| `"box"` | A box of `size`, its full extents (three.js BoxGeometry). |

```rust
/// A hit or hurt volume's shape: og.HitVolume.shape and og.HurtVolume.shape.
pub enum VolumeShape {
    /// A sphere of `radius` (a circle in 2D).
    sphere,
    /// A capsule along its local y of `radius`, with `height` between the cap centres (three.js CapsuleGeometry).
    capsule,
    /// A box of `size`, its full extents (three.js BoxGeometry).
    r#box,
}
```

<sub>Module `play` line 4</sub>
