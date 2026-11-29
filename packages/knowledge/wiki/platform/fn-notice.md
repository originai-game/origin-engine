<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-notice"></a>

### `og.platform.notice`

A notice og.PlatformNotice announced. The engine keeps the last 256.

```ts
og.platform.notice(world: World, notice: number): PlatformNoticeData | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `notice` | `number` | no | og.PlatformNotice.notice. |

**Returns** `PlatformNoticeData | null`: Null for a number never given, one older than the last 256, or inside a system that writes shared state in a running lockstep session.

Binding symbol `og_platform_notice` · publish builds: kept

```rust
/// A notice og.PlatformNotice announced. The engine keeps the last 256.
#[og::returns(
    "Null for a number never given, one older than the last 256, or inside a system that writes shared state in a running lockstep session."
)]
pub fn notice(
    /// The world.
    world: World,
    /// og.PlatformNotice.notice.
    notice: u32,
) -> Option<PlatformNoticeData> {
}
```

<sub>Module `platform` line 724</sub>
