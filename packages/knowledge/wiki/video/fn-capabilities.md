<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`video`](../video.md) · [index](../index.md)

<a id="fn-capabilities"></a>

### `og.video.capabilities`

How streams play on this host: the decoder, whether it is hardware and its largest real-time size.

```ts
og.video.capabilities(world: World): VideoCapabilities
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world asked. |

**Returns** `VideoCapabilities`.

Binding symbol `og_video_capabilities` · publish builds: kept

```rust
/// How streams play on this host: the decoder, whether it is hardware and its largest real-time size.
pub fn capabilities(
    /// The world asked.
    world: World,
) -> VideoCapabilities {
}
```

<sub>Module `video` line 92</sub>
