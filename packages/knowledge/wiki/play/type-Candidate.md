<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`play`](../play.md) · [index](../index.md)

<a id="type-Candidate"></a>

### `Candidate` (struct)

An entity og.play.candidates found.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity. |
| `distance` | `number` | `0` | — | `m` | — | From the point to its world position. |
| `angle` | `number` | `0` | — | `rad` | — | Between the forward direction and the direction to it, 0 to π. |
| `visible` | `boolean` | `false` | — | — | — | No collider of the filter stands in between (true when sight was not asked). |

```rust
/// An entity og.play.candidates found.
pub struct Candidate {
    /// The entity.
    pub entity: Entity,
    /// From the point to its world position.
    #[og::unit(m)]
    pub distance: f32,
    /// Between the forward direction and the direction to it, 0 to π.
    #[og::unit(rad)]
    pub angle: f32,
    /// No collider of the filter stands in between (true when sight was not asked).
    pub visible: bool,
}
```

<sub>Module `play` line 154</sub>
