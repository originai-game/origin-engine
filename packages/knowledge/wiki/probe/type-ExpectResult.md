<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ExpectResult"></a>

### `ExpectResult` (struct)

One evaluated expectation.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick it was evaluated at. |
| `at` | `number \| null` | `null` | — | `s` | — | The script step's time, when a script ran it. |
| `expect` | `string` | `""` | — | — | — | As written after `expect:`. |
| `kind` | `string` | `""` | — | — | — | `entity`, `event`, `ui`, `region`, `frame` or `state`. |
| `status` | `ExpectStatus` | `"pass"` | — | — | — | The outcome. |
| `expected` | `WireValue` | `null` | — | — | — | What was expected. |
| `observed` | `WireValue` | `null` | — | — | — | What was there. |
| `reason` | `string` | `""` | — | — | — | Why it failed or was unchecked; empty on a pass. |

```rust
/// One evaluated expectation.
pub struct ExpectResult {
    /// The tick it was evaluated at.
    pub tick: u32,
    /// The script step's time, when a script ran it.
    #[og::unit(s)]
    pub at: Option<f32>,
    /// As written after `expect:`.
    pub expect: String,
    /// `entity`, `event`, `ui`, `region`, `frame` or `state`.
    pub kind: String,
    /// The outcome.
    pub status: ExpectStatus,
    /// What was expected.
    pub expected: WireValue,
    /// What was there.
    pub observed: WireValue,
    /// Why it failed or was unchecked; empty on a pass.
    pub reason: String,
}
```

<sub>Module `probe` line 1197</sub>
