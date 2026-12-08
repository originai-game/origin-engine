# Release: signed archives at /downloads/engine

## 1. Distribution and installation

The engine releases signed archives at
`https://origingame.ai/downloads/engine/<version>/`, not npm or GitHub releases.
A version is `x.y.z`, with no channel or prerelease spelling. Targets are
`x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`.

| Path under the downloads base | Contract |
|---|---|
| `<version>/origin-engine-<version>-<target>.tar.gz` | immutable target install |
| `<version>/vfx/<pack>.tar.gz` | immutable downloadable pack, not in target installs |
| `<version>/wasm/<variant>/<module>.<hash12>.wasm` | split modules, wasm MIME with CORS/CORP |
| `<version>/looks/catalogue.json`, `previews/…`, `creation.json` | catalogue, engine-rendered previews and creation document |
| `<version>/manifest.json` | version, revision, target URLs/digests/sizes, VFX and optional creation/look metadata; no channel or base |
| `<version>/verification.json` | platform-owned receipt binding installs, previews and reviewed GPU frames to SHA256(SHA256SUMS) |
| `<version>/SHA256SUMS`, `SHA256SUMS.minisig` | signed file list covering the public release |
| `<version>/install.sh`, `install.ps1` | this version's launcher installers |
| `latest/manifest.json`, root installers | newest verified version, no-cache; publication alone never moves them |

[`release-dist.ts`](../scripts/release-dist.ts) owns the exact manifest fields,
archive layout and allowlists. A target install contains `origin-engine.json`,
`bin/og`, `engine/`, `create/`, `design/` and the target's checker, and runs
unpacked with Bun: no npm install or Rust toolchain.

**Release key.** The launcher, VFX installer and platform pin this minisign
public key; rotating it means updating every pin:

```text
untrusted comment: minisign public key F6CC11AC12997D89
RWSJfZkSrBHM9kOnWQNC0WoGXEFI+9NMCj8+Wy6WJDkYl9pgPGkoCoxt
```

The secret `OG_ENGINE_MINISIGN_KEY` exists only on the coordinator orb.

**Launcher.** Installers put `og` under `~/.origin/bin/`. It reads the
`og-project.json` engine pin without evaluating TS, verifies signed checksums
and atomically installs the version under
`$ORIGIN_ENGINE_CACHE/engines/<version>/<target>/` (default cache
`~/.cache/origin-engine`), then runs it with `OG_ENGINE_PACKAGE` set and keeps
the project's ignored engine package link. Installs are immutable. `og create`,
`og upgrade` and `og engine install|list|path|prune` are the entry points;
their help owns the options.

**Project identity.** `og-project.json` alone marks a project; its shape is
`{engine}` with a concrete `x.y.z`, and unknown fields or invalid types fail.
`project.ts` owns the name, look and UI ([design](design.md) §2.5). Only
explicit edits and `og upgrade` change the pin.

**Command results.** `--json` stdout is NDJSON: progress objects, then a
terminal object with `ok: boolean`; diagnostics go to stderr.
`packages/knowledge/scripts/project-output.ts` supplies `readOgJson`.
`og inspect project --json` returns `{engine, input, startup, publish,
dependencies, ok}` (name, look and UI inside `input`); `og inspect i18n
--tables --json` returns localization tables. `og test` reports
`uncheckedCount`; per-playtest `unchecked` lists the unchecked files.

**The launcher's events.** `og engine install --json` emits JSON Lines on
stdout; a command that first installs its pin emits the same events before its
own output (on stderr without `--json` when stderr is not a terminal).

| Event | Fields |
|---|---|
| `resolve` | concrete `version`, `target` |
| `download` | `bytes`, `total` or null |
| `retry` | `attempt`, `max`, `reason`, `delayMs` |
| `verify`, `unpack` | progress stage |
| `installed` | `version`, `path`, `cached` |
| `error` | `code`, `message`, `retryable`; exits 1 |

Network and checksum failures retry with backoff and resume; signature and
project errors do not. An invalid project is `project_metadata_invalid`; an
absent or invalid pin is `no_pin`. [`packages/launcher/og.ts`](../packages/launcher/og.ts)
owns the codes and retry settings.

**The looks.** The catalogue and previews ship beside the archives. Previews
are drawn by the exact packed engine on a real GPU: `release.sh previews`
renders every slot of the packed creation document and records version,
commit, renderer and file digests in `looks-render.json`, which archive and
publish check.

**Optional data.** The engine pins some files instead of carrying them: the
motion weights (`engine/motion.json`) and the style files
`engine/styles/on-demand.json` lists (the variable CJK fonts). A cook that
uses one installs it in the shared cache from its pinned URL, checked against
its length and SHA-256; a verified cache works offline, and `OG_ASSETS_MIRROR`
is read first. Public wasm drops its name section; `publish` stores the named
wasm privately. Native binaries ship without their symbol table.

## 2. Package contents

The engine package carries the runtime and API, shell, UI, web hosts, bundled
extensions and `knowledge/` (wiki, looks, presets, scaffold). Generated API
`types/` and `knowledge/wiki/` are built from the release's own sources by
`packages/engine/scripts/build.sh`. The create package carries the skeleton.
The platform knowledge payload is defined by
[`knowledge.json`](../packages/knowledge/knowledge.json);
[Knowledge](../packages/knowledge/README.md) owns validation and mounting.

## 3. Release procedure

The header of [`scripts/release.sh`](../scripts/release.sh) lists every verb.
Use the [CI](ci.md#toolchain) toolchain. Publication is an explicit outward
action, never part of a gate; staging is private transport, not publication.
Native archives use the `release` profile (`OG_RELEASE=1 sh
packages/engine/scripts/build.sh`); shipping wasm uses the `wasm` profile
through `og-repro-rustc`, so its bytes do not depend on the build host. The
`perf` profile never ships.

1. `release.sh check` (`release-bump.ts --check`): every version occurrence,
   every tracked `og-project.json` pin among them, equals the checkout's; no
   pack `minEngine` (extension.json, a vfx pack's assets.json
   `engine.version`) and no `minEngine` or `engine` literal in `scripts/`
   exceeds it. Then `release.sh bump`: it picks the version from
   commit notes (patch, breaking or not, so 0.1.9 is followed by 0.1.10; first `0.1.0`)
   and writes every version input and `packages/engine/changelog.json`
   (`bun scripts/release-bump.ts --next` previews). Commit the bump alone;
   every host packs that exact clean revision.
2. Pack on each target's host: the orb `pack --target linux-x64` (wasm and
   common packages), the Mac satellite `pack --target darwin-arm64`,
   studio-win Git Bash `pack --target win32-x64`.
3. Each host runs `stage push --version <v> --revision <sha> --target <t>`
   (`OG_ENGINE_STAGING_URL`, target-scoped `OG_ENGINE_STAGING_TOKEN`); the
   orb runs `stage pull`.
4. `previews <v> --check`, then `previews <v>` on a
   [GPU host](ci.md#the-gpu-host); then `archive <v>` and `sign <v>`.
5. With release approval, `publish <v>` (`OG_PLATFORM_ENGINE_UPLOAD_TOKEN`).
   It refuses dirty packs, missing targets, bad signatures, changed inputs
   and absent previews; the platform refuses different bytes at an existing
   version. This does not move `latest`.
6. `verify <v>` runs the install test from the archives on the host and in a
   container (`--instabox` adds a billed InstaBox run), then the acceptance
   games on the host from the same install
   ([`tests/acceptance/run.ts`](../tests/acceptance/run.ts), whose header
   lists its assertions; `--og <path>` runs it on a dev engine): a pixel
   platformer's cooked tiles, ray-probed collision and layered og.Vfx, boot
   budgets and CJK fonts of en and zh publish builds, `og apply` (`installPack` kind `vfx`) of every
   pack, and `og check` and `og cook` of every showcase/ project. On a
   [GPU host](ci.md#the-gpu-host), `bun tests/acceptance/frames.ts --from
   dist/release/<v> --version <v>` writes the platformer's and
   open-world's gameplay frames, Vulkan (`og run`) and WebGPU (`og test
   --host web --capture`), into `dist/release/<v>/acceptance-frames/`. Review
   them, then, with approval, `promote <v> --frames <https-evidence-url>`. The platform writes
   `verification.json` and points `latest` at the highest verified version.
7. Check the public manifest and a fresh launcher install, create and test.
   Test locally before a development InstaBox install; production E2B
   installs come last.

`pack --dry-run` allows a throwaway dirty version that cannot publish. Darwin
binaries are ad-hoc signed; archives are authenticated by minisign, not
notarization.

**Verification wire.** `promote` sends `POST <v>/verify` with
`{checksums, host, container, previews, frames}`: SHA256(SHA256SUMS), the
install receipts, the exact `looks-render.json` and the frame evidence URL,
whose presence attests review. [`release-publish.ts`](../scripts/release-publish.ts)
owns the request and response shapes.

**Private staging.** Paths are
`<base>/<version>/<full-commit>/<target>/<filename>`. PUT carries
`X-Content-SHA256`; repeating identical bytes succeeds, a different digest is
409. `pack.json`, uploaded last, marks completion. Each host writes only its
target. [`release-stage.ts`](../scripts/release-stage.ts) owns the file
allowlist.

**Release notes.** Notes come from conventional commit subjects since the
last release bump; there are no changelog fragments. `feat(og.member): summary`
adds a note, `fix: summary` a repair. A breaking change is
`type(og.member)!: change` with a one-line `BREAKING CHANGE: Write this
instead.` footer. Optional footers: `Simulation: changed`,
`Engine-Find: ["og.old"]`, `Engine-Codemod: {"kind":"rename","to":"og.new"}`
(the last two only on breaking commits). Other types are omitted; a malformed
breaking note fails `bump` with its commit ID. A landed commit is corrected,
never rewritten: `scripts/changelog-amendments.json` maps its full SHA to the
footer lines it lacked or replaces its own footer of that name (a wrapped
`BREAKING CHANGE:`). Bump needs complete Git history.
`bun scripts/changelog.ts notes [<version>]` renders Markdown (no version:
pending notes).
