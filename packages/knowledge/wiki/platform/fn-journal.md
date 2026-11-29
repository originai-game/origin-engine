<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-journal"></a>

### `og.platform.journal`

Everything the host handed this engine, oldest first, with the tick it was handed at: platform answers are host input, and `og replay record --platform-journal` hands these back at the same ticks, so a web session, whose answers come when the page delivers them, replays natively. A publish build keeps none.

```ts
og.platform.journal(world: World): readonly PlatformHanded[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `readonly PlatformHanded[]`.

Binding symbol `og_platform_journal` · publish builds: kept

```rust
/// Everything the host handed this engine, oldest first, with the tick it was handed at: platform answers are host input, and `og replay record --platform-journal` hands these back at the same ticks, so a web session, whose answers come when the page delivers them, replays natively. A publish build keeps none.
pub fn journal(
    /// The world.
    world: World,
) -> List<PlatformHanded> {
}
```

<sub>Module `platform` line 768</sub>
