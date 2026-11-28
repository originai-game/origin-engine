<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-KeyLabel"></a>

### `KeyLabel` (desc struct)

A key and what the player's keyboard layout prints on it: `KeyQ` and `a` on AZERTY.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `code` | `string` | `""` | — | — | — | The physical key (KeyboardEvent.code). |
| `label` | `string` | `""` | — | — | — | The character it types without modifiers, as the layout map gives it (`a`, `,`, `ö`). |

```rust
/// A key and what the player's keyboard layout prints on it: `KeyQ` and `a` on AZERTY.
#[og::desc]
pub struct KeyLabel {
    /// The physical key (KeyboardEvent.code).
    pub code: String,
    /// The character it types without modifiers, as the layout map gives it (`a`, `,`, `ö`).
    pub label: String,
}
```

<sub>Module `input` line 325</sub>
