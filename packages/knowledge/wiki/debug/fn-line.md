<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`debug`](../debug.md) · [index](../index.md)

<a id="fn-line"></a>

### `og.debug.line`

A line from one point to another.

```ts
og.debug.line(world: World, from: Vector3, to: Vector3, desc?: DebugDrawDesc): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world drawn in. |
| `from` | `Vector3` | no | Where it starts. |
| `to` | `Vector3` | no | Where it ends. |
| `desc` | `DebugDrawDesc` | yes | Colour, width, duration. |

**Returns** `void`.

Binding symbol `og_debug_line` · publish builds: dropped

```rust
/// A line from one point to another.
pub fn line(
    /// The world drawn in.
    world: World,
    /// Where it starts.
    from: Vector3,
    /// Where it ends.
    to: Vector3,
    /// Colour, width, duration.
    desc: DebugDrawDesc,
) {
}
```

<sub>Module `debug` line 22</sub>
