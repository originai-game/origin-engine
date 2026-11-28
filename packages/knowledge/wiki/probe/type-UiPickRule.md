<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiPickRule"></a>

### `UiPickRule` (struct)

A style rule that dresses a picked element's part.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `selector` | `string` | `""` | — | — | — | Its selector, as the style writes it (`Button.base[primary]`). |
| `source` | `string` | `""` | — | — | — | Its file and line (`styles/mine/pack.json:210`); empty for the engine's default style. |

```rust
/// A style rule that dresses a picked element's part.
pub struct UiPickRule {
    /// Its selector, as the style writes it (`Button.base[primary]`).
    pub selector: String,
    /// Its file and line (`styles/mine/pack.json:210`); empty for the engine's default style.
    pub source: String,
}
```

<sub>Module `probe` line 32</sub>
