<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-SystemDump"></a>

### `SystemDump` (struct)

One system: declared access, matched count, and timing (ms, totalMs, runs) when the host supplies a clock.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Its name. |
| `matched` | `number \| null` | `null` | — | — | — | Entities its queries match now; null for a system the host did not declare to the probe. |
| `reads` | `readonly string[] \| null` | `null` | — | — | — | What it declared it reads; null when undeclared. |
| `writes` | `readonly string[] \| null` | `null` | — | — | — | What it declared it writes; null when undeclared. |
| `ms` | `number \| null` | `null` | — | `ms` | — | Time it took on the last tick; null when not measured. |
| `totalMs` | `number \| null` | `null` | — | `ms` | optional | Cumulative milliseconds across timed runs; null when not measured. |
| `runs` | `number` | `0` | — | — | optional | Number of timed runs accumulated in totalMs. |
| `neverMatched` | `readonly string[] \| null` | `null` | — | — | optional | For a system that ran but never matched an entity: the smallest set of its required components no entity ever had together (empty when each set existed but its without or timing missed it). Null otherwise. og run and og test warn about each game system with one. |

```rust
/// One system: declared access, matched count, and timing (ms, totalMs, runs) when the host supplies a clock.
pub struct SystemDump {
    /// Its name.
    pub name: String,
    /// Entities its queries match now; null for a system the host did not declare to the probe.
    pub matched: Option<u32>,
    /// What it declared it reads; null when undeclared.
    pub reads: Option<List<String>>,
    /// What it declared it writes; null when undeclared.
    pub writes: Option<List<String>>,
    /// Time it took on the last tick; null when not measured.
    #[og::unit(ms)]
    pub ms: Option<f32>,
    /// Cumulative milliseconds across timed runs; null when not measured.
    #[og::unit(ms)]
    #[og::optional]
    pub totalMs: Option<f32>,
    /// Number of timed runs accumulated in totalMs.
    #[og::optional]
    pub runs: u32,
    /// For a system that ran but never matched an entity: the smallest set of its required components no entity ever had together (empty when each set existed but its without or timing missed it). Null otherwise. og run and og test warn about each game system with one.
    #[og::optional]
    pub neverMatched: Option<List<String>>,
}
```

<sub>Module `probe` line 737</sub>
