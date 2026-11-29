<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DescribedUi"></a>

### `DescribedUi` (struct)

One UI element as describe lists it (the tree dump_ui writes).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Its id. |
| `parent` | `string` | `""` | — | — | — | Its parent's id. |
| `kind` | `string` | `""` | — | — | — | What made it. |
| `role` | `string` | `""` | — | — | — | Its accessibility role. |
| `text` | `string` | `""` | — | — | — | The text it shows. |
| `value` | `string` | `""` | — | — | — | Its value as text. |
| `states` | `readonly string[]` | `[]` | — | — | — | Its states. |
| `opaque` | `boolean` | `false` | — | — | — | It draws an opaque background over its whole box: the entities under it count it in their occlusion. |
| `box` | `ScreenBox` | `{ x: 0, y: 0, width: 0, height: 0 }` | — | — | — | Its rect. |

```rust
/// One UI element as describe lists it (the tree dump_ui writes).
pub struct DescribedUi {
    /// Its id.
    pub id: String,
    /// Its parent's id.
    pub parent: String,
    /// What made it.
    pub kind: String,
    /// Its accessibility role.
    pub role: String,
    /// The text it shows.
    pub text: String,
    /// Its value as text.
    pub value: String,
    /// Its states.
    pub states: List<String>,
    /// It draws an opaque background over its whole box: the entities under it count it in their occlusion.
    pub opaque: bool,
    /// Its rect.
    pub r#box: ScreenBox,
}
```

<sub>Module `probe` line 1112</sub>
