<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="type-DateFormat"></a>

### `DateFormat` (desc struct)

How formatDate writes a moment.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `style` | `DateStyle` | `"medium"` | — | — | — | How much of the date. |
| `offsetMinutes` | `number` | `0` | — | — | — | Minutes ahead of UTC to show it in (a player's time zone, which the game passes in; 540 for Tokyo). |

```rust
/// How formatDate writes a moment.
#[og::desc]
pub struct DateFormat {
    /// How much of the date.
    pub style: DateStyle,
    /// Minutes ahead of UTC to show it in (a player's time zone, which the game passes in; 540 for Tokyo).
    pub offsetMinutes: i32,
}
```

<sub>Module `i18n` line 33</sub>
