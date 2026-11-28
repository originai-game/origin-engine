<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`video`](../video.md) · [index](../index.md)

<a id="type-VideoQuality"></a>

### `VideoQuality` (enum)

The quality tier for streamed video playback (presentation-only: never changes simulation).

A string: one of the variants below. The zero value is `"auto"`.

| Variant | Doc |
|---|---|
| `"auto"` | Automatic adaptive selection from decoder capabilities and playback stalls. |
| `"high"` | Source / highest cooked rendition. |
| `"medium"` | 720p rendition when cooked, else highest. |
| `"low"` | The 480p rendition (a stream cooked with `lowRendition true`), else the lowest cooked. |

```rust
/// The quality tier for streamed video playback (presentation-only: never changes simulation).
pub enum VideoQuality {
    /// Automatic adaptive selection from decoder capabilities and playback stalls.
    auto,
    /// Source / highest cooked rendition.
    high,
    /// 720p rendition when cooked, else highest.
    medium,
    /// The 480p rendition (a stream cooked with `lowRendition true`), else the lowest cooked.
    low,
}
```

<sub>Module `video` line 53</sub>
