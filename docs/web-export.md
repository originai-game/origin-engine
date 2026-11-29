# Web export

`og build` cooks, checks and bundles a game into `dist/`; `--publish` uses the
shipping engine, hashed filenames and PWA assets. It does not upload anything.
The implementation and manifest types are in
[`web-build.ts`](../packages/engine/src/node/web-build.ts). Use command help
for build flags and checked `project.ts` publish settings.

## Output layout

The entry `index.html` starts `play.js`, the main-thread shell. `game.js`
contains the game and engine Worker; wasm glue/modules, audio worklet and
decoder Workers, Basis/AV1 support and `cooked/` are copied alongside it.
`cooked/bundle.ogb` is the runtime manifest; cook intermediates do not ship.
Streaming packs and lazy delivery bundles stay outside the boot dependency
closure. Raw author sources and design evidence are not export inputs unless
explicitly declared as assets.

`og-build.json` is the host's index: engine and game identity, entry, Worker,
wasm/lanes names, `names`, probe build/members, display, isolation, assets and
content bases, optional modules, streaming/delivery information, pruning,
source maps and the file list with bytes and SHA-256. Its `version` is a build
content hash, not a schema revision. Read its served paths, never guess hashed
names. The current interfaces and construction live in `web-build.ts`.

Publish bundles and decoder/engine files use a 12-hex SHA-256 filename suffix.
Entry documents, manifest, service worker, icons and cooked paths keep stable
names. A development build keeps plain bundle names.

## Hosting

Serve HTTPS (loopback is allowed for development), JavaScript with its proper
MIME type and wasm as `application/wasm`. `_headers` supplies the generated
static-host isolation and cache policy; other hosts must implement it.
Content-addressed files can be immutable; entry points must refresh.

Isolation uses COOP `same-origin`, COEP `require-corp` and CORP as emitted in
`_headers`. Cross-origin assets need CORS and appropriate CORP. A framing host
must allow cross-origin isolation when using lanes. `origingame.runtime.json`
declares isolation to the platform; its platform-owned shape is separate from
the engine ABI. Without isolation the page uses the single-threaded engine.

The export uses external scripts and styles, with no blob Worker required.
A strict CSP permits same-origin scripts, Workers and styles, `wasm-unsafe-eval`
for wasm, and every configured remote origin in the applicable directives.
Allow remote engine modules in `connect-src`. Respect the generated headers
and the actual assets/content origins, rather than copying an unrelated CSP.

### Asset base

`--assets` or `publish.assets` places engine/asset fetches under the specified
base. `og-build.json` records its base and origin. It must be an immutable
build directory with CORS reads from the page. `index.html`, shell and service
worker remain the page's entry surface. URL validation and the exact copied
file set are owned by `web-build.ts`.

### Content base

`--content` or `publish.content` configures independently updated game catalogs,
not the build's asset base. Providers may replace it. `catalog.head` reads a
no-store head; manifests and blobs are integrity-checked. The service worker
does not precache this mutable content. Native runs take a directory instead.

## Lanes

The publish export can carry both single-threaded and atomics-enabled wasm.
An isolated page downloads the lanes engine and starts its Worker pool;
otherwise it runs serially. TypeScript systems remain on one engine thread
and lane results are applied in order. [og-lanes](../crates/og-lanes/README.md)
owns the native settings and deterministic parallelism contract.

## Variants

`dist/web/` is the development host. `dist/web-publish/` contains the publish
single-threaded and lanes hosts. Both support 2D and 3D; the cooked profile
chooses a world's initial physics profile, not a different API or executable.
Publish removes tool-only probe members, field docs and GPU timestamps.
[`scripts/wasm-crates.txt`](../scripts/wasm-crates.txt) owns feature sets.

| Variant | Where | Built with (og-host-web) |
|---|---|---|
| publish | `dist/web-publish/origin-engine*` | `--no-default-features --features publish` |
| lanes | `dist/web-publish/origin-engine-lanes*`, `snippets/` | `--no-default-features --features publish`, wasm atomics |
| dev | `dist/web/origin-engine*` | default features |

## Modules

Publish wasm is split into a primary module and optional capabilities, built by
[`release-wasm.sh`](../scripts/release-wasm.sh). The generated `wasm-modules.json`
manifest is the source of names and hashes. Referenced modules preload during
boot/content preparation; others load synchronously on first call. Timing of
delivery does not change simulation results. Lanes Workers instantiate the
same modules against shared memory.

Releases serve modules once per version under
`/downloads/engine/<version>/wasm/<variant>/<module>.<hash12>.wasm`, with wasm
MIME, CORS and CORP. `og-build.json` records the base, origin and referenced
set. `--modules local` copies all modules for self-hosting/offline use; checkout
builds use local modules. The service worker precaches the selected variant's
needed modules and caches later CDN fetches. See [release](release.md).

## The shell

[`shell/page.ts`](../packages/engine/shell/page.ts) owns boot progress, canvas,
play gate, audio unlock, fullscreen/wake lock, letterboxing, safe areas,
pause/resume and recovery UI. `loading: engine|game|page` selects who presents
loading; `og.loading` reports progress/completion. `pipelines` selects
auto/sync/async/prewarm compilation; auto chooses from device capabilities.
Settings and defaults are the checked publish declaration, not a second set
of page configuration rules.

A publish build includes `manifest.webmanifest` and `sw.js`. The service worker
caches the build by content identity; a Stage in-page preview registers none.
Game code stays in the Worker and never receives a DOM, cookie or credential.

## Player and Stage

The engine implements its side of Player protocol 2. This describes the shell's
requirements, not whether a particular platform deployment implements them.

The shell sends `hello`, byte-progress `loading`, then `ready` on a drawn frame
(with a boot timeout for a game that draws none), `fail` before readiness and
`crash` after it. It handles `start`, `gesture`, `pause`, `resume`. A framing
Player is contacted only at the page's own origin. A top-level page carrying
`window.__OG_GAME` uses same-origin HTTP. A Stage page whose
`__OG_STAGE_HOST__` is its own origin can speak to an overlay in that window;
otherwise the page runs alone. Player wait time is bounded; unavailable Stage
storage is in-memory for that load, never persisted as an account save.

### Platform services

The Worker queues platform calls; the page maps them through
[`shell/platform.ts`](../packages/engine/shell/platform.ts). Answers and notices
are applied on tick boundaries. A Player's advertised capabilities decide which
methods are available; each `call` is matched by ID to its `result`.

- `store.get/set/list` carry keys and mutation revisions; a conflict preserves
  the current revision. Save-only Players store the document through
  `save.get/read` and `save.set` with the save revision.
- Leaderboard calls map the Player's `sort`/`top` to engine `order`/`entries`.
- Purchase, ad, achievement, identity, friends, invite and share calls pass
  through only when advertised; otherwise they are `unavailable`, not local
  payment simulations. The service vocabulary and result shapes are owned by
  [`platform.rs`](../crates/og-api/api/platform.rs) and the runtime's
  [`services.rs`](../crates/og-runtime/src/host/platform/services.rs).
- OriginGame's `point.award` and `ai.mark` are host extensions.
- `room.*` carries the [room contract](design.md#28-platform-sdk-as-host-abi).
- Numeric Player timestamps supply the host clock; absent them, the browser
  supplies it. This does not authorize wall-clock simulation.

### Top-level HTTP

[`transport.ts`](../packages/engine/shell/transport.ts) POSTs to
`/__player/v2/<game>/<release>/{hello,call,report}` on the play origin, with
`credentials: omit` and a Bearer credential once one is held. The hand-off code
is removed from the fragment before use and redeemed in the hello body only.
Account credentials stay in memory; guest storage and the outbox follow the
transport's game-scoped keys. Credentials never enter game storage or reports.
Only eligible unconditional save/score failures queue for retry; conditional
store writes do not. Report batching, size limits and retry/drop status handling
are implemented by this transport. The host must accept and preserve its
lifecycle, crash, sample and end fields, including `pagehide` reports.

### Providers

[`provider.ts`](../packages/engine/src/provider.ts) owns `PlatformProvider`,
`RoomProvider`, `SessionProvider`, calls, answers and notices, with no format
revision. The hosting page selects them through `play({ provider })` or
`window.__OG_PROVIDER` before the generated shell starts. The Player takes
precedence; absent a Player, providers replace local storage/no-room defaults.
Published local providers cannot simulate paid services.

`staticCatalog` supplies a content base/head, `relayRooms` connects to `og relay`
(HTTPS pages need WSS, normally a TLS proxy), and `staticSession` or
`tokenEndpoint` supplies shared-world endpoints and tokens. The provider owns
credentials. [Design](design.md#28-platform-sdk-as-host-abi) owns these rules.

### The og-probe wire

[`shell/wire.ts`](../packages/engine/shell/wire.ts) answers only the configured
host window/origin (or explicitly enabled in-page Stage) and exact
`engineBuild`. It never posts to `*`. Other origins, sources and build identities
are ignored. Calls cross asynchronously to the Worker. Publish retains only
the player probe surface; unsupported tool members return `unsupported`.
Bad parameters/refusals are `refused`, faults `failed`. Capture uses engine
readback and does not upscale; recording is bounded and single-flight.
The current envelope/methods are the source types, not a numbered wire format.

## Source maps and telemetry

Development maps are linked beside bundles. Publish maps are unlinked under
`sourcemaps/`, excluded from build file hashes and offline precaching. A host
must remove them before serving and store them privately by `sourcemaps.build`.
`@origingame/engine/sourcemap` provides `mapStack`, `SourceMap` and `stackFrames`
without I/O; use the stored maps to display source locations.

[`telemetry.ts`](../packages/engine/shell/telemetry.ts) owns coarse browser,
device, GPU, boot stages, frame bins, memory and load-failure fields. The shell
uses the engine's GPU report, not another adapter. Reports exclude credentials,
raw user-agent strings, driver descriptions and full URL paths. `telemetry:
"off"` disables field measurements while preserving protocol lifecycle reports.
The platform must preserve optional crash/sample fields rather than rejecting
the whole report; accepting a report is not proof of symbolication.

## Development and verification

`og dev --web` serves hot reload, recooking and the probe. Browser tests under
`tests/web/` cover export, Player, wire and device behavior. Software WebGPU
checks functionality only; [CI](ci.md#the-gpu-host) owns GPU quality and timing.
Release archives and install tests are specified in [release](release.md).
