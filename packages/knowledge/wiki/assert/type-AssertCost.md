<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertCost"></a>

### `AssertCost` (struct)

What the default invariants cost, measured outside the tick.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `fields` | `number` | `0` | — | — | — | The reflected fields they check. |
| `ticks` | `number` | `0` | — | — | — | The ticks they checked in this report. |
| `values` | `number` | `0` | — | — | — | The values they read in this report. |
| `totalMs` | `number` | `0` | — | `ms` | — | Their time in this report. |
| `meanUs` | `number` | `0` | — | — | — | Their mean time a tick, in microseconds. |
| `maxUs` | `number` | `0` | — | — | — | Their slowest tick, in microseconds. |

```rust
/// What the default invariants cost, measured outside the tick.
pub struct AssertCost {
    /// The reflected fields they check.
    pub fields: u32,
    /// The ticks they checked in this report.
    pub ticks: u32,
    /// The values they read in this report.
    pub values: f64,
    /// Their time in this report.
    #[og::unit(ms)]
    pub totalMs: f64,
    /// Their mean time a tick, in microseconds.
    pub meanUs: f64,
    /// Their slowest tick, in microseconds.
    pub maxUs: f64,
}
```

<sub>Module `assert` line 133</sub>
