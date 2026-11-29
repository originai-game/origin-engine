<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-ChoiceView"></a>

### `ChoiceView` (struct)

A choice the node offers (hidden ones are left out).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `index` | `number` | `0` | — | — | — | What og.story.choose takes: its place among the node's choices, hidden ones counted. |
| `id` | `string` | `""` | — | — | — | Its id within the node. |
| `text` | `string` | `""` | — | — | — | Its text, resolved in the active locale. |
| `spans` | `readonly TextSpan[]` | `[]` | — | — | — | Yarn attributes on the plain text, in Unicode scalar offsets; unknown attributes are preserved. |
| `key` | `string` | `""` | — | — | — | Its i18n key. |
| `args` | `WireValue` | `null` | — | — | — | The arguments its text was resolved with. |
| `enabled` | `boolean` | `false` | — | — | — | Whether it can be chosen now (its `if` holds and a passive check passes). |
| `reason` | `string` | `""` | — | — | — | Why it is disabled, resolved in the active locale (empty without a `reason`). |
| `reasonKey` | `string` | `""` | — | — | — | The reason's i18n key. |
| `reasonArgs` | `WireValue` | `null` | — | — | — | The arguments the reason was resolved with. |
| `visited` | `boolean` | `false` | — | — | — | Chosen before in this conversation (drawn muted). |
| `kind` | `string` | `""` | — | — | — | The game's word for its icon: leave, trade, attack, lie... |
| `check` | `CheckView \| null` | `null` | — | — | — | Its check, if it has one. |
| `tags` | `WireValue` | `null` | — | — | — | Its hashtags by name: `#hotspot:knife` is `{ hotspot: "knife" }`, `#default` is `{ default: "" }` (the line's own `#line` included). |

```rust
/// A choice the node offers (hidden ones are left out).
pub struct ChoiceView {
    /// What og.story.choose takes: its place among the node's choices, hidden ones counted.
    pub index: u32,
    /// Its id within the node.
    pub id: String,
    /// Its text, resolved in the active locale.
    pub text: String,
    /// Yarn attributes on the plain text, in Unicode scalar offsets; unknown attributes are preserved.
    pub spans: List<TextSpan>,
    /// Its i18n key.
    pub key: String,
    /// The arguments its text was resolved with.
    pub args: WireValue,
    /// Whether it can be chosen now (its `if` holds and a passive check passes).
    pub enabled: bool,
    /// Why it is disabled, resolved in the active locale (empty without a `reason`).
    pub reason: String,
    /// The reason's i18n key.
    pub reasonKey: String,
    /// The arguments the reason was resolved with.
    pub reasonArgs: WireValue,
    /// Chosen before in this conversation (drawn muted).
    pub visited: bool,
    /// The game's word for its icon: leave, trade, attack, lie...
    pub kind: String,
    /// Its check, if it has one.
    pub check: Option<CheckView>,
    /// Its hashtags by name: `#hotspot:knife` is `{ hotspot: "knife" }`, `#default` is `{ default: "" }` (the line's own `#line` included).
    pub tags: WireValue,
}
```

<sub>Module `story` line 164</sub>
