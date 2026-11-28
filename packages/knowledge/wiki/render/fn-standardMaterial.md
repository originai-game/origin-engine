<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-standardMaterial"></a>

### `og.render.standardMaterial`

Create a standard material.

Also known as: PBR material, MeshStandardMaterial, Unity Standard shader, Godot StandardMaterial3D

```ts
og.render.standardMaterial(world: World, desc?: StandardMaterialDesc): Result<Material>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the material. |
| `desc` | `StandardMaterialDesc` | yes | The parameters; omitted ones take three.js defaults. |

**Returns** `Result<Material>`.

Binding symbol `og_render_standard_material` · publish builds: kept

```rust
/// Create a standard material.
#[og::aliases(
    "PBR material, MeshStandardMaterial, Unity Standard shader, Godot StandardMaterial3D"
)]
pub fn standardMaterial(
    /// The world whose renderer owns the material.
    world: World,
    /// The parameters; omitted ones take three.js defaults.
    desc: StandardMaterialDesc,
) -> Result<Material> {
}
```

<sub>Module `render` line 3437</sub>
