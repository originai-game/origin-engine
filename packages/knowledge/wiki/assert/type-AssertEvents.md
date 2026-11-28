<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertEvents"></a>

### `AssertEvents` (struct)

The assertions' stream since the last read.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `epoch` | `number` | `0` | — | — | — | The report the events belong to now (take moves it on). |
| `events` | `readonly AssertEvent[]` | `[]` | — | — | — | In the order they happened. |
| `dropped` | `number` | `0` | — | — | — | Events past the 4,096 held between reads. |

```rust
/// The assertions' stream since the last read.
pub struct AssertEvents {
    /// The report the events belong to now (take moves it on).
    pub epoch: u32,
    /// In the order they happened.
    pub events: List<AssertEvent>,
    /// Events past the 4,096 held between reads.
    pub dropped: u32,
}
```

<sub>Module `assert` line 186</sub>
