<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeStreamMemory"></a>

### `ProbeStreamMemory` (struct)

The streaming memory budget (og.stream.budget): what the admitted groups' assets take.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `budget` | `number` | `0` | — | `bytes` | — | The budget. |
| `used` | `number` | `0` | — | `bytes` | — | What the admitted groups take now. |
| `peak` | `number` | `0` | — | `bytes` | — | The most they took at once. |

```rust
/// The streaming memory budget (og.stream.budget): what the admitted groups' assets take.
pub struct ProbeStreamMemory {
    /// The budget.
    #[og::unit(bytes)]
    pub budget: f64,
    /// What the admitted groups take now.
    #[og::unit(bytes)]
    pub used: f64,
    /// The most they took at once.
    #[og::unit(bytes)]
    pub peak: f64,
}
```

<sub>Module `probe` line 457</sub>
