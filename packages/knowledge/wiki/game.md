<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `game` module

The game entry: what the bundle's default export declares.

- **TypeScript**: functions are members of the root object `og` (`og.<fn>`); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Core** (what most games use): `GameDesc`, `og.game`; 11 more are advanced (`og api show game --all`).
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
| [`ProjectProfile`](game/type-ProjectProfile.md) | enum |  | The normalized startup profile. |
| [`ProjectFlowScreen`](game/type-ProjectFlowScreen.md) | enum |  | Who draws the project's startup dialogue. |
| [`ProjectStartupFlow`](game/type-ProjectStartupFlow.md) | struct |  | The dialogue started before GameDesc.start; no source code or pack metadata. |
| [`ProjectStartupUi`](game/type-ProjectStartupUi.md) | struct |  | og-project.json's `ui`: the UI's pack and seed colours, independent of the look, given to og.ui.configure before GameDesc.start (the game's own og.ui.configure calls merge over them). |
| [`ProjectStartup`](game/type-ProjectStartup.md) | struct |  | Checked project.ts startup data for CreateOptions.project on both hosts. |
| [`FactsFn`](game/type-FactsFn.md) | callback |  | The game's own facts for the probe's state(): a small JSON object, computed from the world without changing it. |
| [`StartFn`](game/type-StartFn.md) | callback |  | The game's setup: called once before the first tick, after GameDesc.scene has spawned. |
| [`UiSetupFn`](game/type-UiSetupFn.md) | callback |  | Register named presentation stores and mount TSX screens (`mount` from `@origingame/engine/ui`). |
| [`GameDesc`](game/type-GameDesc.md) | desc struct |  | A game: its tick, scenes, systems and commands. |
| [`ExploreDesc`](game/type-ExploreDesc.md) | desc struct |  | `og explore`'s view of a game (GameDesc.explore): the state its archive of cells abstracts and the inputs it perturbs from them. |
| [`ExploreIntent`](game/type-ExploreIntent.md) | desc struct |  | An intent `og explore` sends (ExploreDesc.intents). |
| [`Game`](game/type-Game.md) | interface |  | A declared game, the bundle's default export. |
| [`og.game`](game/fn-game.md) | function | `(desc?: GameDesc): Game` | Declare the game. The bundle's default export is its result. |
