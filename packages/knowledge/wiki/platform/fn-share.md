<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-share"></a>

### `og.platform.share`

Share through the device's share sheet: the text, the game's own Play link and, with image, the frame drawn last.

```ts
og.platform.share(world: World, desc?: ShareDesc): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `ShareDesc` | yes | What to share. |

**Returns** `Result<number>`: Refused for an empty text, one over 280 characters, a title over 80 or a malformed path. The answer's data is `{ shared: true, target }` (target the app the player picked, when the host knows it, else null); `cancelled` when the player closed the sheet.

Binding symbol `og_platform_share` · publish builds: kept

```rust
/// Share through the device's share sheet: the text, the game's own Play link and, with image, the frame drawn last.
#[og::returns(
    "Refused for an empty text, one over 280 characters, a title over 80 or a malformed path. The answer's data is `{ shared: true, target }` (target the app the player picked, when the host knows it, else null); `cancelled` when the player closed the sheet."
)]
pub fn share(
    /// The world.
    world: World,
    /// What to share.
    desc: ShareDesc,
) -> Result<u32> {
}
```

<sub>Module `platform` line 628</sub>
