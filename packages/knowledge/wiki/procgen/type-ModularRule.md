<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ModularRule"></a>

### `ModularRule` (struct)

Which piece goes where: the first rule at a place whose `inside` holds the space cell's value and `outside` the other cell's (each empty: any; cells beyond the grid match only an empty `outside`) draws one of its pieces by weight; with no pieces the place stays bare.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `at` | `ModularAt` | `"floor"` | — | — | — | The place. |
| `inside` | `readonly number[]` | `[]` | — | — | — | The space cell's values it accepts. |
| `outside` | `readonly number[]` | `[]` | — | — | — | The other cell's values it accepts. |
| `pieces` | `readonly ModularPick[]` | `[]` | — | — | — | The pieces it draws from. |

```rust
/// Which piece goes where: the first rule at a place whose `inside` holds the space cell's value and `outside` the other cell's (each empty: any; cells beyond the grid match only an empty `outside`) draws one of its pieces by weight; with no pieces the place stays bare.
pub struct ModularRule {
    /// The place.
    pub at: ModularAt,
    /// The space cell's values it accepts.
    pub inside: List<u32>,
    /// The other cell's values it accepts.
    pub outside: List<u32>,
    /// The pieces it draws from.
    pub pieces: List<ModularPick>,
}
```

<sub>Module `procgen` line 3123</sub>
