<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertEvent"></a>

### `AssertEvent` (struct)

One event of the assertions' stream (probe.assertionEvents): a first firing or a first violation.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `outcome` | `string` | `""` | — | — | — | `fired` (a sometimes held, a reachable ran, an each's bucket held) or `violated` (an always failed, an unreachable ran), each once per site or bucket in a report. |
| `tick` | `number` | `0` | — | — | — | The tick it happened at, numbered as AssertViolation.tick. |
| `kind` | `AssertKind` | `"always"` | — | — | — | The site's kind. |
| `origin` | `AssertOrigin` | `"game"` | — | — | — | Who declared it. |
| `name` | `string` | `""` | — | — | — | Its name. |
| `location` | `string` | `""` | — | — | — | Its place. |
| `key` | `string` | `""` | — | — | optional | An each's bucket. |
| `details` | `WireValue` | `null` | — | — | — | What the call passed as details. |
| `entity` | `string \| null` | `null` | — | — | optional | A violation's entity (a default invariant). |
| `component` | `string \| null` | `null` | — | — | optional | A violation's record. |
| `field` | `string \| null` | `null` | — | — | optional | A violation's field. |
| `value` | `WireValue` | `null` | — | — | optional | A violation's value. |
| `message` | `string` | `""` | — | — | optional | A violation in words. |

```rust
/// One event of the assertions' stream (probe.assertionEvents): a first firing or a first violation.
pub struct AssertEvent {
    /// `fired` (a sometimes held, a reachable ran, an each's bucket held) or `violated` (an always failed, an unreachable ran), each once per site or bucket in a report.
    pub outcome: String,
    /// The tick it happened at, numbered as AssertViolation.tick.
    pub tick: u32,
    /// The site's kind.
    pub kind: AssertKind,
    /// Who declared it.
    pub origin: AssertOrigin,
    /// Its name.
    pub name: String,
    /// Its place.
    pub location: String,
    /// An each's bucket.
    #[og::optional]
    pub key: String,
    /// What the call passed as details.
    pub details: WireValue,
    /// A violation's entity (a default invariant).
    #[og::optional]
    pub entity: Option<String>,
    /// A violation's record.
    #[og::optional]
    pub component: Option<String>,
    /// A violation's field.
    #[og::optional]
    pub field: Option<String>,
    /// A violation's value.
    #[og::optional]
    pub value: WireValue,
    /// A violation in words.
    #[og::optional]
    pub message: String,
}
```

<sub>Module `assert` line 150</sub>
