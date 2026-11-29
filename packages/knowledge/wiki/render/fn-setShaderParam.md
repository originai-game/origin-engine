<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-setShaderParam"></a>

### `og.render.setShaderParam`

Set a parameter of a shader material, by the name its shader declares: a list with one number for float, two to four for vec2, vec3, vec4 and color.

```ts
og.render.setShaderParam(world: World, material: Material, name: string, value: readonly number[]): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the material. |
| `material` | `Material` | no | A material made by og.render.shaderMaterial or given a shader by og.render.setMaterialShader. |
| `name` | `string` | no | The parameter's name. |
| `value` | `readonly number[]` | no | Its value; missing components are 0. |

**Returns** `Result<void>`: Refused for a material without a shader or a parameter its shader does not declare.

Binding symbol `og_render_set_shader_param` · publish builds: kept

```rust
/// Set a parameter of a shader material, by the name its shader declares: a list with one number for float, two to four for vec2, vec3, vec4 and color.
#[og::returns(
    "Refused for a material without a shader or a parameter its shader does not declare."
)]
pub fn setShaderParam(
    /// The world whose renderer owns the material.
    world: World,
    /// A material made by og.render.shaderMaterial or given a shader by og.render.setMaterialShader.
    material: Material,
    /// The parameter's name.
    name: String,
    /// Its value; missing components are 0.
    value: List<f32>,
) -> Result<Void> {
}
```

<sub>Module `render` line 3502</sub>
