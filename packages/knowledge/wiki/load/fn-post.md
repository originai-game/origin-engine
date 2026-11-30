<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-post"></a>

### `og.load.post`

A custom post pass for PostEffects.custom, from a cooked TS file.post declaration: code (inline WGSL or input.text of a module-relative source) defining fn post(f: PostInput, p: Params) -> vec4<f32>, and up to eight params with name, kind (float|vec2|vec3|vec4|color), and optional default. The function reads previous(uv), scene_color(uv), depth(uv), normal(uv) and f.uv, f.pixel, f.size, f.time, and returns linear HDR colour. The cook compiles it for every back end. Loaded once per path.

```ts
og.load.post(world: World, path: string): Result<Post>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns it. |
| `path` | `string` | no | The canonical asset id, such as `base/post/crt`. |

**Returns** `Result<Post>`: Refused for a path not in the bundle or not a post pass.

Binding symbol `og_load_post` · publish builds: kept

```rust
/// A custom post pass for PostEffects.custom, from a cooked TS file.post declaration: code (inline WGSL or input.text of a module-relative source) defining fn post(f: PostInput, p: Params) -> vec4<f32>, and up to eight params with name, kind (float|vec2|vec3|vec4|color), and optional default. The function reads previous(uv), scene_color(uv), depth(uv), normal(uv) and f.uv, f.pixel, f.size, f.time, and returns linear HDR colour. The cook compiles it for every back end. Loaded once per path.
#[og::returns("Refused for a path not in the bundle or not a post pass.")]
pub fn post(
    /// The world whose renderer owns it.
    world: World,
    /// The canonical asset id, such as `base/post/crt`.
    path: String,
) -> Result<Post> {
}
```

<sub>Module `load` line 511</sub>
