<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertViolation"></a>

### `AssertViolation` (struct)

A site's first violation.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `AssertKind` | `"always"` | — | — | — | The site's kind. |
| `origin` | `AssertOrigin` | `"game"` | — | — | — | Who declared it. |
| `name` | `string` | `""` | — | — | — | Its name. |
| `location` | `string` | `""` | — | — | — | Its place. |
| `tick` | `number` | `0` | — | — | — | The first tick it failed: the tick whose systems produced the failing state (og.Time.tick inside them), the same number for a game call, a default invariant and a playtest invariant checked after that tick. |
| `entity` | `string \| null` | `null` | — | — | — | The entity a default invariant found it on (its probe id). |
| `component` | `string \| null` | `null` | — | — | — | The record: a component or a resource. |
| `field` | `string \| null` | `null` | — | — | — | The field. |
| `value` | `WireValue` | `null` | — | — | — | What was there (a NaN or an infinity as text). |
| `expected` | `WireValue` | `null` | — | — | — | What was expected: a range, live, finite, the bounds. |
| `message` | `string` | `""` | — | — | — | What went wrong, in words. |
| `details` | `WireValue` | `null` | — | — | — | What the call passed as details. |
| `failures` | `number` | `0` | — | — | — | How many calls violated the site in this report. |
| `lastTick` | `number` | `0` | — | — | — | The last tick it failed. |

```rust
/// A site's first violation.
pub struct AssertViolation {
    /// The site's kind.
    pub kind: AssertKind,
    /// Who declared it.
    pub origin: AssertOrigin,
    /// Its name.
    pub name: String,
    /// Its place.
    pub location: String,
    /// The first tick it failed: the tick whose systems produced the failing state (og.Time.tick inside them), the same number for a game call, a default invariant and a playtest invariant checked after that tick.
    pub tick: u32,
    /// The entity a default invariant found it on (its probe id).
    pub entity: Option<String>,
    /// The record: a component or a resource.
    pub component: Option<String>,
    /// The field.
    pub field: Option<String>,
    /// What was there (a NaN or an infinity as text).
    pub value: WireValue,
    /// What was expected: a range, live, finite, the bounds.
    pub expected: WireValue,
    /// What went wrong, in words.
    pub message: String,
    /// What the call passed as details.
    pub details: WireValue,
    /// How many calls violated the site in this report.
    pub failures: u32,
    /// The last tick it failed.
    pub lastTick: u32,
}
```

<sub>Module `assert` line 85</sub>
