<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-Description"></a>

### `Description` (struct)

The frame as data: deterministic, the same JSON on every host and backend for the same world.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick. |
| `surface` | `UiSurface \| null` | `null` | — | — | — | The play surface. |
| `pass` | `PassSize \| null` | `null` | — | — | — | The entity-id pass; null without a scene. |
| `camera` | `DescribedCamera \| null` | `null` | — | — | — | The camera; null without a scene. |
| `entities` | `readonly DescribedEntity[]` | `[]` | — | — | — | The entities the main camera shows, nearest first (each names the views that also show it). |
| `views` | `readonly DescribedView[]` | `[]` | — | — | — | The secondary cameras the frame draws, in its view order, each with what it shows. |
| `ui` | `readonly DescribedUi[]` | `[]` | — | — | — | The UI elements in draw order. |
| `prefabs` | `readonly DescribedPrefab[]` | `[]` | — | — | optional | The prefab instances in the world, by prefab id; absent in a world without one. |

```rust
/// The frame as data: deterministic, the same JSON on every host and backend for the same world.
pub struct Description {
    /// The tick.
    pub tick: u32,
    /// The play surface.
    pub surface: Option<UiSurface>,
    /// The entity-id pass; null without a scene.
    pub pass: Option<PassSize>,
    /// The camera; null without a scene.
    pub camera: Option<DescribedCamera>,
    /// The entities the main camera shows, nearest first (each names the views that also show it).
    pub entities: List<DescribedEntity>,
    /// The secondary cameras the frame draws, in its view order, each with what it shows.
    pub views: List<DescribedView>,
    /// The UI elements in draw order.
    pub ui: List<DescribedUi>,
    /// The prefab instances in the world, by prefab id; absent in a world without one.
    #[og::optional]
    pub prefabs: List<DescribedPrefab>,
}
```

<sub>Module `probe` line 1147</sub>
