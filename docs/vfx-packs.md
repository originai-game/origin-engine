# Effect packs

[`scripts/vfx-pack.ts`](../scripts/vfx-pack.ts) and the
[installer](../packages/engine/src/node/vfx-pack.ts) own validation.

## 1. Pack layout

`extension.json` (`kind: "vfx"`), checked declarations in `content/`, raw
assets and licences. `assets.json` records engine identity, file hashes,
provenance and licences. `preview/` is never shipped.

## 2. Installing

`og add vfx <directory-or-name> --project <root>` installs into
`content/vfx/<name>/` and `assets/vfx/<name>/`, refusing an existing root,
bad metadata, an unsupported `minEngine` or unsafe paths, and rolling back on
failure. `--any-engine` skips the engine check. Effects load as
`base/vfx/<name>/<stem>`.

## 3. Preparing and previewing

```sh
bun scripts/vfx-pack.ts manifest <pack> --spec <spec.json>
bun scripts/vfx-pack.ts preview <pack>
og preview vfx base/fx/hit
```

The script takes GPU locks itself; do not wrap it. Review sheets on a real GPU
([CI](ci.md#the-gpu-host)).

## 4. Bundled packs

Bundled packs live in `packages/engine/extensions/`; list them with
`og api list --kind vfx`.

## 5. Downloads

Downloadable packs live in [`packages/vfx-packs/`](../packages/vfx-packs/README.md)
and are listed in a [release](release.md)'s `manifest.json.vfx`. The installer
verifies the minisign-signed checksums and archive digests and checks
extraction paths, entry kinds and limits, never following links.
`ORIGIN_ENGINE_DOWNLOADS` selects the channel; `ORIGIN_ENGINE_PUBKEY` a test key.
