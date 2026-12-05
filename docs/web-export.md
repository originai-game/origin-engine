# Web export

`og build` bundles a game into `dist/` and uploads nothing.
[`web-build.ts`](../packages/engine/src/node/web-build.ts) owns the build and
its manifest types; command help lists the flags.

## Output layout

`og-build.json` indexes every served file with its hash: read paths from it,
never guess hashed names.

## Hosting

Serve HTTPS with the generated `_headers` (COOP, COEP, CORP, cache policy);
other hosts must apply the same. Without isolation the page runs the
single-threaded engine.

### Asset base

An asset base must be an immutable, CORS-readable build directory; entry
documents and the service worker stay on the page's origin.

### Content base

Content is updated independently of the build and integrity-checked; never
precache it.

## Lanes

Isolated pages run the atomics engine; results equal the serial engine's
([og-lanes](../crates/og-lanes/src/lib.rs)).

## Variants

[`scripts/wasm-crates.txt`](../scripts/wasm-crates.txt) owns the feature sets
of publish, lanes and dev.

## Modules

Optional capability modules load on first use with the same simulation
results ([`release-wasm.sh`](../scripts/release-wasm.sh), `wasm-modules.json`).

## The shell

[`shell/page.ts`](../packages/engine/shell/page.ts) owns the page; game code
stays in the Worker with no DOM or credentials. Settings are in
[`web-build-settings.ts`](../packages/engine/src/node/web-build-settings.ts).

## Player and Stage

The shell speaks the Player protocol to a same-origin Player or Stage, or
runs alone.

### Platform services

[`shell/platform.ts`](../packages/engine/shell/platform.ts) maps platform calls
to the Player; unadvertised capabilities answer `unavailable`
([room contract](design.md#28-platform-sdk-as-host-abi)).

### Top-level HTTP

[`transport.ts`](../packages/engine/shell/transport.ts): credentials stay in
memory and never reach game storage or reports.

### Providers

[`provider.ts`](../packages/engine/src/provider.ts) owns them; a Player takes
precedence ([design](design.md#28-platform-sdk-as-host-abi)).

### The og-probe wire

[`shell/wire.ts`](../packages/engine/shell/wire.ts) answers only the configured
host and never posts to `*`.

## Source maps and telemetry

Source maps are written unlinked; hosts store them privately.
[`telemetry.ts`](../packages/engine/shell/telemetry.ts) reports no
credentials, raw user agent or URL paths.

## Development

`og dev --web`; browser tests are under `packages/engine/tests/web/`; GPU
review is in [CI](ci.md#the-gpu-host).
