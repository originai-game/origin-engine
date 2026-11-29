<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiActDesc"></a>

### `UiActDesc` (desc struct)

One semantic UI action (uiAct, the run op ui_act, the command channel's `ui:` step).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `string` | `""` | — | — | — | The node: `role/name` (`button/Resume`; exact ignoring case, else the one name containing it), `role` alone, `/name` (any role), `#id` (a primitive root's id) or `@ref` (as ui lists it); a part after ` > ` is inside the one before (`dialog/Settings > slider/Music`). |
| `action` | `UiVerb` | `"focus"` | — | — | — | What to do. |
| `value` | `string` | `""` | — | — | — | set's value, type's text, select's option, scroll's direction, act's argument. |
| `name` | `string` | `""` | — | — | — | act's agent action. |
| `to` | `string` | `""` | — | — | — | drag's drop target, a selector. |

```rust
/// One semantic UI action (uiAct, the run op ui_act, the command channel's `ui:` step).
#[og::desc]
pub struct UiActDesc {
    /// The node: `role/name` (`button/Resume`; exact ignoring case, else the one name containing it), `role` alone, `/name` (any role), `#id` (a primitive root's id) or `@ref` (as ui lists it); a part after ` > ` is inside the one before (`dialog/Settings > slider/Music`).
    pub target: String,
    /// What to do.
    pub action: UiVerb,
    /// set's value, type's text, select's option, scroll's direction, act's argument.
    pub value: String,
    /// act's agent action.
    pub name: String,
    /// drag's drop target, a selector.
    pub to: String,
}
```

<sub>Module `probe` line 246</sub>
