<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiOp"></a>

### `UiOp` (union)

An ordered mutation of the retained tree. A refusal stops application after the preceding mutations.

Tagged by `op`.

| Case | Payload | Doc |
|---|---|---|
| `op: "create"` | [`UiCreateOp`](../ui/type-UiCreateOp.md#type-UiCreateOp) | Create a host element. |
| `op: "createText"` | [`UiTextOp`](../ui/type-UiTextOp.md#type-UiTextOp) | Create a text leaf. |
| `op: "setText"` | [`UiTextOp`](../ui/type-UiTextOp.md#type-UiTextOp) | Set a text leaf. |
| `op: "setClass"` | [`UiTextOp`](../ui/type-UiTextOp.md#type-UiTextOp) | Set utility classes. |
| `op: "setStyle"` | [`UiTextOp`](../ui/type-UiTextOp.md#type-UiTextOp) | Set inline style. |
| `op: "setProp"` | [`UiPropOp`](../ui/type-UiPropOp.md#type-UiPropOp) | Set a property. |
| `op: "setMaterial"` | [`UiMaterialOp`](../ui/type-UiMaterialOp.md#type-UiMaterialOp) | Set a custom material without a nested value encoding. |
| `op: "control"` | [`UiControlOp`](../ui/type-UiControlOp.md#type-UiControlOp) | Hold, move or release a touch control's semantic input source. |
| `op: "listen"` | [`UiListenOp`](../ui/type-UiListenOp.md#type-UiListenOp) | Change an event subscription. |
| `op: "insert"` | [`UiInsertOp`](../ui/type-UiInsertOp.md#type-UiInsertOp) | Attach a child. |
| `op: "remove"` | [`UiRemoveOp`](../ui/type-UiRemoveOp.md#type-UiRemoveOp) | Detach a child. |
| `op: "release"` | [`UiNodeOp`](../ui/type-UiNodeOp.md#type-UiNodeOp) | Free a node. |
| `op: "placeholder"` | [`UiNodeOp`](../ui/type-UiNodeOp.md#type-UiNodeOp) | Create a zero-size anchor. |
| `op: "strings"` | [`UiStringsOp`](../ui/type-UiStringsOp.md#type-UiStringsOp) | Register component strings. |

```rust
/// An ordered mutation of the retained tree. A refusal stops application after the preceding mutations.
#[og::union(tag = "op")]
pub enum UiOp {
    /// Create a host element.
    create(UiCreateOp),
    /// Create a text leaf.
    createText(UiTextOp),
    /// Set a text leaf.
    setText(UiTextOp),
    /// Set utility classes.
    setClass(UiTextOp),
    /// Set inline style.
    setStyle(UiTextOp),
    /// Set a property.
    setProp(UiPropOp),
    /// Set a custom material without a nested value encoding.
    setMaterial(UiMaterialOp),
    /// Hold, move or release a touch control's semantic input source.
    control(UiControlOp),
    /// Change an event subscription.
    listen(UiListenOp),
    /// Attach a child.
    insert(UiInsertOp),
    /// Detach a child.
    remove(UiRemoveOp),
    /// Free a node.
    release(UiNodeOp),
    /// Create a zero-size anchor.
    placeholder(UiNodeOp),
    /// Register component strings.
    strings(UiStringsOp),
}
```

<sub>Module `ui` line 1058</sub>
