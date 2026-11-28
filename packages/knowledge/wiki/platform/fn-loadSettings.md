<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-loadSettings"></a>

### `og.platform.loadSettings`

Ask for the game's saved settings (volume, controls, language): store.get of the key `og.settings`. Where the Player has no store, or is offline, the shell answers from the browser's own storage; natively, from the local store.

```ts
og.platform.loadSettings(world: World): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `number`: The request; its answer's data is `{ key, value, revision }` (value null before the first save).

Binding symbol `og_platform_load_settings` · publish builds: kept

```rust
/// Ask for the game's saved settings (volume, controls, language): store.get of the key `og.settings`. Where the Player has no store, or is offline, the shell answers from the browser's own storage; natively, from the local store.
#[og::returns(
    "The request; its answer's data is `{ key, value, revision }` (value null before the first save)."
)]
pub fn loadSettings(
    /// The world.
    world: World,
) -> u32 {
}
```

<sub>Module `platform` line 282</sub>
