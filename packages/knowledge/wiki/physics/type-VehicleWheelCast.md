<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-VehicleWheelCast"></a>

### `VehicleWheelCast` (enum)

The 3D wheel contact cast shape.

A string: one of the variants below. The zero value is `"ray"`.

| Variant | Doc |
|---|---|
| `"ray"` | Ray through full droop plus wheel radius. |
| `"sphere"` | Sphere sweep through full droop. |
| `"cylinder"` | Steered cylinder sweep through full droop. |

```rust
/// The 3D wheel contact cast shape.
pub enum VehicleWheelCast {
    /// Ray through full droop plus wheel radius.
    ray,
    /// Sphere sweep through full droop.
    sphere,
    /// Steered cylinder sweep through full droop.
    cylinder,
}
```

<sub>Module `physics` line 1373</sub>
