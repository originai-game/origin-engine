<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeProgramResult"></a>

### `ProbeProgramResult` (struct)

What a program observed: one answer per operation that ran. A false, or entity's null, stops the program and `refused` names its index.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `results` | `readonly WireValue[]` | `[]` | — | — | — | The answers, in order. |
| `refused` | `number \| null` | `null` | — | — | — | The index of the refusing operation, or null. |
| `tick` | `number` | `0` | — | — | — | The tick after the last operation that ran. |

```rust
/// What a program observed: one answer per operation that ran. A false, or entity's null, stops the program and `refused` names its index.
pub struct ProbeProgramResult {
    /// The answers, in order.
    pub results: List<WireValue>,
    /// The index of the refusing operation, or null.
    pub refused: Option<u32>,
    /// The tick after the last operation that ran.
    pub tick: u32,
}
```

<sub>Module `probe` line 370</sub>
