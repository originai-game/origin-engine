# @origingame/create-game

`og create` writes one TypeScript project from [`template/`](template/):
a connected title/menu/pause/settings/save shell, with no gameplay or level.
`src/main.ts` registers the shell; `shell-state.ts` connects intents, snapshots
and platform persistence; `shell-config.ts` owns game-specific shell copy/art.

`og-project.json` contains only the concrete engine pin and marks the project.
`project.ts` solely owns name, optional look/UI, checked configuration and creation choices. Languages
install font packs with licences and typed locale declarations. Interactive
films use the same shell with FlowScreen and the packaged film content.
Exact choices/options and the creation-document shape are defined by
[`bin/`](bin/) and `packages/knowledge/scripts/creation.ts`; use `og create --help`
and `og api show creation` rather than an independent list here.

Without a look, creation uses realistic rendering and the default UI. Genre
never chooses a style. A selected look writes a checked `file.look` declaration
and project reference, and its paired UI pack and seed colours as
project.ts's `ui`; `--ui` picks another pack, with or without a look. Run `og cook` before the platform requests its first
look brief. The current catalogue has five looks and no built-in variants.

The package re-exports knowledge's art/audio brief helpers without copying their
implementation. [Art](../../docs/art.md) owns generation/conformance, and
[knowledge](../knowledge/README.md) owns platform integration. Release archives
carry this package under `create/`; shared styles, fonts and look data ship once
under `engine/`. Existing authored projects are not updated by force-creation.
