# @origingame/create-game

`og create` writes one TypeScript project from [`template/`](template/): a
connected title, menu, pause, settings and save shell with no gameplay.
`og-project.json` holds only the engine pin; `project.ts` owns name, optional
look and UI, and creation choices. A look writes a `file.look` and its paired
UI pack; `--ui` picks another pack. Options are in [`bin/`](bin/) and
`og create --help`. The package re-exports knowledge's brief helpers
([knowledge](../knowledge/README.md), [art](../../docs/art.md)).
