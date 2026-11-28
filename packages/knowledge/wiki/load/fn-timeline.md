<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-timeline"></a>

### `og.load.timeline`

Load a timeline: a `file.timeline` declaration (the og.timeline module's file: duration, paths and tracks of keys), cooked with its caption files imported. Loaded once per path; play it with an og.Timeline whose asset is the handle, or `timeline:play:<name>` on the command channel.

```ts
og.load.timeline(world: World, path: string): Result<TimelineAsset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `path` | `string` | no | The timeline's asset id, such as `base/timelines/intro`. |

**Returns** `Result<TimelineAsset>`: Refused for a content ID not declared in the bundle or a file that is not a timeline.

Binding symbol `og_load_timeline` · publish builds: kept

```rust
/// Load a timeline: a `file.timeline` declaration (the og.timeline module's file: duration, paths and tracks of keys), cooked with its caption files imported. Loaded once per path; play it with an og.Timeline whose asset is the handle, or `timeline:play:<name>` on the command channel.
#[og::returns(
    "Refused for a content ID not declared in the bundle or a file that is not a timeline."
)]
pub fn timeline(
    /// The world.
    world: World,
    /// The timeline's asset id, such as `base/timelines/intro`.
    path: String,
) -> Result<TimelineAsset> {
}
```

<sub>Module `load` line 719</sub>
