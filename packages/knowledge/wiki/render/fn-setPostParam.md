<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-setPostParam"></a>

### `og.render.setPostParam`

Set a parameter of a custom post pass, by the name its asset declares: a number for float, two to four for vec2, vec3, vec4 and color. Every frame it runs in reads it.

```ts
og.render.setPostParam(world: World, post: Post, name: string, value: readonly number[]): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the pass. |
| `post` | `Post` | no | The pass, from og.load.post. |
| `name` | `string` | no | The parameter's name. |
| `value` | `readonly number[]` | no | Its value; missing components are 0. |

**Returns** `Result<void>`: Refused for a pass not loaded in this world or a parameter it does not declare.

Binding symbol `og_render_set_post_param` · publish builds: kept

```rust
/// Set a parameter of a custom post pass, by the name its asset declares: a number for float, two to four for vec2, vec3, vec4 and color. Every frame it runs in reads it.
#[og::returns("Refused for a pass not loaded in this world or a parameter it does not declare.")]
pub fn setPostParam(
    /// The world whose renderer owns the pass.
    world: World,
    /// The pass, from og.load.post.
    post: Post,
    /// The parameter's name.
    name: String,
    /// Its value; missing components are 0.
    value: List<f32>,
) -> Result<Void> {
}
```

<sub>Module `render` line 4871</sub>
