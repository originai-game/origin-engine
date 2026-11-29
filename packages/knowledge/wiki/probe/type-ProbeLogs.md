<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeLogs"></a>

### `ProbeLogs` (struct)

Recent probe logs and warnings (up to 512 entries).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entries` | `readonly ProbeLogEntry[]` | `[]` | — | — | — | Entries in chronological order. |
| `dropped` | `number` | `0` | — | — | — | Older entries evicted before this read. |

```rust
/// Recent probe logs and warnings (up to 512 entries).
pub struct ProbeLogs {
    /// Entries in chronological order.
    pub entries: List<ProbeLogEntry>,
    /// Older entries evicted before this read.
    pub dropped: u32,
}
```

<sub>Module `probe` line 1225</sub>
