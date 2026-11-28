<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`debug`](../debug.md) · [index](../index.md)

<a id="fn-box"></a>

### `og.debug.box`

A box's twelve edges, as three.js Box3Helper (turned by desc.rotation).

```ts
og.debug.box(world: World, center: Vector3, size: Vector3, desc?: DebugDrawDesc): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world drawn in. |
| `center` | `Vector3` | no | Its centre. |
| `size` | `Vector3` | no | Its extent along each axis. |
| `desc` | `DebugDrawDesc` | yes | Colour, width, duration, rotation. |

**Returns** `void`.

Binding symbol `og_debug_box` · publish builds: dropped

```rust
/// A box's twelve edges, as three.js Box3Helper (turned by desc.rotation).
pub fn r#box(
    /// The world drawn in.
    world: World,
    /// Its centre.
    center: Vector3,
    /// Its extent along each axis.
    size: Vector3,
    /// Colour, width, duration, rotation.
    desc: DebugDrawDesc,
) {
}
```

<sub>Module `debug` line 35</sub>
