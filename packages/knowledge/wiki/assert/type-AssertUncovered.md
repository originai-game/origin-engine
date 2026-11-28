<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertUncovered"></a>

### `AssertUncovered` (struct)

A sometimes, reachable or each bucket that never fired.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `AssertKind` | `"always"` | — | — | — | The site's kind. |
| `name` | `string` | `""` | — | — | — | Its name. |
| `location` | `string` | `""` | — | — | — | Its place. |
| `key` | `string` | `""` | — | — | optional | An each's bucket that never held. |
| `ran` | `boolean` | `false` | — | — | optional | Whether it was called at all (false: the run never got there). |

```rust
/// A sometimes, reachable or each bucket that never fired.
pub struct AssertUncovered {
    /// The site's kind.
    pub kind: AssertKind,
    /// Its name.
    pub name: String,
    /// Its place.
    pub location: String,
    /// An each's bucket that never held.
    #[og::optional]
    pub key: String,
    /// Whether it was called at all (false: the run never got there).
    #[og::optional]
    pub ran: bool,
}
```

<sub>Module `assert` line 117</sub>
