<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`path`](../path.md) · [index](../index.md)

<a id="fn-nearest"></a>

### `og.path.nearest`

The point of the path nearest a point, with its parameter: snapping to a track, projecting a pointer onto a rail.

```ts
og.path.nearest(world: World, path: Path, point: Vector3): Result<PathNearest>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `path` | `Path` | no | The path. |
| `point` | `Vector3` | no | The point. |

**Returns** `Result<PathNearest>`: Refused for a dead path.

Binding symbol `og_path_nearest` · publish builds: kept

```rust
/// The point of the path nearest a point, with its parameter: snapping to a track, projecting a pointer onto a rail.
#[og::returns("Refused for a dead path.")]
pub fn nearest(
    /// The world.
    world: World,
    /// The path.
    path: Path,
    /// The point.
    point: Vector3,
) -> Result<PathNearest> {
}
```

<sub>Module `path` line 140</sub>
