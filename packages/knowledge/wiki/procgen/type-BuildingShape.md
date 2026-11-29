<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingShape"></a>

### `BuildingShape` (struct)

A triangle mesh with positions only (a collider's or a navmesh bake's input).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `positions` | `Float32Array` | — | — | — | — | x y z per vertex. |
| `indices` | `Uint32Array` | — | — | — | — | Triangles, counter-clockwise from their front. |

```rust
/// A triangle mesh with positions only (a collider's or a navmesh bake's input).
pub struct BuildingShape {
    /// x y z per vertex.
    pub positions: Float32Array,
    /// Triangles, counter-clockwise from their front.
    pub indices: Uint32Array,
}
```

<sub>Module `procgen` line 2389</sub>
