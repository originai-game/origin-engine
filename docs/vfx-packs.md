# Effect-pack contract

The engine owns checked effect declarations, installation and preview tools.
The platform owns library ingestion. Exact metadata validation is implemented
by [`vfx-pack.ts`](../scripts/vfx-pack.ts) and the
[installer](../packages/engine/src/node/vfx-pack.ts), not a second schema here.

## Pack layout

A directory contains `extension.json` (`kind: "vfx"`), checked declarations in
`content/`, raw assets and licences. `assets.json` records engine identity,
installed file hashes/provenance/licences and effect metadata. It has no format
revision. Every drawn/played dependency belongs to the pack; references use
canonical IDs, not sibling-file guessing. Synthesized audio uses checked
`file.sfx` declarations in `content/`.

`og add vfx <directory-or-name> --project <root>` installs declarations under
`content/vfx/<name>/` and raw files under `assets/vfx/<name>/`. An existing root,
invalid metadata, unsupported `minEngine` or unsafe path refuses installation;
failure rolls back both roots. `--any-engine` permits checking an unreleased
pack. Effects load by canonical `base/vfx/<name>/<content-relative-stem>` IDs.

`preview/` belongs to the library, never the game/archive. Effect sheets and
cost reports share the content-relative stem. Reports identify engine/device,
GPU timings, particles, draws and measured bounds; they are measurements,
not a quality score. Review the images on a real GPU ([CI](ci.md#the-gpu-host)).

## Preparing and previewing

```sh
bun scripts/vfx-pack.ts manifest <pack> --spec <spec.json>
bun scripts/vfx-pack.ts preview <pack>
og preview vfx base/fx/hit
```

The script's types and help own spec fields, stages, filters and cover options.
It installs into a scratch project and acquires GPU locks itself: do not wrap
it in another GPU lock. Timing runs reserve the adapter separately from shots.
Game previews write to `og-out/vfx-preview/`.

## Distribution

Bundled packs live in `packages/engine/extensions/`; downloadable packs live
only in [`packages/vfx-packs/`](../packages/vfx-packs/README.md). Discover built-in
packs with `og api list --kind vfx`; each pack's own metadata owns its catalogue.

A [release](release.md) lists downloadable archives in `manifest.json.vfx`.
The installer verifies minisign's signed checksum list, the manifest and archive
digests, then validates extraction paths, entry kinds and size/count limits
before installing. It never follows archive links. `ORIGIN_ENGINE_DOWNLOADS`
selects the channel; `ORIGIN_ENGINE_PUBKEY` supplies a test-channel key.

The signed-download contract is exercised by the CLI UI integration tests,
`scripts/release-dist.test.ts` and `tests/install/run.ts`, using
[`vfx-release`](../tests/fixtures/vfx-release/README.md).
