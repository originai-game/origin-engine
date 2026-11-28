<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`i18n`](../i18n.md) · [index](../index.md)

<a id="type-TimeFormat"></a>

### `TimeFormat` (desc struct)

How formatTime writes a moment.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `style` | `TimeStyle` | `"short"` | — | — | — | With or without seconds. |
| `offsetMinutes` | `number` | `0` | — | — | — | Minutes ahead of UTC to show it in. |

```rust
/// How formatTime writes a moment.
#[og::desc]
pub struct TimeFormat {
    /// With or without seconds.
    pub style: TimeStyle,
    /// Minutes ahead of UTC to show it in.
    pub offsetMinutes: i32,
}
```

<sub>Module `i18n` line 42</sub>
