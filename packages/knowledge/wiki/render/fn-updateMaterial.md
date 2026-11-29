<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-updateMaterial"></a>

### `og.render.updateMaterial`

Change some parameters of a standard material.

```ts
og.render.updateMaterial(world: World, material: Material, desc?: StandardMaterialDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the material. |
| `material` | `Material` | no | The material. |
| `desc` | `StandardMaterialDesc` | yes | The parameters to change; omitted ones keep their values. |

**Returns** `Result<void>`: Refused for a dead material.

Binding symbol `og_render_update_material` · publish builds: kept

```rust
/// Change some parameters of a standard material.
#[og::returns("Refused for a dead material.")]
pub fn updateMaterial(
    /// The world whose renderer owns the material.
    world: World,
    /// The material.
    material: Material,
    /// The parameters to change; omitted ones keep their values.
    desc: StandardMaterialDesc,
) -> Result<Void> {
}
```

<sub>Module `render` line 3458</sub>
