<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiVerb"></a>

### `UiVerb` (enum)

What uiAct may do to a node: each is injected input a screen reader's request, typed text or the wheel is made of, applied at the start of the next frame.

A string: one of the variants below. The zero value is `"focus"`.

| Variant | Doc |
|---|---|
| `"focus"` | Move the focus to it, with the ring. |
| `"activate"` | Activate it and focus it. With hold-to-confirm, start its timer; release or moving focus away cancels before completion. Read duration and progress from the node's hold state. |
| `"release"` | Cancel a hold started by semantic activation. Does not release a physical pointer or confirm key. |
| `"increment"` | Step an adjustable control (a slider, a stepper) up. |
| `"decrement"` | Step it down. |
| `"set"` | Give it `value`: its primitive's `set` agent action, else a text field's whole text. |
| `"type"` | Focus a text field and type `value` at its caret. |
| `"select"` | Activate the option inside it whose name is `value` (option, tab, radio, menu item, tree item, grid cell), else call its primitive's `select` agent action (a closed select's items). |
| `"expand"` | Expand it: its primitive's `expand` agent action, else activate it when it is collapsed; nothing when it is expanded already. |
| `"collapse"` | Collapse it, as expand. |
| `"scroll"` | Scroll it a page `up`, `down` (the default), `left` or `right` with the wheel at its centre. |
| `"drag"` | Pick a draggable node up and put it down on the drop target `to` names, as confirm carries it. |
| `"act"` | Call the agent action `name` its primitive publishes (definePrimitive's `agent.actions`) with `value`. |

```rust
/// What uiAct may do to a node: each is injected input a screen reader's request, typed text or the wheel is made of, applied at the start of the next frame.
pub enum UiVerb {
    /// Move the focus to it, with the ring.
    focus,
    /// Activate it and focus it. With hold-to-confirm, start its timer; release or moving focus away cancels before completion. Read duration and progress from the node's hold state.
    activate,
    /// Cancel a hold started by semantic activation. Does not release a physical pointer or confirm key.
    release,
    /// Step an adjustable control (a slider, a stepper) up.
    increment,
    /// Step it down.
    decrement,
    /// Give it `value`: its primitive's `set` agent action, else a text field's whole text.
    set,
    /// Focus a text field and type `value` at its caret.
    r#type,
    /// Activate the option inside it whose name is `value` (option, tab, radio, menu item, tree item, grid cell), else call its primitive's `select` agent action (a closed select's items).
    select,
    /// Expand it: its primitive's `expand` agent action, else activate it when it is collapsed; nothing when it is expanded already.
    expand,
    /// Collapse it, as expand.
    collapse,
    /// Scroll it a page `up`, `down` (the default), `left` or `right` with the wheel at its centre.
    scroll,
    /// Pick a draggable node up and put it down on the drop target `to` names, as confirm carries it.
    drag,
    /// Call the agent action `name` its primitive publishes (definePrimitive's `agent.actions`) with `value`.
    act,
}
```

<sub>Module `probe` line 218</sub>
