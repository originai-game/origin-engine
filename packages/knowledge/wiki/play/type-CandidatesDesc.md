<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`play`](../play.md) · [index](../index.md)

<a id="type-CandidatesDesc"></a>

### `CandidatesDesc` (desc struct)

Where og.play.candidates looks from, how far, in which cone, among which entities and whether it looks for walls in between.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `from` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The point looked from, in world space. |
| `forward` | `Vector3` | `{ x: 0, y: 0, z: -1 }` | — | — | — | The direction angles are measured from; it need not be normalised and must not be zero. |
| `range` | `number` | `0` | ≥ 0 | `m` | — | How far it looks; 0 finds nothing. |
| `cone` | `number` | `0` | ≥ 0 | `rad` | — | The cone's half angle about `forward`; 0, or π and more, takes every direction. |
| `with` | `string` | `""` | — | — | — | The component the entities carry (og.Interactable, a game's component), by its name. |
| `sight` | `boolean` | `false` | — | — | — | Cast a ray to each one through `filter`: Candidate.visible is false when a collider stands in between. |
| `filter` | `QueryFilter` | `{}` | — | — | — | The colliders that block sight (exclude: the looker's own body). |

```rust
/// Where og.play.candidates looks from, how far, in which cone, among which entities and whether it looks for walls in between.
#[og::desc]
pub struct CandidatesDesc {
    /// The point looked from, in world space.
    #[og::unit(m)]
    pub from: Vector3,
    /// The direction angles are measured from; it need not be normalised and must not be zero.
    #[og::default(0, 0, -1)]
    pub forward: Vector3,
    /// How far it looks; 0 finds nothing.
    #[og::min(0)]
    #[og::unit(m)]
    pub range: f32,
    /// The cone's half angle about `forward`; 0, or π and more, takes every direction.
    #[og::min(0)]
    #[og::unit(rad)]
    pub cone: f32,
    /// The component the entities carry (og.Interactable, a game's component), by its name.
    pub with: String,
    /// Cast a ray to each one through `filter`: Candidate.visible is false when a collider stands in between.
    pub sight: bool,
    /// The colliders that block sight (exclude: the looker's own body).
    pub filter: QueryFilter,
}
```

<sub>Module `play` line 129</sub>
