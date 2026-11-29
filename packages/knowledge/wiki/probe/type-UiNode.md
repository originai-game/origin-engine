<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiNode"></a>

### `UiNode` (struct)

One node of the UI's accessibility tree, as ui lists it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ref` | `string` | `""` | — | — | — | Its id in the accessibility tree, as `@ref` selects it and an a11y request names it; stable while the node lives. |
| `parent` | `string` | `""` | — | — | — | Its parent's ref; empty at the top. |
| `id` | `string` | `""` | — | — | optional | The `id` its primitive's root was given, as `#id` selects it. |
| `role` | `string` | `""` | — | — | — | Its ARIA role (`button`, `slider`, `option`, `text`, `group`). |
| `name` | `string` | `""` | — | — | — | Its accessible name: its label, else the text inside it. |
| `value` | `string` | `""` | — | — | — | Its value as text (a field's text, a select's choice); empty for none. |
| `states` | `readonly string[]` | `[]` | — | — | — | `disabled`, `checked`, `mixed`, `pressed`, `selected`, `expanded`, `collapsed`, `busy`, `invalid`, `modal`, `current`, `focusable` and `focused`. |
| `actions` | `readonly string[]` | `[]` | — | — | — | The UiVerb names uiAct takes on it. |
| `agent` | `readonly string[]` | `[]` | — | — | optional | The agent actions its primitive publishes, which act calls. |
| `dropTarget` | `boolean` | `false` | — | — | optional | A carried node may be put down on it (drag's `to`). |
| `min` | `number` | `0` | — | — | optional | A range's least value. |
| `max` | `number` | `0` | — | — | optional | A range's greatest value. |
| `now` | `number` | `0` | — | — | optional | A range's value now. |
| `hold` | `UiHoldState` | `{ duration: 0, progress: 0, active: false }` | — | — | optional | Present on hold-to-confirm controls. Activate starts the real timer; release cancels an assistive hold. Completion fires once and releases an assistive hold automatically. |
| `rect` | `UiRect` | `{ x: 0, y: 0, width: 0, height: 0 }` | — | — | — | Its box on the play surface: for a person reading along, never needed to act. |
| `path` | `string` | `""` | — | — | optional | Its element's path, as dump_ui and touch_move_to name it. |

```rust
/// One node of the UI's accessibility tree, as ui lists it.
pub struct UiNode {
    /// Its id in the accessibility tree, as `@ref` selects it and an a11y request names it; stable while the node lives.
    pub r#ref: String,
    /// Its parent's ref; empty at the top.
    pub parent: String,
    /// The `id` its primitive's root was given, as `#id` selects it.
    #[og::optional]
    pub id: String,
    /// Its ARIA role (`button`, `slider`, `option`, `text`, `group`).
    pub role: String,
    /// Its accessible name: its label, else the text inside it.
    pub name: String,
    /// Its value as text (a field's text, a select's choice); empty for none.
    pub value: String,
    /// `disabled`, `checked`, `mixed`, `pressed`, `selected`, `expanded`, `collapsed`, `busy`, `invalid`, `modal`, `current`, `focusable` and `focused`.
    pub states: List<String>,
    /// The UiVerb names uiAct takes on it.
    pub actions: List<String>,
    /// The agent actions its primitive publishes, which act calls.
    #[og::optional]
    pub agent: List<String>,
    /// A carried node may be put down on it (drag's `to`).
    #[og::optional]
    pub dropTarget: bool,
    /// A range's least value.
    #[og::optional]
    pub min: f64,
    /// A range's greatest value.
    #[og::optional]
    pub max: f64,
    /// A range's value now.
    #[og::optional]
    pub now: f64,
    /// Present on hold-to-confirm controls. Activate starts the real timer; release cancels an assistive hold. Completion fires once and releases an assistive hold automatically.
    #[og::optional]
    pub hold: UiHoldState,
    /// Its box on the play surface: for a person reading along, never needed to act.
    pub rect: UiRect,
    /// Its element's path, as dump_ui and touch_move_to name it.
    #[og::optional]
    pub path: String,
}
```

<sub>Module `probe` line 287</sub>
