<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-MaterialInput"></a>

### `MaterialInput` (enum)

A field a material band reads, made from the heights as the materials stage finds them.

A string: one of the variants below. The zero value is `"height"`.

| Variant | Doc |
|---|---|
| `"height"` | Metres above the terrain's origin. |
| `"slope"` | Degrees from level, 0 to 90. |
| `"convexity"` | Metres the ground stands above the mean height of the square `convexity` metres wide around it: positive on crests and ridges, negative in hollows, gullies and at a cliff's foot. |
| `"wetness"` | The topographic wetness index ln(a / tan slope) over the latest flow: about 0 to 4 on crests, 8 to 15 in wet hollows and valley floors. Needs a flow stage before. |
| `"moisture"` | The moisture field (the stage's `moisture`), 0 to 1. Needs a flow stage before. |
| `"flow"` | The upslope area draining through the sample, in m². Needs a flow stage before. |
| `"exposure"` | The cosine between the ground's normal and the stage's `exposure` direction: 1 facing it, -1 facing away. |
| `"noise"` | World-space fractal noise in -1..1 (the stage's `breakup` wavelength and octaves). |
| `"water"` | Metres to the nearest river, lake or sea of the water stage before the materials (1000000 everywhere without one): 0 to a few metres for wet banks and shores. |
| `"talus"` | Metres of scree the latest thermal stage laid on the sample (what slumped onto it and stayed): the talus aprons at the feet of cliffs and steep slopes, where a scree layer and its scattered stones belong. Needs a thermal stage before. |

```rust
/// A field a material band reads, made from the heights as the materials stage finds them.
pub enum MaterialInput {
    /// Metres above the terrain's origin.
    height,
    /// Degrees from level, 0 to 90.
    slope,
    /// Metres the ground stands above the mean height of the square `convexity` metres wide around it: positive on crests and ridges, negative in hollows, gullies and at a cliff's foot.
    convexity,
    /// The topographic wetness index ln(a / tan slope) over the latest flow: about 0 to 4 on crests, 8 to 15 in wet hollows and valley floors. Needs a flow stage before.
    wetness,
    /// The moisture field (the stage's `moisture`), 0 to 1. Needs a flow stage before.
    moisture,
    /// The upslope area draining through the sample, in m². Needs a flow stage before.
    flow,
    /// The cosine between the ground's normal and the stage's `exposure` direction: 1 facing it, -1 facing away.
    exposure,
    /// World-space fractal noise in -1..1 (the stage's `breakup` wavelength and octaves).
    noise,
    /// Metres to the nearest river, lake or sea of the water stage before the materials (1000000 everywhere without one): 0 to a few metres for wet banks and shores.
    water,
    /// Metres of scree the latest thermal stage laid on the sample (what slumped onto it and stayed): the talus aprons at the feet of cliffs and steep slopes, where a scree layer and its scattered stones belong. Needs a thermal stage before.
    talus,
}
```

<sub>Module `procgen` line 1115</sub>
