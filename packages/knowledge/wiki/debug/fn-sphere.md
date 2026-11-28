<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`debug`](../debug.md) · [index](../index.md)

<a id="fn-sphere"></a>

### `og.debug.sphere`

A sphere as its three great circles.

```ts
og.debug.sphere(world: World, center: Vector3, radius: number, desc?: DebugDrawDesc): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world drawn in. |
| `center` | `Vector3` | no | Its centre. |
| `radius` | `number` | no | Its radius. |
| `desc` | `DebugDrawDesc` | yes | Colour, width, duration, rotation. |

**Returns** `void`.

Binding symbol `og_debug_sphere` · publish builds: dropped

```rust
/// A sphere as its three great circles.
pub fn sphere(
    /// The world drawn in.
    world: World,
    /// Its centre.
    center: Vector3,
    /// Its radius.
    radius: f32,
    /// Colour, width, duration, rotation.
    desc: DebugDrawDesc,
) {
}
```

<sub>Module `debug` line 48</sub>
