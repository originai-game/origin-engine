<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-Color"></a>

### `Color` (struct)

A linear RGB colour, as three.js Color with colour management on. Components are usually between 0 and 1; above 1 is HDR.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `r` | `number` | `0` | — | — | — | The red component. |
| `g` | `number` | `0` | — | — | — | The green component. |
| `b` | `number` | `0` | — | — | — | The blue component. |

```rust
/// A linear RGB colour, as three.js Color with colour management on. Components are usually between 0 and 1; above 1 is HDR.
pub struct Color {
    /// The red component.
    pub r: f32,
    /// The green component.
    pub g: f32,
    /// The blue component.
    pub b: f32,
}
```

<sub>Module `math` line 42</sub>
