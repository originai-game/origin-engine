<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-StrataDesc"></a>

### `StrataDesc` (desc struct)

Bedrock in beds for thermal erosion: every `thickness` metres a bed whose upper `hard` share is hard rock (sandstone, limestone) over soft (shale), the beds tilted `dip` degrees down towards `azimuth`. Ground whose surface lies in a hard bed stands at `cliff` instead of the talus angle, so scarps, ledges and the lips rivers fall over survive the slumping and the soft rock under them weathers back into stepped cliffs. Half a metre of scree lying on rock buries it: the rock under a talus apron slumps like loose ground. Thickness 0: no bedrock.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `thickness` | `number` | `0` | 0 … 100000 | `m` | — | Metres from one bed to the next (0: no bedrock). |
| `hard` | `number` | `0.4` | 0 … 1 | — | — | The share of each bed that is hard rock. |
| `dip` | `number` | `0` | 0 … 60 | `deg` | — | How far the beds tilt from level. |
| `azimuth` | `number` | `0` | — | `deg` | — | The direction the beds dip down, from +x towards +z. |
| `cliff` | `number` | `80` | 0 … 89 | `deg` | — | The angle a hard bed's face stands at (the talus angle to 89). |

```rust
/// Bedrock in beds for thermal erosion: every `thickness` metres a bed whose upper `hard` share is hard rock (sandstone, limestone) over soft (shale), the beds tilted `dip` degrees down towards `azimuth`. Ground whose surface lies in a hard bed stands at `cliff` instead of the talus angle, so scarps, ledges and the lips rivers fall over survive the slumping and the soft rock under them weathers back into stepped cliffs. Half a metre of scree lying on rock buries it: the rock under a talus apron slumps like loose ground. Thickness 0: no bedrock.
#[og::desc]
pub struct StrataDesc {
    /// Metres from one bed to the next (0: no bedrock).
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    pub thickness: f32,
    /// The share of each bed that is hard rock.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    pub hard: f32,
    /// How far the beds tilt from level.
    #[og::min(0)]
    #[og::max(60)]
    #[og::unit(deg)]
    pub dip: f32,
    /// The direction the beds dip down, from +x towards +z.
    #[og::unit(deg)]
    pub azimuth: f32,
    /// The angle a hard bed's face stands at (the talus angle to 89).
    #[og::default(80)]
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub cliff: f32,
}
```

<sub>Module `procgen` line 964</sub>
