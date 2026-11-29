<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-InjectedInput"></a>

### `InjectedInput` (union)

One input event in the game's own vocabulary, as the probe's input() and playtest scripts carry it.

Tagged by `kind`.

| Case | Payload | Doc |
|---|---|---|
| `kind: "key"` | [`KeyInput`](../input/type-KeyInput.md#type-KeyInput) | A key event. |
| `kind: "pointer"` | [`PointerInput`](../input/type-PointerInput.md#type-PointerInput) | A pointer event. |
| `kind: "wheel"` | [`WheelInput`](../input/type-WheelInput.md#type-WheelInput) | A wheel event. |
| `kind: "gamepad"` | [`GamepadInput`](../input/type-GamepadInput.md#type-GamepadInput) | A gamepad's state. |
| `kind: "text"` | [`TextEntry`](../input/type-TextEntry.md#type-TextEntry) | Typed or composed text. |
| `kind: "a11y"` | [`A11yRequest`](../input/type-A11yRequest.md#type-A11yRequest) | A screen reader's request on a UI control. |
| `kind: "pointerLock"` | [`PointerLockReport`](../input/type-PointerLockReport.md#type-PointerLockReport) | The host's word on the pointer lock (og.PointerLock.locked). |

```rust
/// One input event in the game's own vocabulary, as the probe's input() and playtest scripts carry it.
#[og::union(tag = "kind")]
pub enum InjectedInput {
    /// A key event.
    key(KeyInput),
    /// A pointer event.
    pointer(PointerInput),
    /// A wheel event.
    wheel(WheelInput),
    /// A gamepad's state.
    gamepad(GamepadInput),
    /// Typed or composed text.
    text(TextEntry),
    /// A screen reader's request on a UI control.
    a11y(A11yRequest),
    /// The host's word on the pointer lock (og.PointerLock.locked).
    pointerLock(PointerLockReport),
}
```

<sub>Module `input` line 1022</sub>
