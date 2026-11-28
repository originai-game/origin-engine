<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertSite"></a>

### `AssertSite` (struct)

One assertion in the report: by its kind, name and place.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `AssertKind` | `"always"` | — | — | — | Its kind. |
| `origin` | `AssertOrigin` | `"game"` | — | — | — | Who declared it. |
| `name` | `string` | `""` | — | — | — | Its name. |
| `location` | `string` | `""` | — | — | — | Where it is called; for a default invariant, the record and field (`Health.hp`). |
| `ran` | `boolean` | `false` | — | — | — | Whether it was called in this report (a site the build found may never run). |
| `fired` | `boolean` | `false` | — | — | — | Whether a sometimes held, a reachable ran, or an each's bucket held. |
| `firstTick` | `number \| null` | `null` | — | — | — | The first tick it fired. |
| `failures` | `number` | `0` | — | — | — | How many calls violated it. |
| `buckets` | `readonly AssertBucket[]` | `[]` | — | — | optional | An each's buckets, in the order first seen. |
| `bucketsDropped` | `number` | `0` | — | — | optional | An each's buckets past the 1,024 kept. |

```rust
/// One assertion in the report: by its kind, name and place.
pub struct AssertSite {
    /// Its kind.
    pub kind: AssertKind,
    /// Who declared it.
    pub origin: AssertOrigin,
    /// Its name.
    pub name: String,
    /// Where it is called; for a default invariant, the record and field (`Health.hp`).
    pub location: String,
    /// Whether it was called in this report (a site the build found may never run).
    pub ran: bool,
    /// Whether a sometimes held, a reachable ran, or an each's bucket held.
    pub fired: bool,
    /// The first tick it fired.
    pub firstTick: Option<u32>,
    /// How many calls violated it.
    pub failures: u32,
    /// An each's buckets, in the order first seen.
    #[og::optional]
    pub buckets: List<AssertBucket>,
    /// An each's buckets past the 1,024 kept.
    #[og::optional]
    pub bucketsDropped: u32,
}
```

<sub>Module `assert` line 59</sub>
