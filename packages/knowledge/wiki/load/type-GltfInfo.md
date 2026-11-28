<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-GltfInfo"></a>

### `GltfInfo` (struct)

What a loaded glTF holds.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `scenes` | `number` | `0` | — | — | — | How many scenes it has. |
| `geometries` | `readonly Geometry[]` | `[]` | — | — | — | Mesh-local geometries, without node placement. Use parts to read each placement in model space. |
| `parts` | `readonly GltfPart[]` | `[]` | — | — | — | Placed primitives in the default scene, in draw order. |
| `materials` | `readonly Material[]` | `[]` | — | — | — | Its materials, in glTF order, then the default material. |
| `variants` | `readonly string[]` | `[]` | — | — | — | Its material variants' names (KHR_materials_variants), in glTF order: og.Model.variant draws an instance with one, by its index here. Empty for a model without variants. |
| `lights` | `number` | `0` | — | — | — | How many punctual lights (KHR_lights_punctual) its default scene has: world.instantiate and a scene's `model` line spawn each as a child entity of the model's, with an og.PointLight, og.SpotLight or og.DirectionalLight at its node's place, converted from glTF's units. |
| `shape` | `ModelShape \| null` | `null` | — | — | — | Its shape facts from the cook; null for an uncooked load (og.load.gltfData) or a model without triangles. |
| `animations` | `readonly string[]` | `[]` | — | — | — | Its clip names, in glTF order, from the model's `#anim` blob (empty for a model without clips): a skinned glTF's animations, an animated `.vox`'s `frames` or `voxClip` names. og.load.animation answers the same clips with their ClipAsset handles and durations, and og.anim.clip finds one by name. |

```rust
/// What a loaded glTF holds.
pub struct GltfInfo {
    /// How many scenes it has.
    pub scenes: u32,
    /// Mesh-local geometries, without node placement. Use parts to read each placement in model space.
    pub geometries: List<Geometry>,
    /// Placed primitives in the default scene, in draw order.
    pub parts: List<GltfPart>,
    /// Its materials, in glTF order, then the default material.
    pub materials: List<Material>,
    /// Its material variants' names (KHR_materials_variants), in glTF order: og.Model.variant draws an instance with one, by its index here. Empty for a model without variants.
    pub variants: List<String>,
    /// How many punctual lights (KHR_lights_punctual) its default scene has: world.instantiate and a scene's `model` line spawn each as a child entity of the model's, with an og.PointLight, og.SpotLight or og.DirectionalLight at its node's place, converted from glTF's units.
    pub lights: u32,
    /// Its shape facts from the cook; null for an uncooked load (og.load.gltfData) or a model without triangles.
    pub shape: Option<ModelShape>,
    /// Its clip names, in glTF order, from the model's `#anim` blob (empty for a model without clips): a skinned glTF's animations, an animated `.vox`'s `frames` or `voxClip` names. og.load.animation answers the same clips with their ClipAsset handles and durations, and og.anim.clip finds one by name.
    pub animations: List<String>,
}
```

<sub>Module `load` line 121</sub>
