<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFacade"></a>

### `BuildingFacade` (struct)

A facade: its parts along a wall, left to right seen from outside.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `parts` | `readonly BuildingFacadePart[]` | `[]` | — | — | — | Its parts. |

```rust
/// A facade: its parts along a wall, left to right seen from outside.
pub struct BuildingFacade {
    /// Its parts.
    pub parts: List<BuildingFacadePart>,
}
```

<sub>Module `procgen` line 2822</sub>
