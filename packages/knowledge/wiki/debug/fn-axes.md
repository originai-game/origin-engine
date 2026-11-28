<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`debug`](../debug.md) · [index](../index.md)

<a id="fn-axes"></a>

### `og.debug.axes`

A frame's three axes, as three.js AxesHelper: +x red, +y green, +z blue (desc.color is not read).

```ts
og.debug.axes(world: World, position: Vector3, size: number, desc?: DebugDrawDesc): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world drawn in. |
| `position` | `Vector3` | no | The frame's origin. |
| `size` | `number` | no | Each axis's length. |
| `desc` | `DebugDrawDesc` | yes | Width, duration and the frame's rotation. |

**Returns** `void`.

Binding symbol `og_debug_axes` · publish builds: dropped

```rust
/// A frame's three axes, as three.js AxesHelper: +x red, +y green, +z blue (desc.color is not read).
pub fn axes(
    /// The world drawn in.
    world: World,
    /// The frame's origin.
    position: Vector3,
    /// Each axis's length.
    size: f32,
    /// Width, duration and the frame's rotation.
    desc: DebugDrawDesc,
) {
}
```

<sub>Module `debug` line 74</sub>
