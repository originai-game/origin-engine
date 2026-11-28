<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="fn-mouse"></a>

### `og.input.mouse`

How the host reads the mouse: raw input asked for, granted or refused by the browser.

```ts
og.input.mouse(world: World): MouseInfo
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `MouseInfo`.

Binding symbol `og_input_mouse` · publish builds: kept

```rust
/// How the host reads the mouse: raw input asked for, granted or refused by the browser.
pub fn mouse(
    /// The world.
    world: World,
) -> MouseInfo {
}
```

<sub>Module `input` line 726</sub>
