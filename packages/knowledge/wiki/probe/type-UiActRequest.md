<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiActRequest"></a>

### `UiActRequest` (struct)

One semantic UI action (uiAct, the run op ui_act, the command channel's `ui:` step). `target` is required; the rest may be left out.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `string` | `""` | — | — | — | The node: `role/name` (`button/Resume`; exact ignoring case, else the one name containing it), `role` alone, `/name` (any role), `#id` (a primitive root's id) or `@ref` (as ui lists it); a part after ` > ` is inside the one before (`dialog/Settings > slider/Music`). |
| `action` | `UiVerb` | `"focus"` | — | — | optional | What to do; `focus` when left out. |
| `value` | `string` | `""` | — | — | optional | set's value, type's text, select's option, scroll's direction, act's argument. |
| `name` | `string` | `""` | — | — | optional | act's agent action. |
| `to` | `string` | `""` | — | — | optional | drag's drop target, a selector. |

```rust
/// One semantic UI action (uiAct, the run op ui_act, the command channel's `ui:` step). `target` is required; the rest may be left out.
pub struct UiActRequest {
    /// The node: `role/name` (`button/Resume`; exact ignoring case, else the one name containing it), `role` alone, `/name` (any role), `#id` (a primitive root's id) or `@ref` (as ui lists it); a part after ` > ` is inside the one before (`dialog/Settings > slider/Music`).
    pub target: String,
    /// What to do; `focus` when left out.
    #[og::optional]
    #[og::default(focus)]
    pub action: UiVerb,
    /// set's value, type's text, select's option, scroll's direction, act's argument.
    #[og::optional]
    pub value: String,
    /// act's agent action.
    #[og::optional]
    pub name: String,
    /// drag's drop target, a selector.
    #[og::optional]
    pub to: String,
}
```

<sub>Module `probe` line 246</sub>
