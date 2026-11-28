<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeTiming"></a>

### `ProbeTiming` (struct)

One named span of the last tick or frame.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | A system's name, or a render pass's (`Main`, `Cascade0`, `Bloom`). |
| `ms` | `number` | `0` | — | `ms` | — | Its time. |

```rust
/// One named span of the last tick or frame.
pub struct ProbeTiming {
    /// A system's name, or a render pass's (`Main`, `Cascade0`, `Bloom`).
    pub name: String,
    /// Its time.
    #[og::unit(ms)]
    pub ms: f32,
}
```

<sub>Module `probe` line 127</sub>
