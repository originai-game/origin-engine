<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="fn-nodeRect"></a>

### `og.ui.nodeRect`

A retained TSX node's last painted box, in the UI units of UiEvent pointer coordinates. Null before layout, while hidden, or after removal. Reads presentation only; it never forces layout or flushes queued ops.

```ts
og.ui.nodeRect(world: World, node: number): UiRect | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world the node belongs to. |
| `node` | `number` | no | The id supplied by the element's ref. |

**Returns** `UiRect | null`.

Binding symbol `og_ui_node_rect` · publish builds: kept

```rust
/// A retained TSX node's last painted box, in the UI units of UiEvent pointer coordinates. Null before layout, while hidden, or after removal. Reads presentation only; it never forces layout or flushes queued ops.
pub fn nodeRect(
    /// The world the node belongs to.
    world: World,
    /// The id supplied by the element's ref.
    node: u32,
) -> Option<UiRect> {
}
```

<sub>Module `ui` line 383</sub>
