<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-CliffsDesc"></a>

### `CliffsDesc` (desc struct)

Cliffs on the ground as it stands: each band steeper than `slope` dropping `height` or more becomes a scarp. The ground is cut to the band's foot in front of it (under a talus apron) and filled to its top behind it, so the collision surface steps where the rock does, and a near-vertical bedded rock face stands over the step: hard beds jutting over recessed soft rock every `bed` metres, cut by joints about `joint` metres apart, drawn with `layer`.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `slope` | `number` | `50` | 10 … 89 | `deg` | — | The least slope a cliff's ground stands at. |
| `height` | `number` | `4` | ≥ 0 | `m` | — | The least drop of a band to be a cliff. |
| `step` | `number` | `1` | 0.25 … 8 | `m` | — | Metres between stations along a face. |
| `relief` | `number` | `1.2` | 0 … 4 | `m` | — | How far a hard bed juts out of the soft rock under it. |
| `bed` | `number` | `1.2` | 0.1 … 50 | `m` | — | Metres from one bed to the next. |
| `hard` | `number` | `0.45` | 0 … 1 | `ratio` | — | The share of each bed that is hard rock. |
| `joint` | `number` | `3` | 0.2 … 100 | `m` | — | The mean length of a bed's blocks between joints. |
| `batter` | `number` | `10` | 0 … 40 | `deg` | — | How far the face leans back from vertical (0: a sheer wall). |
| `talus` | `number` | `0.15` | 0 … 0.6 | `ratio` | — | How high the talus apron at the foot stands against the face, as a share of its drop; it runs out at 35 degrees (0: none). |
| `layer` | `number \| null` | `null` | — | — | — | The terrain layer the faces are drawn with (0 to 15), whatever the layers' slope rules lay there; their foot and lip take the ground's; absent: the rules decide on the face too. |
| `apron` | `number \| null` | `null` | — | — | — | The layer painted over the talus aprons at the faces' feet (0 to 15), over the materials, thinning out to their toes; absent paints none. |

```rust
/// Cliffs on the ground as it stands: each band steeper than `slope` dropping `height` or more becomes a scarp. The ground is cut to the band's foot in front of it (under a talus apron) and filled to its top behind it, so the collision surface steps where the rock does, and a near-vertical bedded rock face stands over the step: hard beds jutting over recessed soft rock every `bed` metres, cut by joints about `joint` metres apart, drawn with `layer`.
#[og::desc]
pub struct CliffsDesc {
    /// The least slope a cliff's ground stands at.
    #[og::default(50)]
    #[og::min(10)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub slope: f32,
    /// The least drop of a band to be a cliff.
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// Metres between stations along a face.
    #[og::default(1)]
    #[og::min(0.25)]
    #[og::max(8)]
    #[og::unit(m)]
    pub step: f32,
    /// How far a hard bed juts out of the soft rock under it.
    #[og::default(1.2)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(m)]
    pub relief: f32,
    /// Metres from one bed to the next.
    #[og::default(1.2)]
    #[og::min(0.1)]
    #[og::max(50)]
    #[og::unit(m)]
    pub bed: f32,
    /// The share of each bed that is hard rock.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub hard: f32,
    /// The mean length of a bed's blocks between joints.
    #[og::default(3)]
    #[og::min(0.2)]
    #[og::max(100)]
    #[og::unit(m)]
    pub joint: f32,
    /// How far the face leans back from vertical (0: a sheer wall).
    #[og::default(10)]
    #[og::min(0)]
    #[og::max(40)]
    #[og::unit(deg)]
    pub batter: f32,
    /// How high the talus apron at the foot stands against the face, as a share of its drop; it runs out at 35 degrees (0: none).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(0.6)]
    #[og::unit(ratio)]
    pub talus: f32,
    /// The terrain layer the faces are drawn with (0 to 15), whatever the layers' slope rules lay there; their foot and lip take the ground's; absent: the rules decide on the face too.
    pub layer: Option<u32>,
    /// The layer painted over the talus aprons at the faces' feet (0 to 15), over the materials, thinning out to their toes; absent paints none.
    pub apron: Option<u32>,
}
```

<sub>Module `procgen` line 1826</sub>
