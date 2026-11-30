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
| `<version>/verification.json` | platform-owned receipt binding host/container installs, previews and reviewed GPU frames to SHA256(SHA256SUMS) |
| `<version>/SHA256SUMS`, `SHA256SUMS.minisig` | signed file list covering the public release |
| `<version>/install.sh`, `install.ps1` | this version's launcher installers |
| `latest/manifest.json`, root installers | newest verified version, no-cache; publication alone never moves them |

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
`og create`, `og upgrade`, and `og engine install|list|path|prune` are the public
entry points; command help owns their options.

**Project identity.** `og-project.json` alone marks a project. Its current
shape is `{engine}`: a concrete `x.y.z` version. Unknown fields and invalid
types fail. There is no project format revision or TS-derived pin copy.
`project.ts` supplies checked configuration and solely owns the required name,
optional look and optional UI ([design](design.md) §2.5).
Cook/run/test/build read the pin; only explicit edits/upgrades change it.

**Command results.** Every command's `--json` stdout is NDJSON: one JSON
object per line, with a terminal object containing `ok: boolean`. Human
diagnostics go to stderr. Consumers must accept progress objects before the
terminal result; `packages/knowledge/scripts/project-output.ts` supplies
`readOgJson`. `og inspect project --json` returns the current checked snapshot
`{engine, input, startup, publish, dependencies, ok}`; author name/look/UI are
inside `input`, not duplicated at the top level. `og inspect i18n --tables
--json` supplies checked localization tables. These are the only current
project and localization entry points; `og create` is the creation command.
`og test` reports aggregate unchecked checks as `uncheckedCount`; per-playtest
`unchecked` is the list of unchecked files, not an aggregate alias.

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

Native release builds keep fixed `release` codegen (opt-level 3, thin LTO,
one codegen unit, no incremental compilation, four frontend threads);
`OG_RELEASE=1 sh packages/engine/scripts/build.sh` packages those binaries.
Shipping wasm uses the fixed `wasm` profile and `og-repro-rustc` path/identity
normalization, so its bytes do not depend on the build host's core count.
Only job scheduling scales with the host. The separate `perf` profile is for
timings and L4 references, never a shipping archive; see
[build resources](ci.md#resources-and-evidence).

1. Run `release.sh check`; `release.sh bump` selects the next version from
   commit notes: breaking bumps minor, otherwise patch. Empty history
   starts at `0.1.0`; nobody supplies a version. `bun scripts/release-bump.ts
   --next` previews the choice without writing. Bump generates the changelog and
   writes all version inputs. Commit the bump separately before landing more
   changes, and record the full revision; every host packs that exact clean commit.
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
   and `looks-render.json` to the orb. Run `archive <v>` and `sign <v>`.
5. Only with release approval, run `publish <v>` with
   `OG_PLATFORM_ENGINE_UPLOAD_TOKEN`. It refuses dirty packs, missing targets,
   invalid signatures, changed inputs and absent previews. The platform rechecks
   digests/signatures and refuses different bytes at an existing version. This
   publishes a pinnable version without promoting `latest`.
6. Run `verify <v>` for host and container installs from the exact archives.
   Capture and inspect native Vulkan and WebGPU frames on a real GPU, then run
   `promote <v> --frames <https-evidence-url>` with explicit release approval.
   It verifies signed sums and submits install receipts, the preview record and
   frame-review evidence to `POST <v>/verify` using the publication bearer.
   The platform writes `verification.json` bound to SHA256(SHA256SUMS) and
   selects `latest` from versions with receipts only; an older unverified
   pointer cannot block it. Verification is a fact, not a version kind.
7. At the numbering reset, switch and accept the platform pin to verified
   `0.1.0`, then obtain the coordinator's explicit deletion authorization.
   The platform operator removes retired downloads and purges the CDN using
   the guarded procedure below. Never delete before pin acceptance.
8. Verify the public manifest and a fresh launcher install, creation and test.
   Test locally before a development InstaBox install; production E2B installs
   come last. `verify --instabox` is the optional billed sandbox integration run.

`pack --dry-run` allows a throwaway dirty version; its records cannot publish.
Darwin binaries are ad-hoc signed; archive
authentication is minisign, not Apple notarization.

**Verification wire.** `POST <v>/verify` accepts
`{checksums, host, container, previews, frames}`. `checksums` is the SHA-256
of the immutable signed file list. Each install receipt is
`{at, platform, source: "archives"}`; `at` is UTC ISO time, host `platform` is
`linux-x64`, `darwin-arm64` or `win32-x64`, container is `linux-x64 (container)`.
`previews` is the exact `looks-render.json` record:
`{engine, revision, dirty: false, tier: "vulkan", og, addon, previews}`;
`og`/`addon` are Linux binary SHA-256s and the inner `previews` maps relative
paths to `{sha256, size}`. `frames` is `{at, evidence}` with a UTC ISO time and
an HTTPS URL to inspected Vulkan and WebGPU GPU captures. Supplying it attests
review; an install test cannot claim frame approval automatically.
The response is `{version, verified: true, latest, verification}`; the public
receipt adds `version`, `revision` and Portal's UTC `verifiedAt` to the submitted
five fields. `latest` selects the numeric maximum among verified versions.

**Retired downloads.** The platform owns the serving filesystem
`/srv/origin-state/downloads/engine` on `ovh` through Portal's
`DESKTOP_RELEASE_DIR`; it is not the configured `originai-downloads` S3 bucket.
The engine's `OG_PLATFORM_ENGINE_UPLOAD_TOKEN` matches Portal's
`PORTAL_ENGINE_UPLOAD_TOKEN` and permits upload/verify, not deletion. Host
secrets stay in `/etc/origin-portal/secrets.env`, loaded through
`/etc/originai-production/portal-cas/portal.env`; cleanup requires the
platform operator's authorized host access, not a builder credential.
After publication, verification/promotion and accepted platform pin, record the
version, full revision, SHA256(SHA256SUMS), verification receipt and platform
acceptance. The coordinator explicitly authorizes deletion of those identities.
On `ssh ovh`, inventory direct children with `lstat` and review an exact legacy
directory/staging allowlist; unknown entries abort. Preserve `0.1.0`, its staging
directory, every verified release and `.proof-staging`. Revalidate the retained
signed sums, hashes and receipt identity before removing only reviewed children,
without following symlinks. No wildcard deletion, parent removal or quarantine.
Remove obsolete physical `latest/` and root installers only after both Portal
replicas serve verified-selection aliases. Save the deletion/retention receipt.

The authenticated AWS operator then runs `aws cloudfront create-invalidation
--distribution-id E3RNTY8VH6S9GK --paths '/downloads/engine/*'` and
`aws cloudfront wait invalidation-completed --distribution-id E3RNTY8VH6S9GK
--id <returned-ID>`. Recheck topology at execution: mainland Nginx currently
excludes `/downloads` from caches; EdgeOne's `.net` service is unrelated. If
another downloads cache exists, stop and add its owner's purge. Re-fetch origin,
public apex and CloudFront URLs without cache-bypass queries: retired samples
must return 404; retained manifests, sums, signatures, archives, previews, wasm,
verification and installer aliases must match `0.1.0`. Browser caches cannot be
remotely cleared; stale bytes must fail signed checksums. Record purge completion
and rechecks, reporting partial failures. The platform owns the detailed
[guarded cleanup procedure](https://ampcode.com/artifacts/ts-platform-cutover-dea02de1-e71c-45c7-8e36-fbbdd7ab25d2).

**Private staging.** PUT/GET paths are
`<base>/<version>/<full-commit>/<target>/<filename>`, with no redirects or public
URLs. PUT includes `X-Content-SHA256`; identical repeated bytes succeed and a
different digest at an existing key is 409. `pack.json` is the last upload and
completion marker, naming identity, dirty state, elapsed time and every file's
digest/size. The orb can read the version/commit prefix; each host can write
only its own target. [`release-stage.ts`](../scripts/release-stage.ts) owns the
exact file allowlist. Signing and promotion are not staging operations.

**Generated API payload.** `packages/engine/scripts/build.sh` generates API
types, records, bindings, wiki, presets and catalogues before packaging. These
outputs are ignored by Git; the released engine still carries `types/` and
`knowledge/wiki/` at the contract paths in §2. A release builds them from its
own sources rather than trusting a previous checkout's generated copies.

**Changelog.** Record game-visible changes in conventional commit subjects:
`feat(og.member): summary` adds a note, `fix: summary` records a repair; scope is
optional for nonbreaking notes. A breaking subject uses `type(og.member)!:
change` and a one-line `BREAKING CHANGE: Write this instead.` body footer.
The scope becomes `member`, the subject summary becomes `change`, and the
footer becomes `fix` in the unchanged package JSON contract. Breaking commits
appear only in the breaking list. Optional one-line footers are
`Simulation: changed` (default unchanged), `Engine-Find: ["og.old"]` and
`Engine-Codemod: {"kind":"rename","to":"og.new"}`; the last two are breaking
metadata. Malformed breaking notes fail release with their commit ID, not an
author gate. Other commit types are omitted from notes.

`release.sh bump` collects commits reachable since the latest first-parent
commit touching `packages/engine/changelog.json`, including newly merged side
branches, then writes the existing JSON entry format. Only generated release
bumps change that file; commit each bump on its own. Complete Git history and
a committed checkpoint are required. The preserved `unreleased` notes are
included in the next release. `bun scripts/changelog.ts notes [<version>]`
renders Markdown; no version previews pending notes without writing. There
are no fragments or fold/check commands. Exact engine build identity pins
engine-owned saves and handshakes independently of the product version.
