<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`path`](../path.md) · [index](../index.md)

<a id="fn-length"></a>

### `og.path.length`

Its length along the curve.

```ts
og.path.length(world: World, path: Path): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `path` | `Path` | no | The path. |

**Returns** `Result<number>`: Metres; refused for a dead path.

Binding symbol `og_path_length` · publish builds: kept

```rust
/// Its length along the curve.
#[og::returns("Metres; refused for a dead path.")]
pub fn length(
    /// The world.
    world: World,
    /// The path.
    path: Path,
) -> Result<f32> {
}
```

<sub>Module `path` line 130</sub>
