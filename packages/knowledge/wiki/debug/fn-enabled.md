<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`debug`](../debug.md) · [index](../index.md)

<a id="fn-enabled"></a>

### `og.debug.enabled`

Whether debug draws and views show.

```ts
og.debug.enabled(world: World): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world asked. |

**Returns** `boolean`.

Binding symbol `og_debug_enabled` · publish builds: dropped

```rust
/// Whether debug draws and views show.
pub fn enabled(
    /// The world asked.
    world: World,
) -> bool {
}
```

<sub>Module `debug` line 133</sub>
