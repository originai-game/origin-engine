<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="type-LocaleInfo"></a>

### `LocaleInfo` (struct)

The localization state.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `requested` | `string` | `""` | — | — | — | The locale the host or the game asked for (empty: none). |
| `active` | `string` | `""` | — | — | — | The table in use (empty: none loaded). |
| `direction` | `string` | `""` | — | — | — | `ltr` or `rtl`. |
| `locales` | `readonly string[]` | `[]` | — | — | — | Every loaded table's locale. |
| `fonts` | `readonly string[]` | `[]` | — | — | — | The UI's font chain, first first. |

```rust
/// The localization state.
pub struct LocaleInfo {
    /// The locale the host or the game asked for (empty: none).
    pub requested: String,
    /// The table in use (empty: none loaded).
    pub active: String,
    /// `ltr` or `rtl`.
    pub direction: String,
    /// Every loaded table's locale.
    pub locales: List<String>,
    /// The UI's font chain, first first.
    pub fonts: List<String>,
}
```

<sub>Module `i18n` line 51</sub>
