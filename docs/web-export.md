# Web export

`og build` cooks, checks and bundles a game into `dist/`; `--publish` uses the
shipping engine, hashed filenames and PWA assets. It uploads nothing.
[`web-build.ts`](../packages/engine/src/node/web-build.ts) owns the
implementation and manifest types; command help lists the flags.

## Output layout

`index.html` starts `play.js` (the main-thread shell); `game.js` holds the game
and the engine Worker. Wasm, audio worklet, decoder Workers and `cooked/`
(manifest `cooked/bundle.ogb`) sit beside them. `og-build.json` indexes the
build: identities, entry and Worker names, probe members, isolation, asset and
content bases, modules, and every file with bytes and SHA-256. Read served
paths from it; never guess hashed names. Publish bundles get a 12-hex SHA-256
suffix; entry documents, manifest, service worker, icons and `cooked/` keep
stable names.

## Hosting

Serve HTTPS (loopback for development) and wasm as `application/wasm`. The
generated `_headers` carries COOP `same-origin`, COEP `require-corp`, CORP and
cache policy for static hosts; other hosts must apply the same. Hashed files can
be immutable; entry points must refresh. Cross-origin assets need CORS and CORP.
`origingame.runtime.json` declares isolation to the platform. Without isolation
the page runs the single-threaded engine. A CSP must allow same-origin scripts,
Workers and styles, `wasm-unsafe-eval`, and the configured remote origins
(remote engine modules in `connect-src`).

### Asset base

`--assets` or `publish.assets` serves engine and asset files from another base,
recorded in `og-build.json`. It must be an immutable build directory readable
with CORS; `index.html`, shell and service worker stay on the page's origin.

### Content base

`--content` or `publish.content` points at independently updated game catalogs.
Providers may replace it. The head is read no-store; manifests and blobs are
integrity-checked; the service worker does not precache it. Native runs take a
directory.

## Lanes

Publish carries a single-threaded and an atomics wasm. An isolated page loads
the lanes engine and its Worker pool; otherwise it runs serially with the same
results. [og-lanes](../crates/og-lanes/src/lib.rs) owns the parallelism contract.

## Variants

[`scripts/wasm-crates.txt`](../scripts/wasm-crates.txt) owns feature sets. All
variants support 2D and 3D. Publish removes tool-only probe members, field docs
and GPU timestamps.

| Variant | Where | Built with (og-host-web) |
|---|---|---|
| publish | `dist/web-publish/origin-engine*` | `--no-default-features --features publish` |
| lanes | `dist/web-publish/origin-engine-lanes*`, `snippets/` | `--no-default-features --features publish`, wasm atomics |
| dev | `dist/web/origin-engine*` | default features |

## Modules

Publish wasm is a primary module plus optional capability modules, built by
[`release-wasm.sh`](../scripts/release-wasm.sh); the generated
`wasm-modules.json` names and hashes them. Referenced modules preload during
boot; others load on first call, with the same simulation results. Releases
serve them under
`/downloads/engine/<version>/wasm/<variant>/<module>.<hash12>.wasm`
([release](release.md)). `--modules local` copies them into the build for
self-hosting; checkout builds always do. The service worker precaches the
needed modules.

## The shell

[`shell/page.ts`](../packages/engine/shell/page.ts) owns boot progress, canvas,
play gate, audio unlock, fullscreen, letterboxing, safe areas, pause and
recovery. Publish settings `loading` (`engine|game|page`) and `pipelines`
(`auto|sync|async|prewarm`) are in
[`web-build-settings.ts`](../packages/engine/src/node/web-build-settings.ts).
Publish adds `manifest.webmanifest` and `sw.js`; Stage previews register no
service worker. Game code stays in the Worker with no DOM or credentials.

## Player and Stage

The shell implements Player protocol 2: it sends `hello`, `loading`, `ready` on
the first drawn frame (or a boot timeout), `fail` before ready and `crash`
after; it handles `start`, `gesture`, `pause`, `resume`. It talks to a framing
Player at the page's own origin, over same-origin HTTP when top-level with
`window.__OG_GAME`, or to a same-origin Stage overlay; otherwise it runs alone.

### Platform services

The Worker queues platform calls; [`shell/platform.ts`](../packages/engine/shell/platform.ts)
maps them to the Player, and answers apply on tick boundaries. Only advertised
capabilities are available; anything else answers `unavailable`. The service
vocabulary is [`platform.rs`](../crates/og-api/api/platform.rs) and
[`services.rs`](../crates/og-runtime/src/host/platform/services.rs); `room.*`
follows the [room contract](design.md#28-platform-sdk-as-host-abi).

### Top-level HTTP

[`transport.ts`](../packages/engine/shell/transport.ts) POSTs to
`/__player/v2/<game>/<release>/{hello,call,report}` with `credentials: omit`
and a Bearer credential once held. Credentials stay in memory and never reach
game storage or reports. The host must preserve the reports' lifecycle, crash
and sample fields.

### Providers

[`provider.ts`](../packages/engine/src/provider.ts) owns `PlatformProvider`,
`RoomProvider` and `SessionProvider`. A page selects them with
`play({ provider })` or `window.__OG_PROVIDER`; a Player takes precedence.
`staticCatalog`, `relayRooms` (`og relay`; HTTPS pages need WSS),
`staticSession` and `tokenEndpoint` are the shipped ones.
[Design](design.md#28-platform-sdk-as-host-abi) owns the rules.

### The og-probe wire

[`shell/wire.ts`](../packages/engine/shell/wire.ts) answers only the configured
host window and origin (or an enabled in-page Stage) with the exact
`engineBuild`, and never posts to `*`. Publish keeps the player probe surface;
tool members answer `unsupported`, bad calls `refused`, faults `failed`.

## Source maps and telemetry

Publish source maps are written unlinked under `sourcemaps/`; a host removes
them before serving and stores them privately. `@origingame/engine/sourcemap`
(`mapStack`, `SourceMap`, `stackFrames`) resolves stacks against them.
[`telemetry.ts`](../packages/engine/shell/telemetry.ts) reports coarse device,
GPU, boot, frame and failure fields with no credentials, raw user agent or URL
paths; `telemetry: "off"` keeps only lifecycle reports.

## Development

`og dev --web` serves hot reload, recooking and the probe. Browser tests live
under `packages/engine/tests/web/`; GPU review is in [CI](ci.md#the-gpu-host).
