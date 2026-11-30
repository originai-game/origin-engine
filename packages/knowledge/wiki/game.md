<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `game` module

The game entry: what the bundle's default export declares.

- **TypeScript**: functions are members of the root object `og` (`og.<fn>`); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Core** (what most games use): `GameDesc`, `og.game`; 38 more are advanced (`og api show game --all`).
- **Index**: [every module](index.md).

```rust
//! The game entry: what the bundle's default export declares.
#![og::module(game, place = root, core(game, GameDesc))]
  // declarations follow, each on its own page
```

<sub>Module `game` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`DispatchReply`](game/type-DispatchReply.md) | struct |  | A callback's result, transported as OGWire on every host. |
| [`EngineCreateOptions`](game/type-EngineCreateOptions.md) | struct |  | Host startup options, transported as OGWire on every host. |
| [`EngineAdvanceAnswer`](game/type-EngineAdvanceAnswer.md) | struct |  | A fixed-step answer, including startup readiness. |
| [`EngineFrameAnswer`](game/type-EngineFrameAnswer.md) | struct |  | A frame's lifecycle answer. |
| [`EngineTextTarget`](game/type-EngineTextTarget.md) | struct |  | The focused text control's host overlay, in surface CSS pixels. |
| [`EngineCursorImage`](game/type-EngineCursorImage.md) | struct |  | A loaded CSS cursor image and its hotspot. |
| [`EngineA11yUpdate`](game/type-EngineA11yUpdate.md) | struct |  | Changes for the host's accessibility mirror. |
| [`EngineA11yNode`](game/type-EngineA11yNode.md) | struct |  | One changed accessibility node, including its ordered children. |
| [`EngineCommandOutput`](game/type-EngineCommandOutput.md) | struct |  | A command-channel file. |
| [`EngineLogLine`](game/type-EngineLogLine.md) | struct |  | A drained engine log line. |
| [`InspectorPanelEvent`](game/type-InspectorPanelEvent.md) | struct |  | An inspector control event. |
| [`InspectorPanelUpdate`](game/type-InspectorPanelUpdate.md) | struct |  | A retained inspector update; values are reflected component and resource data. |
| [`EngineTraceBatch`](game/type-EngineTraceBatch.md) | struct |  | Chrome trace events retain their extensible event arguments. |
| [`EngineTraceEvent`](game/type-EngineTraceEvent.md) | struct |  | A Chrome trace event with extensible arguments. |
| [`EnginePerfReport`](game/type-EnginePerfReport.md) | struct |  | A performance report: the extensible report document and its readable rendering. |
| [`EnginePerfData`](game/type-EnginePerfData.md) | struct |  | Recorded performance statistics. |
| [`EnginePerfLine`](game/type-EnginePerfLine.md) | struct |  | Statistics for one performance line. |
| [`EnginePerfCost`](game/type-EnginePerfCost.md) | struct |  | Isolated GPU pass cost. |
| [`EnginePerfHitch`](game/type-EnginePerfHitch.md) | struct |  | A recorded frame hitch. |
| [`EnginePerfSite`](game/type-EnginePerfSite.md) | struct |  | GPU traffic at one call site. |
| [`EnginePerfFrames`](game/type-EnginePerfFrames.md) | struct |  | Frame-time histogram drained by field telemetry. |
| [`ProjectProfile`](game/type-ProjectProfile.md) | enum |  | The normalized startup profile. |
| [`ProjectFlowScreen`](game/type-ProjectFlowScreen.md) | enum |  | Who draws the project's startup dialogue. |
| [`ProjectStartupFlow`](game/type-ProjectStartupFlow.md) | struct |  | The dialogue started before GameDesc.start; no source code or pack metadata. |
| [`ProjectStartupUi`](game/type-ProjectStartupUi.md) | struct |  | og-project.json's `ui`: the UI's pack, layout and seed colours, independent of the look, given to og.ui.configure before GameDesc.start (the game's own og.ui.configure calls merge over them). |
| [`ProjectStartup`](game/type-ProjectStartup.md) | struct |  | Checked project.ts startup data for CreateOptions.project on both hosts. |
| [`FactsFn`](game/type-FactsFn.md) | callback |  | The game's own facts for the probe's state(): a small JSON object, computed from the world without changing it. |
| [`StartFn`](game/type-StartFn.md) | callback |  | The game's setup: called once before the first tick, after GameDesc.scene has spawned. |
| [`UiSetupFn`](game/type-UiSetupFn.md) | callback |  | Register named presentation stores and mount TSX screens (`mount` from `@origingame/engine/ui`). |
| [`GameDesc`](game/type-GameDesc.md) | desc struct |  | A game: its tick, scenes, systems and commands. |
| [`ExploreDesc`](game/type-ExploreDesc.md) | desc struct |  | `og explore`'s view of a game (GameDesc.explore): the state its archive of cells abstracts and the inputs it perturbs from them. |
| [`ExploreIntent`](game/type-ExploreIntent.md) | desc struct |  | An intent `og explore` sends (ExploreDesc.intents). |
| [`Game`](game/type-Game.md) | interface |  | A declared game, the bundle's default export. |
| [`og.game`](game/fn-game.md) | function | `(desc?: GameDesc): Game` | Declare the game. The bundle's default export is its result. |
| [`PackedLayoutField`](game/type-PackedLayoutField.md) | struct |  | One field of a reflected record's packed layout, in byte offsets. |
| [`ResourceLayout`](game/type-ResourceLayout.md) | struct |  | Packed resource metadata returned to a host's typed resource reader. |
| [`ResourceCopy`](game/type-ResourceCopy.md) | struct |  | A packed native resource memory copy and the layout it was read under. |
| [`ComponentLayout`](game/type-ComponentLayout.md) | struct |  | Packed component metadata returned to a host's typed column reader. |
| [`WebAudioDecodeJob`](game/type-WebAudioDecodeJob.md) | struct |  | One sound frame queued for the web host's decoder Worker. |
| [`WebVideoStreamIndex`](game/type-WebVideoStreamIndex.md) | struct |  | A streamed video's index handed to the web host's decoder once. |
