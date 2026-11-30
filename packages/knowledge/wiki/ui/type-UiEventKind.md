<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiEventKind"></a>

### `UiEventKind` (enum)

Events dispatched by the retained UI to TSX handlers.

A string: one of the variants below. The zero value is `"press"`.

| Variant | Doc |
|---|---|
| `"press"` | Activation. |
| `"tap"` | Pointer tap. |
| `"pointerDown"` | Pointer down. |
| `"pointerMove"` | Pointer movement. |
| `"pointerUp"` | Pointer up. |
| `"wheel"` | Wheel movement. |
| `"focus"` | Focus gained. |
| `"blur"` | Focus lost. |
| `"key"` | A key, named in key. |
| `"change"` | A text change, in value. |
| `"action"` | A named input action, in key. |
| `"longPress"` | A pointer held still for 0.5 seconds. |
| `"hold"` | Hold progress in value, from zero to one. |
| `"dragStart"` | Picked up; key is data, value is its box. |
| `"dragMove"` | Carried; key is data, value is the target or empty. |
| `"dragEnd"` | Released; key is data, value is the target or empty on cancellation. |
| `"drop"` | Dropped; key is data, value is the target box. |
| `"pinch"` | Pinch; key is start/move/end, value is scale, x/y the midpoint. |
| `"rotate"` | Rotation; key is start/move/end, value is clockwise radians. |
| `"swipe"` | Swipe; key is direction, value is velocity in px/s. |
| `"contextMenu"` | Context menu; x/y its origin, value is key for keyboard requests. |
| `"scroll"` | Scroll offsets in x/y; viewport and content extents in value. |
| `"agent"` | Semantic agent action in key, argument in value. |
| `"layout"` | First layout and changed parent-relative border box, before transforms, in bounds. |

```rust
/// Events dispatched by the retained UI to TSX handlers.
pub enum UiEventKind {
    /// Activation.
    press,
    /// Pointer tap.
    tap,
    /// Pointer down.
    pointerDown,
    /// Pointer movement.
    pointerMove,
    /// Pointer up.
    pointerUp,
    /// Wheel movement.
    wheel,
    /// Focus gained.
    focus,
    /// Focus lost.
    blur,
    /// A key, named in key.
    key,
    /// A text change, in value.
    change,
    /// A named input action, in key.
    action,
    /// A pointer held still for 0.5 seconds.
    longPress,
    /// Hold progress in value, from zero to one.
    hold,
    /// Picked up; key is data, value is its box.
    dragStart,
    /// Carried; key is data, value is the target or empty.
    dragMove,
    /// Released; key is data, value is the target or empty on cancellation.
    dragEnd,
    /// Dropped; key is data, value is the target box.
    drop,
    /// Pinch; key is start/move/end, value is scale, x/y the midpoint.
    pinch,
    /// Rotation; key is start/move/end, value is clockwise radians.
    rotate,
    /// Swipe; key is direction, value is velocity in px/s.
    swipe,
    /// Context menu; x/y its origin, value is key for keyboard requests.
    contextMenu,
    /// Scroll offsets in x/y; viewport and content extents in value.
    scroll,
    /// Semantic agent action in key, argument in value.
    agent,
    /// First layout and changed parent-relative border box, before transforms, in bounds.
    layout,
}
```

<sub>Module `ui` line 922</sub>
