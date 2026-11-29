<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ModularShell"></a>

### `ModularShell` (struct)

The grid's surfaces built as meshes: `floor`, `ceiling` (and a stair hole's rim), `wall`, `cap` (the top level's solid cells beside space) and `stairs`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `slab` | `number` | `0` | ≥ 0 | `m` | — | Metres of slab under each level's floor: a ceiling hangs this far under the floor above. |
| `riser` | `number` | `0` | — | `m` | — | The greatest height of a step, metres; a flight takes as many as it needs. |

```rust
/// The grid's surfaces built as meshes: `floor`, `ceiling` (and a stair hole's rim), `wall`, `cap` (the top level's solid cells beside space) and `stairs`.
pub struct ModularShell {
    /// Metres of slab under each level's floor: a ceiling hangs this far under the floor above.
    #[og::unit(m)]
    #[og::min(0)]
    pub slab: f64,
    /// The greatest height of a step, metres; a flight takes as many as it needs.
    #[og::unit(m)]
    pub riser: f64,
}
```

<sub>Module `procgen` line 3073</sub>
