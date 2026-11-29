<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-SweepKey"></a>

### `SweepKey` (struct)

A value at a fraction of a sweep's path: linear between keys, held before the first and past the last.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `t` | `number` | `0` | — | `ratio` | — | The fraction of the path's length, 0 to 1. |
| `value` | `number` | `0` | — | — | — | The value there. |

```rust
/// A value at a fraction of a sweep's path: linear between keys, held before the first and past the last.
pub struct SweepKey {
    /// The fraction of the path's length, 0 to 1.
    #[og::unit(ratio)]
    pub t: f32,
    /// The value there.
    pub value: f32,
}
```

<sub>Module `render` line 4221</sub>
