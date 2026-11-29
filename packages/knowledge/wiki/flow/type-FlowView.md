<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowView"></a>

### `FlowView` (struct)

What a flow shows now.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flow` | `Entity` | `0` | — | — | — | The flow. |
| `dialogue` | `string` | `""` | — | — | — | The dialogue name (`StoryAsset.name`, for og.flow.chart). |
| `node` | `string` | `""` | — | — | — | The flow node playing. |
| `segment` | `string` | `""` | — | — | — | Its segment's asset id. |
| `texture` | `Texture` | `0` | — | — | — | The current deck's picture (its og.VideoPlayer.texture). The main render pipeline composites active flow footage directly before Tonemap and Stylise so the project's look applies to footage and live scenes alike. 0 while its footage plays under the scene (`layer under`). |
| `time` | `number` | `0` | — | `s` | — | Seconds into the segment. |
| `cut` | `number` | `0` | — | `s` | — | When it cuts to the next: its flow.cut marker, else its duration. |
| `speed` | `number` | `0` | — | — | — | Current playback speed (og.flow.setSpeed). |
| `videoWidth` | `number` | `0` | — | — | — | Current segment's video frame width in texels (0 for a live-only segment), for aspect-exact hotspot mapping. |
| `videoHeight` | `number` | `0` | — | — | — | Current segment's video frame height in texels (0 for a live-only segment). |
| `choices` | `readonly ChoiceView[]` | `[]` | — | — | — | The node's choices while its window is open or locked (og.story's), without its `#outcome` choices, which the game takes. |
| `window` | `WindowView \| null` | `null` | — | — | — | The window, while it is open or locked. |
| `hotspots` | `readonly FlowHotspot[]` | `[]` | — | — | — | The hotspots active now: enabled choices' hotspots while the window is open, plus active `inspect` hotspots. |
| `qtes` | `readonly QteView[]` | `[]` | — | — | — | The quick-time events of its enabled choices while the window is open or locked. |
| `previous` | `Texture` | `0` | — | — | — | The picture dissolving out (`og-flow-dissolve`); 0: none. Draw it under `texture`, which shows at `mix`. |
| `mix` | `number` | `0` | — | `ratio` | — | How far the dissolve is: `texture`'s opacity over `previous`, 1 without one. |
| `paused` | `boolean` | `false` | — | — | — | Held by og.flow.pause. |
| `held` | `boolean` | `false` | — | — | — | Stopped at its flow.hold, waiting for og.flow.advance (og.Flow.held). |
| `looping` | `boolean` | `false` | — | — | — | Looping inside the segment's `flow.loopStart`..`flow.loopEnd` idle loop. |
| `buffering` | `boolean` | `false` | — | — | — | Presentation-only: whether the current deck is waiting on stream download or decode. |
| `bufferProgress` | `number` | `0` | — | `ratio` | — | Presentation-only: 0 to 1 download progress for the current stream's next needed chunk. |
| `fit` | `BackgroundFit` | `"cover"` | — | — | — | Presentation-only: current viewport fit (`cover` or `contain`, from `project.ts` `flow.fit` or `og.flow.setFit`). |
| `chapter` | `string` | `""` | — | — | — | The last chapter entered. |
| `ending` | `string` | `""` | — | — | — | The ending reached, once ended. |
| `ended` | `boolean` | `false` | — | — | — | It played to its end. |

```rust
/// What a flow shows now.
pub struct FlowView {
    /// The flow.
    pub flow: Entity,
    /// The dialogue name (`StoryAsset.name`, for og.flow.chart).
    pub dialogue: String,
    /// The flow node playing.
    pub node: String,
    /// Its segment's asset id.
    pub segment: String,
    /// The current deck's picture (its og.VideoPlayer.texture). The main render pipeline composites active flow footage directly before Tonemap and Stylise so the project's look applies to footage and live scenes alike. 0 while its footage plays under the scene (`layer under`).
    pub texture: Texture,
    /// Seconds into the segment.
    #[og::unit(s)]
    pub time: f32,
    /// When it cuts to the next: its flow.cut marker, else its duration.
    #[og::unit(s)]
    pub cut: f32,
    /// Current playback speed (og.flow.setSpeed).
    pub speed: f32,
    /// Current segment's video frame width in texels (0 for a live-only segment), for aspect-exact hotspot mapping.
    pub videoWidth: u32,
    /// Current segment's video frame height in texels (0 for a live-only segment).
    pub videoHeight: u32,
    /// The node's choices while its window is open or locked (og.story's), without its `#outcome` choices, which the game takes.
    pub choices: List<ChoiceView>,
    /// The window, while it is open or locked.
    pub window: Option<WindowView>,
    /// The hotspots active now: enabled choices' hotspots while the window is open, plus active `inspect` hotspots.
    pub hotspots: List<FlowHotspot>,
    /// The quick-time events of its enabled choices while the window is open or locked.
    pub qtes: List<QteView>,
    /// The picture dissolving out (`og-flow-dissolve`); 0: none. Draw it under `texture`, which shows at `mix`.
    pub previous: Texture,
    /// How far the dissolve is: `texture`'s opacity over `previous`, 1 without one.
    #[og::unit(ratio)]
    pub mix: f32,
    /// Held by og.flow.pause.
    pub paused: bool,
    /// Stopped at its flow.hold, waiting for og.flow.advance (og.Flow.held).
    pub held: bool,
    /// Looping inside the segment's `flow.loopStart`..`flow.loopEnd` idle loop.
    pub looping: bool,
    /// Presentation-only: whether the current deck is waiting on stream download or decode.
    pub buffering: bool,
    /// Presentation-only: 0 to 1 download progress for the current stream's next needed chunk.
    #[og::unit(ratio)]
    pub bufferProgress: f32,
    /// Presentation-only: current viewport fit (`cover` or `contain`, from `project.ts` `flow.fit` or `og.flow.setFit`).
    pub fit: BackgroundFit,
    /// The last chapter entered.
    pub chapter: String,
    /// The ending reached, once ended.
    pub ending: String,
    /// It played to its end.
    pub ended: bool,
}
```

<sub>Module `flow` line 171</sub>
