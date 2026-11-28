<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-StaggerDesc"></a>

### `StaggerDesc` (desc struct)

GSAP's stagger object: each target's start offset by its distance from `from`.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `each` | `number \| null` | `null` | — | `s` | — | Seconds between neighbours. |
| `amount` | `number \| null` | `null` | — | `s` | — | Seconds over all of them (wins over each). |
| `from` | `string \| number \| null` | `null` | — | — | — | `start` (null), `center`, `end`, `edges` (both ends first), `random` (a seeded shuffle), or a target's index. |
| `grid` | `readonly number[] \| null` | `null` | — | — | — | `[rows, columns]`: distances measured on that grid. |
| `ease` | `Ease` | `"none"` | — | — | — | Distributes the offsets through a curve. |

```rust
/// GSAP's stagger object: each target's start offset by its distance from `from`.
#[og::desc]
pub struct StaggerDesc {
    /// Seconds between neighbours.
    #[og::unit(s)]
    pub each: Option<f32>,
    /// Seconds over all of them (wins over each).
    #[og::unit(s)]
    pub amount: Option<f32>,
    /// `start` (null), `center`, `end`, `edges` (both ends first), `random` (a seeded shuffle), or a target's index.
    pub from: Option<OneOf<String, u32>>,
    /// `[rows, columns]`: distances measured on that grid.
    pub grid: Option<List<u32>>,
    /// Distributes the offsets through a curve.
    #[og::default(none)]
    pub ease: Ease,
}
```

<sub>Module `tween` line 252</sub>
