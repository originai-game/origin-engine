<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeWindowAudio"></a>

### `NativeWindowAudio` (struct)

What the native window's output device has played; null without a device.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `device` | `string` | `""` | — | — | — | Output device name. |
| `sampleRate` | `number` | `0` | — | — | — | Device sample rate in frames per second. |
| `frames` | `number` | `0` | — | — | — | Audio frames played. |
| `voicesPeak` | `number` | `0` | — | — | — | Maximum simultaneous voices. |
| `late` | `number` | `0` | — | — | — | Commands received too late for their scheduled frame. |
| `dropped` | `number` | `0` | — | — | — | Commands dropped by the device link. |

```rust
/// What the native window's output device has played; null without a device.
pub struct NativeWindowAudio {
    /// Output device name.
    pub device: String,
    /// Device sample rate in frames per second.
    pub sampleRate: u32,
    /// Audio frames played.
    pub frames: f64,
    /// Maximum simultaneous voices.
    pub voicesPeak: f64,
    /// Commands received too late for their scheduled frame.
    pub late: f64,
    /// Commands dropped by the device link.
    pub dropped: f64,
}
```

<sub>Module `nativehost` line 269</sub>
