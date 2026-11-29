<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DescribedEntity"></a>

### `DescribedEntity` (struct)

One entity the frame shows, from the entity-id pass (a CPU rasterisation of the frame's meshes, skinned meshes and world sprites at a quarter of its pixels).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Its probe id. |
| `name` | `string \| null` | `null` | — | — | — | Its name. |
| `order` | `number` | `0` | — | — | — | Its depth order: 0 is the nearest. |
| `archetype` | `readonly string[]` | `[]` | — | — | — | Its components, by name. |
| `labels` | `readonly string[]` | `[]` | — | — | — | What draws it: `model` with its asset path, `mesh`, `terrain`, `terrainStamp`, `grass`, `skinned`, `sprite`. A `grass` field is seen as the ground it grows on lifted half its tallest blade, not per blade. |
| `box` | `ScreenBox` | `{ x: 0, y: 0, width: 0, height: 0 }` | — | — | — | The box of its visible pixels. |
| `drawn` | `ScreenBox` | `{ x: 0, y: 0, width: 0, height: 0 }` | — | — | — | The box of what it covers with nothing in front of it. |
| `point` | `ScreenPoint` | `{ x: 0, y: 0 }` | — | — | — | A visible point nearest the box's centre: pick answers this entity there. |
| `depth` | `number` | `0` | — | `m` | — | From the camera to its nearest visible point, along the view. |
| `coverage` | `number` | `0` | — | `ratio` | — | Its visible share of the surface. |
| `occlusion` | `number` | `0` | — | `ratio` | — | The share of what it covers alone that something else hides: another object in front, or a UI element drawn opaque over it (DescribedUi.opaque); on a secondary camera's image, objects only. |
| `joints` | `readonly DescribedJoint[]` | `[]` | — | — | optional | For an entity with og.Skeleton, its skin's joints as this tick poses them, in skin order (describe's `joints` param picks all, the humanoid ones or none); absent for other entities and on a secondary camera's image. |
| `views` | `readonly string[]` | `[]` | — | — | — | The probe ids of the og.CameraView and og.Mirror entities whose image also shows it, from their own id passes on their own layers; empty when only the main camera does (under DescribedView.entities it is empty). |

```rust
/// One entity the frame shows, from the entity-id pass (a CPU rasterisation of the frame's meshes, skinned meshes and world sprites at a quarter of its pixels).
pub struct DescribedEntity {
    /// Its probe id.
    pub id: String,
    /// Its name.
    pub name: Option<String>,
    /// Its depth order: 0 is the nearest.
    pub order: u32,
    /// Its components, by name.
    pub archetype: List<String>,
    /// What draws it: `model` with its asset path, `mesh`, `terrain`, `terrainStamp`, `grass`, `skinned`, `sprite`. A `grass` field is seen as the ground it grows on lifted half its tallest blade, not per blade.
    pub labels: List<String>,
    /// The box of its visible pixels.
    pub r#box: ScreenBox,
    /// The box of what it covers with nothing in front of it.
    pub drawn: ScreenBox,
    /// A visible point nearest the box's centre: pick answers this entity there.
    pub point: ScreenPoint,
    /// From the camera to its nearest visible point, along the view.
    #[og::unit(m)]
    pub depth: f32,
    /// Its visible share of the surface.
    #[og::unit(ratio)]
    pub coverage: f32,
    /// The share of what it covers alone that something else hides: another object in front, or a UI element drawn opaque over it (DescribedUi.opaque); on a secondary camera's image, objects only.
    #[og::unit(ratio)]
    pub occlusion: f32,
    /// For an entity with og.Skeleton, its skin's joints as this tick poses them, in skin order (describe's `joints` param picks all, the humanoid ones or none); absent for other entities and on a secondary camera's image.
    #[og::optional]
    pub joints: List<DescribedJoint>,
    /// The probe ids of the og.CameraView and og.Mirror entities whose image also shows it, from their own id passes on their own layers; empty when only the main camera does (under DescribedView.entities it is empty).
    pub views: List<String>,
}
```

<sub>Module `probe` line 1036</sub>
