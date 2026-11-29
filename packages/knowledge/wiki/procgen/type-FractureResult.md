<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-FractureResult"></a>

### `FractureResult` (struct)

Solid pieces and structural contact bonds produced by og.procgen.fracture.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pieces` | `readonly FracturePiece[]` | `[]` | — | — | — | Closed shard meshes (hand each to og.render.bufferGeometry). |
| `bonds` | `readonly FractureBond[]` | `[]` | — | — | — | Contact bonds between adjacent shards. |

```rust
/// Solid pieces and structural contact bonds produced by og.procgen.fracture.
pub struct FractureResult {
    /// Closed shard meshes (hand each to og.render.bufferGeometry).
    pub pieces: List<FracturePiece>,
    /// Contact bonds between adjacent shards.
    pub bonds: List<FractureBond>,
}
```

<sub>Module `procgen` line 3150</sub>
