<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`debug`](../debug.md) · [index](../index.md)

<a id="fn-clear"></a>

### `og.debug.clear`

Remove every debug draw that is still showing.

```ts
og.debug.clear(world: World): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world drawn in. |

**Returns** `void`.

Binding symbol `og_debug_clear` · publish builds: dropped

```rust
/// Remove every debug draw that is still showing.
pub fn clear(
    /// The world drawn in.
    world: World,
) {
}
```

<sub>Module `debug` line 100</sub>
