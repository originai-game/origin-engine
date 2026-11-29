<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-look"></a>

### `og.load.look`

Load a cooked file.look TypeScript declaration by canonical content ID. Its name, extends (preset slugs or typed look refs), antialias and reflected resource patches bind a frame's art direction as data; it names no UI (that is og-project.json's `ui`). The cook validates every field and flattens extends into a native binary payload. The textures, LUTs, palettes and environment map it names are loaded with it. Loaded once per ID.

```ts
og.load.look(world: World, path: string): Result<Look>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns it. |
| `path` | `string` | no | The canonical content id, such as `base/looks/main`. |

**Returns** `Result<Look>`: Refused for a content ID not declared in the bundle or an asset it names that cannot load.

Binding symbol `og_load_look` · publish builds: kept

```rust
/// Load a cooked file.look TypeScript declaration by canonical content ID. Its name, extends (preset slugs or typed look refs), antialias and reflected resource patches bind a frame's art direction as data; it names no UI (that is og-project.json's `ui`). The cook validates every field and flattens extends into a native binary payload. The textures, LUTs, palettes and environment map it names are loaded with it. Loaded once per ID.
#[og::returns(
    "Refused for a content ID not declared in the bundle or an asset it names that cannot load."
)]
pub fn look(
    /// The world whose renderer owns it.
    world: World,
    /// The canonical content id, such as `base/looks/main`.
    path: String,
) -> Result<Look> {
}
```

<sub>Module `load` line 569</sub>
