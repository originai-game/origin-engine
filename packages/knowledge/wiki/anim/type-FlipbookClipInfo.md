<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-FlipbookClipInfo"></a>

### `FlipbookClipInfo` (struct)

One clip of a loaded flipbook sheet.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `clip` | `number` | `0` | — | — | — | Its index, what Flipbook.clip takes. |
| `name` | `string` | `""` | — | — | — | Its name in the sheet. |
| `frames` | `number` | `0` | — | — | — | How many frames. |
| `duration` | `number` | `0` | — | `s` | — | Seconds of one cycle (a ping-pong cycle goes there and back). |
| `mode` | `FlipMode` | `"loop"` | — | — | — | How it runs past its end. |
| `events` | `readonly string[]` | `[]` | — | — | — | Its events' names, in frame order. |

```rust
/// One clip of a loaded flipbook sheet.
pub struct FlipbookClipInfo {
    /// Its index, what Flipbook.clip takes.
    pub clip: u32,
    /// Its name in the sheet.
    pub name: String,
    /// How many frames.
    pub frames: u32,
    /// Seconds of one cycle (a ping-pong cycle goes there and back).
    #[og::unit(s)]
    pub duration: f32,
    /// How it runs past its end.
    pub mode: FlipMode,
    /// Its events' names, in frame order.
    pub events: List<String>,
}
```

<sub>Module `anim` line 1099</sub>
