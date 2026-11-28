<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`path`](../path.md) · [index](../index.md)

<a id="fn-find"></a>

### `og.path.find`

A path a loaded scene declares (`path "<name>" { ... }`), by name.

```ts
og.path.find(world: World, name: string): Result<Path>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `name` | `string` | no | The path's name in its scene. |

**Returns** `Result<Path>`: Refused for a name no spawned scene declares; the reason lists the names.

Binding symbol `og_path_find` · publish builds: kept

```rust
/// A path a loaded scene declares (`path "<name>" { ... }`), by name.
#[og::returns("Refused for a name no spawned scene declares; the reason lists the names.")]
pub fn find(
    /// The world.
    world: World,
    /// The path's name in its scene.
    name: String,
) -> Result<Path> {
}
```

<sub>Module `path` line 108</sub>
