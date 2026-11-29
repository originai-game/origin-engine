<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-saveSettings"></a>

### `og.platform.saveSettings`

Save the game's settings under `og.settings` (the last save wins), with the same local fallback as loadSettings.

Also known as: preferences, PlayerPrefs, settings persistence, options, config file

```ts
og.platform.saveSettings(world: World, value: WireValue): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `value` | `WireValue` | no | The settings: an object, at most 64 KiB encoded. |

**Returns** `Result<number>`: Refused for a value that is not an object or is too large.

Binding symbol `og_platform_save_settings` · publish builds: kept

```rust
/// Save the game's settings under `og.settings` (the last save wins), with the same local fallback as loadSettings.
#[og::aliases("preferences, PlayerPrefs, settings persistence, options, config file")]
#[og::returns("Refused for a value that is not an object or is too large.")]
pub fn saveSettings(
    /// The world.
    world: World,
    /// The settings: an object, at most 64 KiB encoded.
    value: WireValue,
) -> Result<u32> {
}
```

<sub>Module `platform` line 367</sub>
