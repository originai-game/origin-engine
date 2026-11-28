<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`debug`](../debug.md) · [index](../index.md)

<a id="fn-view"></a>

### `og.debug.view`

The debug view shown.

```ts
og.debug.view(world: World): DebugView
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world asked. |

**Returns** `DebugView`.

Binding symbol `og_debug_view` · publish builds: dropped

```rust
/// The debug view shown.
#[og::custom]
pub fn view(
    /// The world asked.
    world: World,
) -> DebugView {
}
```

<sub>Module `debug` line 116</sub>
