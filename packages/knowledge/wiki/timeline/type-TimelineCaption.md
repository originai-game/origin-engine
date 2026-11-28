<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="type-TimelineCaption"></a>

### `TimelineCaption` (struct)

A caption a playing timeline is saying.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Stable while it shows: the timeline's entity, its track and its key. |
| `text` | `string` | `""` | — | — | — | Its words, in the player's locale. |
| `speaker` | `string` | `""` | — | — | — | The speaker name, if authored (WebVTT `<v Speaker>` or caption `speaker` field); empty otherwise. |
| `spans` | `readonly TextSpan[]` | `[]` | — | — | — | Inline style spans (`emphasis`, `strong`, `color`) in Unicode scalar offsets over `text`. |
| `position` | `string` | `""` | — | — | — | Placement hint: `bottom` (default) or `top` (`{\an8}` or WebVTT `line:0`). |

```rust
/// A caption a playing timeline is saying.
pub struct TimelineCaption {
    /// Stable while it shows: the timeline's entity, its track and its key.
    pub id: String,
    /// Its words, in the player's locale.
    pub text: String,
    /// The speaker name, if authored (WebVTT `<v Speaker>` or caption `speaker` field); empty otherwise.
    pub speaker: String,
    /// Inline style spans (`emphasis`, `strong`, `color`) in Unicode scalar offsets over `text`.
    pub spans: List<TextSpan>,
    /// Placement hint: `bottom` (default) or `top` (`{\an8}` or WebVTT `line:0`).
    pub position: String,
}
```

<sub>Module `timeline` line 106</sub>
