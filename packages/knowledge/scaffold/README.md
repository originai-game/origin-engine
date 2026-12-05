# Platform scaffold

The platform mounts [`packages/create/template`](../../create/template/) at
`game-scaffold/origin-engine-ts/`. It is one project structure, not a web-scaffold
overlay or genre game. The raw payload includes the connected menu/navigation
shell, checked `project.ts`, identity metadata and a smoke playtest.

`og create` fills identity and choices, optionally adds a look declaration and
installs requested fonts/locales; mounting raw text alone does not do that.
[Create](../../create/README.md) owns this behavior.

`origin-engine.json` identifies the engine, substrate and template.
`distribution.json` lists binary files (empty for this text skeleton).
`bun packages/knowledge/scripts/scaffold.ts --write` regenerates it from the knowledge package.
The [mount contract](../README.md#platform-contracts) owns destination cleanup.
