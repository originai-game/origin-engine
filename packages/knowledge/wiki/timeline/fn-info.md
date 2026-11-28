<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="fn-info"></a>

### `og.timeline.info`

What a loaded timeline holds.

```ts
og.timeline.info(world: World, asset: TimelineAsset): Result<TimelineInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `asset` | `TimelineAsset` | no | The timeline. |

**Returns** `Result<TimelineInfo>`: Refused for a timeline not loaded in this world.

Binding symbol `og_timeline_info` · publish builds: kept

```rust
/// What a loaded timeline holds.
#[og::returns("Refused for a timeline not loaded in this world.")]
pub fn info(
    /// The world.
    world: World,
    /// The timeline.
    asset: TimelineAsset,
) -> Result<TimelineInfo> {
}
```

<sub>Module `timeline` line 128</sub>
