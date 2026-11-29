<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-IslandMaskDesc"></a>

### `IslandMaskDesc` (desc struct)

The island mask's coast.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `falloff` | `number` | `0.4` | 0 … 1 | — | — | The share of the half size over which the land fades to the lowest height; zero is refused. |

```rust
/// The island mask's coast.
#[og::desc]
pub struct IslandMaskDesc {
    /// The share of the half size over which the land fades to the lowest height; zero is refused.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    pub falloff: f32,
}
```

<sub>Module `procgen` line 899</sub>
