<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertRecord"></a>

### `AssertRecord` (struct)

One assertion call the runtime reports to the engine (og.assert.record): its first call, a violation, or its first firing in a report.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `AssertKind` | `"always"` | — | — | — | The assertion's kind. |
| `name` | `string` | `""` | — | — | — | Its name. |
| `location` | `string` | `""` | — | — | — | Where it is called (`src/player.ts:42`); empty when the build did not record one. |
| `condition` | `boolean \| null` | `null` | — | — | — | The condition (true for reachable and unreachable, which have none). Required: a record without one is refused (the call answers the epoch and counts nothing). |
| `key` | `string` | `""` | — | — | — | The bucket of an each, as text; empty otherwise. |
| `details` | `WireValue` | `null` | — | — | — | What the call passed as details (null for none). |
| `tick` | `number` | `0` | — | — | — | The tick of the call. |
| `declared` | `boolean` | `false` | — | — | — | A site the build found, sent before it runs: listed, not counted as a call. |

```rust
/// One assertion call the runtime reports to the engine (og.assert.record): its first call, a violation, or its first firing in a report.
pub struct AssertRecord {
    /// The assertion's kind.
    pub kind: AssertKind,
    /// Its name.
    pub name: String,
    /// Where it is called (`src/player.ts:42`); empty when the build did not record one.
    pub location: String,
    /// The condition (true for reachable and unreachable, which have none). Required: a record without one is refused (the call answers the epoch and counts nothing).
    pub condition: Option<bool>,
    /// The bucket of an each, as text; empty otherwise.
    pub key: String,
    /// What the call passed as details (null for none).
    pub details: WireValue,
    /// The tick of the call.
    pub tick: u32,
    /// A site the build found, sent before it runs: listed, not counted as a call.
    pub declared: bool,
}
```

<sub>Module `assert` line 19</sub>
