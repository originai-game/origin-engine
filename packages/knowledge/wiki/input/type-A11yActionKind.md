<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-A11yActionKind"></a>

### `A11yActionKind` (enum)

What an assistive technology asks of a UI control.

A string: one of the variants below. The zero value is `"focus"`.

| Variant | Doc |
|---|---|
| `"focus"` | Move the UI's focus to it (with the focus ring). |
| `"activate"` | Activate it and focus it. With hold-to-confirm, start its timed hold; release or moving focus away cancels before completion. A text control only takes focus. |
| `"increment"` | Step an adjustable control (a slider, a stepper) up. |
| `"decrement"` | Step an adjustable control down. |
| `"agent"` | Call one of the agent actions the control's primitive publishes (`name`, from definePrimitive's `agent.actions`) with `value`, as a person using it would; `set` on a text field replaces its text. The probe's semantic actions (uiAct) send it; the page never does. |
| `"release"` | Cancel a timed hold started by assistive activation; never releases a physical pointer or confirm key. |

```rust
/// What an assistive technology asks of a UI control.
pub enum A11yActionKind {
    /// Move the UI's focus to it (with the focus ring).
    focus,
    /// Activate it and focus it. With hold-to-confirm, start its timed hold; release or moving focus away cancels before completion. A text control only takes focus.
    activate,
    /// Step an adjustable control (a slider, a stepper) up.
    increment,
    /// Step an adjustable control down.
    decrement,
    /// Call one of the agent actions the control's primitive publishes (`name`, from definePrimitive's `agent.actions`) with `value`, as a person using it would; `set` on a text field replaces its text. The probe's semantic actions (uiAct) send it; the page never does.
    agent,
    /// Cancel a timed hold started by assistive activation; never releases a physical pointer or confirm key.
    release,
}
```

<sub>Module `input` line 992</sub>
