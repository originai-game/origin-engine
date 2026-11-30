<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiLayoutMeasure"></a>

### `UiLayoutMeasure` (enum)

Primary column width cap for a ScreenStage.

A string: one of the variants below. The zero value is `"xs"`.

| Variant | Doc |
|---|---|
| `"xs"` | Extra-narrow rail (about 20 rem). |
| `"sm"` | Narrow rail (about 26 rem). |
| `"md"` | Medium column (about 34 rem). |
| `"lg"` | Wide column (about 48 rem). |
| `"xl"` | Extra-wide stage (about 64 rem). |
| `"full"` | Full HUD band width. |

```rust
/// Primary column width cap for a ScreenStage.
pub enum UiLayoutMeasure {
    /// Extra-narrow rail (about 20 rem).
    xs,
    /// Narrow rail (about 26 rem).
    sm,
    /// Medium column (about 34 rem).
    md,
    /// Wide column (about 48 rem).
    lg,
    /// Extra-wide stage (about 64 rem).
    xl,
    /// Full HUD band width.
    full,
}
```

<sub>Module `ui` line 241</sub>
