# Release: signed archives at /downloads/engine

## 1. Distribution and installation

The engine releases signed archives at
`https://origingame.ai/downloads/engine/<version>/`, not npm or GitHub releases.
A version is a release `x.y.z` or dev build `dev.<YYYYMMDD>.<n>`. Targets are
`x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`.

| Path under the downloads base | Contract |
|---|---|
| `<version>/origin-engine-<version>-<target>.tar.gz` | immutable target install |
| `<version>/vfx/<pack>.tar.gz` | immutable downloadable pack, not in target installs |
| `<version>/wasm/<variant>/<module>.<hash12>.wasm` | split modules, wasm MIME with CORS/CORP |
| `<version>/looks/catalogue.json`, `previews/…`, `creation.json` | catalogue, engine-rendered previews and creation document |
| `<version>/manifest.json` | version, revision, channel, target URLs/digests/sizes, VFX and optional creation/look metadata |
| `<version>/SHA256SUMS`, `SHA256SUMS.minisig` | signed file list covering the public release |
| `<version>/install.sh`, `install.ps1` | this version's launcher installers |
| `latest/manifest.json`, root installers | newest release, no-cache; dev publication does not move latest |

[`release-dist.ts`](../scripts/release-dist.ts) owns exact manifest fields,
archive layout and allowlists. The dist contains `origin-engine.json`, `bin/og`,
`engine/`, `create/`, `design/` and the target's checker. It runs unpacked with
Bun, no npm install or Rust toolchain.

**Release key.** The minisign public key is pinned by the launcher, VFX
installer and platform:

```text
untrusted comment: minisign public key F6CC11AC12997D89
RWSJfZkSrBHM9kOnWQNC0WoGXEFI+9NMCj8+Wy6WJDkYl9pgPGkoCoxt
```

`OG_ENGINE_MINISIGN_KEY` is secret. Only the coordinator orb signs; packing
hosts receive neither this key nor the publish token. Key rotation requires
updating every consumer's pin.

**Launcher.** Installers put `og` under `~/.origin/bin/`. It reads the concrete
`og-project.json` engine pin without evaluating TS, verifies signed checksums,
downloads to a temporary directory and atomically installs under
`$ORIGIN_ENGINE_CACHE/engines/<version>/<target>/` (default cache
`~/.cache/origin-engine`). It runs that version with `OG_ENGINE_PACKAGE` set
and maintains the project's ignored engine package link. Installs are immutable.
`og new`, `og upgrade`, and `og engine install|list|path|prune` are the public
entry points; command help owns their options.

**Project identity.** `og-project.json` alone marks a project. Its current
shape is `{engine, name, look?}`: concrete release/dev version, nonempty name,
optional preset string or `{$ogRef: content ID}`. Unknown fields and invalid
types fail. There is no project format revision or TS-derived identity copy.
`project.ts` supplies checked configuration, not name/engine/look authority.
Cook/run/test/build read identity; only explicit edits/upgrades change the pin.

**Install events.** `og engine install --json` emits JSON Lines on stdout.
Commands that first install their pin emit the same progress before their own
JSON output. Nonterminal stderr gets events without `--json`; terminals get
prose. The ordered progress vocabulary is:

| Event | Fields |
|---|---|
| `resolve` | concrete `version`, `target` |
| `download` | `bytes`, `total` or null |
| `retry` | `attempt`, `max`, `reason`, `delayMs` |
| `verify`, `unpack` | progress stage |
| `installed` | `version`, `path`, `cached` |
| `error` | `code`, `message`, `retryable`; exits 1 |

Network/checksum failures retry with bounded backoff and resumable temporary
downloads; signatures and project errors do not. Invalid metadata is
`project_metadata_invalid`; an absent/invalid pin is `no_pin`, without a latest
lookup. Explicit version installs do not require a valid current project.
[`packages/launcher/og.ts`](../packages/launcher/og.ts) owns error codes and
retry settings.

**Optional data.** Motion weights are pinned by `engine/motion.json`, fetched
only by cooks using motion, SHA-256 verified in the shared cache and never
written into an install. Private named wasm symbols are retained separately
for offline symbolication; public wasm removes only its optional name section.
`release.sh publish` verifies and stores symbols privately, not in public sums.

## 2. Package contents

The engine package carries runtime/API, shell, UI, web hosts, bundled extensions
and `knowledge/` (wiki, looks, checked presets, scaffold metadata). The create
package carries the skeleton and creation contracts. The knowledge platform
payload is defined by [`knowledge.json`](../packages/knowledge/knowledge.json),
not an implicit copy of repository docs. It mounts the scaffold and VFX catalogue;
the engine ships no skills or author guides. [Knowledge](../packages/knowledge/README.md)
owns validation and mounting.

Look and UI previews must be rendered by the exact packed engine on a real GPU.
`release.sh previews` reads every slot of the packed creation document and
records version, commit, renderer and file digests in `looks-render.json`.
Archive/publish checks that record; checkout preview images cannot substitute.

## 3. Release procedure

The header of [`scripts/release.sh`](../scripts/release.sh) lists every verb.
Use [CI](ci.md#toolchain)'s toolchain. Publication is an explicit outward action,
never part of a gate. Staging is private transport, not publication.

1. Run `release.sh check`; choose the next patch unless the owner names a new
   minor. `release.sh bump <v>` folds changelog fragments and writes all version
   inputs. Commit them and record the full revision; every host packs that
   exact clean commit.
2. Pack concurrently on each target's own host: orb `pack --target linux-x64`
   (zig/glibc 2.31, wasm and common packages), Mac satellite
   `pack --target darwin-arm64`, studio-win Git Bash
   `pack --target win32-x64` (native only). The Mac needs Git metadata at the
   packed revision, seeded from a bundle when mirroring lacks `.git`.
3. Each host runs `stage push --version <v> --revision <sha> --target <target>`
   using `OG_ENGINE_STAGING_URL` and its target-scoped `OG_ENGINE_STAGING_TOKEN`.
   The orb runs the matching `stage pull`, validating identities and digests.
4. Check packed preview slots with `previews <v> --check`; draw shipping slots
   on the [GPU host](ci.md#the-gpu-host) with `previews <v>`, returning previews
   and `looks-render.json` to the orb. Run `archive <v>`, `verify <v>` and
   `sign <v>`. Verification uses host and container installs from the archives.
5. Only with release approval, run `publish <v>` with
   `OG_PLATFORM_ENGINE_UPLOAD_TOKEN`. It refuses dirty packs, missing targets,
   invalid signatures, changed inputs, absent previews and missing verification
   (dev builds have their explicit verification exception). The platform
   rechecks digests/signatures and refuses different bytes at an existing version.
6. Verify the public manifest and a fresh launcher install, creation and test.
   Test locally before a development InstaBox install; production E2B installs
   come last. `verify --instabox` is the optional billed sandbox integration run.

`pack --dry-run` allows a throwaway dirty version; its records cannot publish.
The `dev` verb publishes, so it is not a dry-run command. A shippable dev build
needs committed version inputs. Darwin binaries are ad-hoc signed; archive
authentication is minisign, not Apple notarization.

**Private staging.** PUT/GET paths are
`<base>/<version>/<full-commit>/<target>/<filename>`, with no redirects or public
URLs. PUT includes `X-Content-SHA256`; identical repeated bytes succeed and a
different digest at an existing key is 409. `pack.json` is the last upload and
completion marker, naming identity, dirty state, elapsed time and every file's
digest/size. The orb can read the version/commit prefix; each host can write
only its own target. [`release-stage.ts`](../scripts/release-stage.ts) owns the
exact file allowlist. Signing and promotion are not staging operations.

**Changelog.** Every game-visible change adds an unreleased JSON fragment;
breaking entries name `member`, `change`, `fix` and optional search/codemod data.
`bun scripts/changelog.ts check` validates them. `release.sh fold` and `bump`
alone assemble the package changelog and generated notes. Do not hand-edit
`packages/engine/changelog.json`. Exact engine build identity pins engine-owned
saves and handshakes, independently of the product version.
