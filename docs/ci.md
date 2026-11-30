# Build and verification

## Toolchain

Run `.agents/setup` for checkout prerequisites and pinned assets;
`scripts/install-tools.sh [--dev | --web | --release]` installs the tools
(`--dev` installs only the daily native loop; default is `--release`). Pins
belong in their source files; this table locates them.

| Tool | Version | Authority |
|---|---|---|
| Rust | nightly-2026-11-05 | `rust-toolchain.toml` |
| bun | 1.4.5 | `BUN_VERSION` in `scripts/install-tools.sh` |
| bun-types (vendored) | 1.4.5 | `packages/engine/vendor/bun-types/test.d.ts` |
| tsrs | 7.1.0-beta.tsrs5 | `scripts/install-tools.sh`, `packages/engine/package.json` |
| tsgo fallback | 7.0.2 | `crates/og-cli/src/commands/check.rs` |
| wgpu / naga | pinned wgpu-flash commit | workspace `Cargo.toml` `[patch.crates-io]` |

Other native, wasm, signing and packing tool versions and digests are in
`scripts/install-tools.sh` and crate manifests. Linux builds need ALSA and
udev headers and mold. Windows uses the MSVC target, Visual Studio C++/ATL
libraries and rust-lld, not the GNU target. Browser tests use Chrome for Testing
(`CHROME` overrides discovery). Safari needs Remote Automation enabled.

Native runtime loading and JSX bundling require an addon built from the exact
same engine sources as `og` (or the TypeScript package when called directly).
Rebuild both with `RUSTC_WRAPPER= OG_GATE=1 sh packages/engine/scripts/build.sh
--native`; rebuilding `og` alone leaves the addon stale. A mismatch is refused
before any ABI payload is interpreted, with the matching rebuild command.

Web loading checks the wasm's exact build identity before binding its ABI or
starting a lanes pool. Cross-host tests inspect the compiled wasm, including
publish, and skip missing or stale hosts with the rebuild command; an
environment flag or matching export names alone cannot establish freshness.
Rebuild development hosts with `RUSTC_WRAPPER= scripts/check.sh full --only
web-ready`. For publish and lanes, run `RUSTC_WRAPPER= bash
scripts/release-wasm.sh --development`, then `RUSTC_WRAPPER= OG_GATE=1 sh
packages/engine/scripts/build.sh`.

## Lanes

The local gate is [`scripts/check.sh`](../scripts/check.sh), not GitHub CI.
Its DAG and exact step sets are in
[`scripts/gate/run.ts`](../scripts/gate/run.ts); commands are in
[`scripts/gate/commands.sh`](../scripts/gate/commands.sh).

```sh
scripts/check.sh
scripts/check.sh full --all
scripts/check.sh --only rust-cpu
scripts/check.sh --list
```

`scripts/check.sh` is the author handoff command (`quick`, also used by
`scripts/land.sh`). It generates the API build inputs, applies workspace
formatting with `cargo fmt`, then runs `cargo clippy --locked --workspace --all-targets -- -D
warnings` and the three engine TS configs with `tsrs`. Clippy includes Rust
typechecking; there is no separate native `cargo check`, formatting check,
changelog check or generated-file drift check. Review formatting edits before
committing. Rust compilation uses Cargo's incremental cache.

`scripts/check.sh full --all` is the periodic main-branch gate, not a per-head
wait. It adds native CPU/GPU tests, script/package and engine Bun tests,
functional wasm builds (including publish and atomics/lanes variants),
cross-host `bun-web`, fixtures, showcases, preview cook/run smoke tests,
browsers and wasm shape determinism. `wasm-check` covers the web-only test
crate not built by the runtime wasm build; a separate lanes check would repeat
the all-variant build's typechecking. API surface tests run once with the
native Bun suite. Web references, Safari and checker conformance remain
explicit steps. Run a relevant targeted test when changing behavior; ordinary
heads do not run the full gate. Landing policy is in
[AGENTS.md](../AGENTS.md#streams-and-landing).

`--all` forces checks despite passing input snapshots. Never touch or delete
`target/og-gate/` to force a run. `--resume RUN_ID` can reuse validated receipts
from a matching run; repeat the same selection. `OG_GATE_SKIP` names explicit
skips, reported as not run, never passed. Landing permits no skips.

### Test binaries

One Cargo target directory belongs to each checkout. Never set a private
`CARGO_TARGET_DIR` or delete `target/`; use `cargo clean -p` or
`scripts/clean-targets.sh`. Tests use already-built `og` via
`CARGO_BIN_EXE_og` or `packages/engine/tests/support/og-bin.ts`, never invoke Cargo themselves.
API declarations, records, host bindings and wiki are ignored build outputs,
not committed copies. `scripts/gen-api.sh` bootstraps Rust and TS inputs without
building an engine host; `packages/engine/scripts/build.sh` produces the
complete API package with `og api gen`. Release packaging keeps the same
`types/` and `knowledge/wiki/` paths. Token/pack
generation is owned by the [design package](../packages/design/README.md).
Source-derived build identities live in leaf crate `og-build-id` (linked only
by `og-cli` and the hosts), so edits do not invalidate `og-core`.

## Resources and evidence

The gate owns admission and locks through `scripts/lock.sh`. Source that file
for other GPU callers; do not duplicate its locking. `OG_GATE_JOBS` bounds
concurrent steps (default 4, with at most one heavy Cargo step active at a
time). Gate, package, wasm and tool-install entry points use
`scripts/build-env.ts`: affinity and cgroup CPU/memory limits size Cargo jobs;
development frontend threads and codegen units use the available cores.
Concurrent gates share that budget; independent wasm graphs divide its jobs,
and wasm splitting divides Binaryen's cores among its workers.
`OG_GATE_THREADS` overrides gate jobs, `CARGO_BUILD_JOBS` standalone jobs.
Release, shipping wasm and perf retain fixed codegen and frontend flags (four
threads except shipping lanes/AV1's existing overrides); only crate jobs scale.
Bare Cargo retains fixed defaults; source the exports
from `bun scripts/build-env.ts native` for machine-sized dev/check builds. GPU
slots are GiB memory credits, not test counts; undeclared work reserves the
whole adapter. `OG_GPU_SLOTS` overrides capacity. Hosts without a memory query
need a measured usable budget; the fallback is one credit. Timing runs reserve
the adapter.

Logs and reports are under `target/evidence/gate/runs/<timestamp>-<pid>/`
(`OG_EVIDENCE_DIR` overrides the evidence root). `timings.json` separates
resource wait and command wall time. Cancelled, skipped and unchecked runs are
not passes. Preserve pipeline exit status with `set -o pipefail` when using tee.

`OG_RENDERER=none` exercises simulation without a renderer. `og test` defaults
to hardware: software-only machines leave frames unchecked. Explicit software
rendering is functional debugging, not GPU verification. `--require-checked`
rejects unchecked playtest checks. Rust GPU tests (`tests/gpu.rs`) never run
on a software rasterizer: without a hardware adapter they are skipped.

## The GPU host

Use the workspace Colab or Modal GPU plugin. Any hardware Vulkan GPU, of any vendor, or Mac Metal
can support frame-quality review; timings and recorded reference frames come
only from an NVIDIA L4 and name that adapter. GPU jobs run captures and
measurements, not a second full gate. Lavapipe is unchecked. SwiftShader can
check browser functionality but cannot establish frame quality or timing.

WebGPU is verified like Vulkan: `og test --host web --capture` runs the
shipped Worker and wasm under Node with Dawn on the same GPU. A rendering or
look head shows frames from both backends, and timings report both.
One headless replay takes all of a script's shots, each at its own tick with
an optional `dump_ui`. Its initial commands use the native probe's script
actions, including input, in their given order at tick zero; a zero-time
frame pumps them after startup and before tick-zero recorded inputs or shots,
without consuming a simulation tick. It owns its Worker and Dawn lifetime:
it writes every shot before stopping the run, settles pipeline compilation,
drains submitted GPU work, and closes the devices before returning. Capture
wrappers await that replay and let Node exit naturally.

Frames are judged by what they show: no black, blank, clipped or lost detail.
A moved reference does not block landing on pixel difference. Review actual
captures; never record a broken frame. `scripts/final-l4-pass.sh` bundles and
runs a batch GPU review; its help and sources own the sections and outputs.

## Reference frames

`crates/og-tests/references/vulkan/` is the native recording set; WebGPU
(Dawn on the L4) records its own set beside it. Other backends use the
Vulkan set unless a backend-specific reference records an intentional
difference. Metal has no permanent reference set. The harness writes actual and diff PNGs
for review; tolerances and comparison diagnostics are implemented by
`og_tests::compare` and the browser harnesses, not quality acceptance rules.

On the L4, `OG_GFX_CAPTURE=1` (or a scene list) and `OG_UI_CAPTURE=1` record
their suites. Record twice to check stability. Pin and upload the changed
assets, then commit manifests in a batch with what the frames now show.
`scripts/perf.sh` runs explicit serial performance checks; do not use a
software adapter for a baseline.

Timings and recorded L4 references use the fixed `perf` profile (opt-level 3,
thin LTO, one codegen unit, no incremental compilation), separate from the
shipping `release` profile. Build hosts with `OG_PERF=1 sh
packages/engine/scripts/build.sh` (`--native` omits wasm). GPU capture accepts
any source-identity-matching profile for quality review; timing intent requires
`profile: "perf", purpose: "timing"`. WebGPU timing also requires perf wasm;
the package build records that profile beside `dist/web`.

## The asset store

Binary assets are SHA-256 objects at the platform's
`/api/engine-assets/sha256/<hex>` endpoint. `og-assets.json` files pin paths,
digests, sizes, visibility and optional provenance. Marked `.gitignore` blocks
keep pinned binaries out of Git. Never follow directory symlinks.

```sh
bun scripts/assets.ts ensure [dir...]
bun scripts/assets.ts verify [dir...]
bun scripts/assets.ts status [dir...]
bun scripts/assets.ts pin <dir> [--private] <path...>
bun scripts/assets.ts push [dir...]
```

`ensure` and `status` reuse a nanosecond `(size, mtime, ctime, ino)` stat
cache in `$ORIGIN_ENGINE_CACHE/blobs/stat-cache.json` (`OG_ASSETS_NO_STAT_CACHE=1`
forces full re-hashing; `push` always hashes from disk). `ensure` checks the
shared cache, optional `OG_ASSETS_MIRROR`, then the store; verified cached
objects work offline. `ORIGIN_ENGINE_CACHE` overrides the default
`~/.cache/origin-engine`. `OG_ASSETS_URL` overrides the store origin.
Private reads and uploads use `OG_ASSETS_KEY`, else
`OG_PLATFORM_DEVELOPMENT_KEY`. Never print credentials.

Setup and the gate ensure assets before compilation. Landing and release
packing reject modified pins. Pin and upload accepted changes with their
manifest commit; `push` is an outward write requiring authorization. Raw generated
sources may be private pins; player-facing files must be public.

## Packing

`packages/engine/scripts/build.sh` packages native/wasm products, reusing gate
products only through the scheduler's readiness contract. Standalone builds
may compile them. `scripts/release-wasm.sh` builds shipping variants and reports
their compressed sizes. Missing artifacts and failed compression are errors;
download size is information, not a release gate. Size reductions must not remove features.
Release archives and publication are specified in [release](release.md).

Ordinary Cargo builds call rustc directly. Only release wasm builds set
`RUSTC_WRAPPER=og-repro-rustc` in `scripts/release-wasm.sh`; the wrapper
normalizes wasm crate identities and paths for host-independent bytes.
`scripts/install-tools.sh` installs it from this checkout on every host.
Shipping wasm fixes its output-affecting profile settings; hardware sizing
changes scheduling, not those settings. `--development` uses `wasm-test`;
`--perf` uses the fixed timing profile. `scripts/install-tools.sh` installs
`cargo-sweep` for `scripts/clean-targets.sh` in every tool profile.
