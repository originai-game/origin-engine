<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-CombineRule"></a>

### `CombineRule` (enum)

How two colliders' friction or restitution coefficients combine.

A string: one of the variants below. The zero value is `"average"`.

| Variant | Doc |
|---|---|
| `"average"` | Arithmetic mean of both colliders. |
| `"min"` | Minimum of both colliders. |
| `"multiply"` | Product of both colliders. |
| `"max"` | Maximum of both colliders. |

```rust
/// How two colliders' friction or restitution coefficients combine.
pub enum CombineRule {
    /// Arithmetic mean of both colliders.
    average,
    /// Minimum of both colliders.
    min,
    /// Product of both colliders.
    multiply,
    /// Maximum of both colliders.
    max,
}
```

<sub>Module `physics` line 157</sub>
