<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`stream`](../stream.md) · [index](../index.md)

<a id="record-StreamAnchor"></a>

### `og.StreamAnchor` (component)

What loads cells: every entity with one (the player, a vehicle, each player of a networked game) loads the cells within their StreamCell.load of it, from its world position. Without any anchor the og.Camera resource's position anchors (refused in an og.net session).

Token `og.StreamAnchor`, registered under the schema name `og.StreamAnchor`; its value type is `StreamAnchor`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `reach` | `number` | `0` | ≥ 0 | `m` | — | Added to every cell's load and unload distances for this anchor: a fast vehicle reaches further than a walker. |
| `maxSpeed` | `number` | `0` | ≥ 0 | `mps` | — | The fastest it moves, for reading ahead: a cell's asset group is fetched once this anchor is within the cell's load distance plus reach plus 2 seconds at this speed. Read only for fetching, never by a tick (0: fetched at the load distance). |

```rust
/// What loads cells: every entity with one (the player, a vehicle, each player of a networked game) loads the cells within their StreamCell.load of it, from its world position. Without any anchor the og.Camera resource's position anchors (refused in an og.net session).
#[og::component]
pub struct StreamAnchor {
    /// Added to every cell's load and unload distances for this anchor: a fast vehicle reaches further than a walker.
    #[og::min(0)]
    #[og::unit(m)]
    pub reach: f32,
    /// The fastest it moves, for reading ahead: a cell's asset group is fetched once this anchor is within the cell's load distance plus reach plus 2 seconds at this speed. Read only for fetching, never by a tick (0: fetched at the load distance).
    #[og::min(0)]
    #[og::unit(mps)]
    pub maxSpeed: f32,
}
```

<sub>Module `stream` line 32</sub>
