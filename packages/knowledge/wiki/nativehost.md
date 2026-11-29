<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `nativehost` module

Native host extras, outside the game bindings. All structured arguments and

results cross the JavaScript boundary as OGWire, including error values.

- **TypeScript**: functions are none at module level (its members live on the types below); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! Native host extras, outside the game bindings. All structured arguments and
//! results cross the JavaScript boundary as OGWire, including error values.
#![og::module(nativehost)]
  // declarations follow, each on its own page
```

<sub>Module `nativehost` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`NativeReplayHash`](nativehost/type-NativeReplayHash.md) | struct |  | Portable world hash and the table used when the caller requested discovery. |
| [`NativeReplayEntities`](nativehost/type-NativeReplayEntities.md) | struct |  | Entities present on only one side of a replay comparison. |
| [`NativeReplayDiff`](nativehost/type-NativeReplayDiff.md) | struct |  | Replay comparison. Record changes contain reflected game fields and values; |
| [`NativeRestartEntities`](nativehost/type-NativeRestartEntities.md) | struct |  | Entities that could not be paired across a restart. |
| [`NativeRestartDiff`](nativehost/type-NativeRestartDiff.md) | struct |  | Structural restart comparison; record and module details carry reflected values. |
| [`NativeJsxOutput`](nativehost/type-NativeJsxOutput.md) | struct |  | Compiled JavaScript and its external source-map document (JSON text). |
| [`NativeUiViewport`](nativehost/type-NativeUiViewport.md) | struct |  | UI-check viewport facts, in CSS pixels. |
| [`NativeUiElement`](nativehost/type-NativeUiElement.md) | struct |  | A laid-out UI element. |
| [`NativeUiA11yNode`](nativehost/type-NativeUiA11yNode.md) | struct |  | One accessible element and its rectangle. |
| [`NativeUiA11y`](nativehost/type-NativeUiA11y.md) | struct |  | The complete accessibility reading for a UI-check frame. |
| [`NativeUiStats`](nativehost/type-NativeUiStats.md) | struct |  | Layout work reported with the UI frame. |
| [`NativeUiOverlap`](nativehost/type-NativeUiOverlap.md) | struct |  | An overlap observed by the renderer. |
| [`NativeUiTextSource`](nativehost/type-NativeUiTextSource.md) | struct |  | The element that emitted a drawn text line. |
| [`NativeUiText`](nativehost/type-NativeUiText.md) | struct |  | A drawn text line, in CSS pixels and linear RGBA. |
| [`NativeUiFill`](nativehost/type-NativeUiFill.md) | struct |  | A drawn solid or image fill, in CSS pixels and linear RGBA. |
| [`NativeUiMotion`](nativehost/type-NativeUiMotion.md) | struct |  | An element's visual-state groups, each a [group, state] pair. |
| [`NativeUiFrame`](nativehost/type-NativeUiFrame.md) | struct |  | The native checker's current reading. |
| [`NativeWindowAudio`](nativehost/type-NativeWindowAudio.md) | struct |  | What the native window's output device has played; null without a device. |
| [`NativeProviderCall`](nativehost/type-NativeProviderCall.md) | struct |  | A store library's private method and its provider-defined payload. |
| [`NativeRenderFrame`](nativehost/type-NativeRenderFrame.md) | struct |  | The last frame drawn by the native renderer, including its actual size. |
