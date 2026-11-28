<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-VehicleDrive"></a>

### `VehicleDrive` (enum)

Which wheels the engine drives: Vehicle.drive.

A string: one of the variants below. The zero value is `"rear"`.

| Variant | Doc |
|---|---|
| `"rear"` | The rear wheels drive. |
| `"front"` | The front wheels drive. |
| `"all"` | Every wheel drives. |

```rust
/// Which wheels the engine drives: Vehicle.drive.
pub enum VehicleDrive {
    /// The rear wheels drive.
    rear,
    /// The front wheels drive.
    front,
    /// Every wheel drives.
    all,
}
```

<sub>Module `physics` line 1030</sub>
