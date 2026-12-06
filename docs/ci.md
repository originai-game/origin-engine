# Build and verification

## Toolchain

Run `.agents/setup` for checkout prerequisites and pinned assets;
`scripts/install-tools.sh [--dev | --web | --release]` installs the tools
(`--dev` is the daily native loop; the default is `--release`).

| Tool | Version | Authority |
|---|---|---|
| Rust | nightly-2026-11-05 | `rust-toolchain.toml` |
| bun | 1.4.5 | `BUN_VERSION` in `scripts/install-tools.sh` |
| bun-types (vendored) | 1.4.5 | `packages/engine/vendor/bun-types/test.d.ts` |
| tsrs | 7.1.0-beta.tsrs5 | `scripts/install-tools.sh`, `packages/engine/package.json` |
| tsgo fallback | 7.0.2 | `crates/og-cli/src/commands/check/mod.rs` |
| wgpu / naga | pinned wgpu-flash commit | workspace `Cargo.toml` `[patch.crates-io]` |

Other tool versions and digests are in `scripts/install-tools.sh` and crate
manifests. Linux builds need ALSA and udev headers and mold. Windows uses the
MSVC target with rust-lld. Browser tests use Chrome for Testing (`CHROME`
overrides discovery); Safari needs Remote Automation enabled.

Compiler flags and profiles live in `.cargo/config.toml` and `Cargo.toml`.
`scripts/build-env.ts` sizes only Cargo jobs and test threads from the
machine's CPU and memory limits (`CARGO_BUILD_JOBS` overrides), so bare Cargo
and the gate share one warm target.

The native addon and the wasm must come from the same sources as `og`; a
mismatched build identity is refused with the rebuild command. Rebuild `og`
and the addon together with `OG_GATE=1 sh packages/engine/scripts/build.sh
--native`; development web hosts with `scripts/check.sh full --only
web-ready`; publish and lanes wasm with `bash scripts/release-wasm.sh
--development`, then `OG_GATE=1 sh packages/engine/scripts/build.sh`.

## Lanes

The gate is [`scripts/check.sh`](../scripts/check.sh); GitHub Actions only packs
releases (`.github/workflows/release.yml`).
Steps and their dependencies are in [`scripts/gate/run.ts`](../scripts/gate/run.ts)
(`scripts/check.sh --list`), commands in
[`scripts/gate/commands.sh`](../scripts/gate/commands.sh).

- `scripts/check.sh` (`quick`) is the author check: it runs
  `sh scripts/gen-api.sh`, applies `cargo fmt`, then workspace Clippy with
  `-D warnings`, the engine TS typecheck, `docrefs` (links, backticked
  paths and `docs/<f>.md §<section>` citations resolve) and `sim-deps` (no
  simulation crate links og-render or wgpu). Review the
  formatting edits.
- `scripts/check.sh full --all` is the periodic main-branch gate. It adds
  native CPU/GPU tests, Bun suites, wasm builds and checks, cross-host
  `bun-web`, fixtures, showcases, looks, browsers and wasm shape determinism.
  `web-reference`, `safari` and `check-conformance` run only with `--only`.
- `--only STEP` adds its prerequisites. `--all` forces steps despite passing
  input snapshots; never touch `target/og-gate/` instead. `--resume RUN_ID`
  reuses a matching run's receipts. `OG_GATE_SKIP` names skipped steps,
  reported as not run; landing allows none.

Landing policy is in [AGENTS.md](../AGENTS.md#landing).

`OG_GATE_JOBS` bounds concurrent steps (default 4; one heavy Cargo step at a
time). GPU work takes slots through `scripts/lock.sh`: source it, never copy
it. Logs and `timings.json` are under
`target/evidence/gate/runs/<run>/` (`OG_EVIDENCE_DIR` overrides the root).
Cancelled, skipped and unchecked steps are not passes.

### Test binaries

One Cargo target directory per checkout: never set a private
`CARGO_TARGET_DIR` or delete `target/`; use `cargo clean -p` or
`scripts/clean-targets.sh`. Tests use the built `og` via `CARGO_BIN_EXE_og`
or `packages/engine/tests/support/og-bin.ts` and never invoke Cargo.

API declarations, records, host bindings and the wiki are gitignored build
outputs: `sh scripts/gen-api.sh` makes the inputs Rust and TS checks need,
and `packages/engine/scripts/build.sh` generates the full API package.

## The GPU host

Frames render and are reviewed on any machine with a hardware GPU (any
vendor; the workspace `colab-gpu` or `modal-gpu` plugin when the orb has
none), including reference frames. The native renderer refuses software
rasterizers (lavapipe, llvmpipe) with a "no hardware GPU" error; SwiftShader
only checks that the browser path runs. `OG_RENDERER=none` runs simulation
without a renderer, and Rust GPU tests are then skipped. The NVIDIA L4 is the
release performance baseline: release timings come from it and name it.

WebGPU is verified like Vulkan: `og test --host web --capture` runs the
shipped Worker and wasm under Node with Dawn on the same GPU. A head that
changes rendering or a look shows frames from both backends, and timings
report both.

Frames are judged by what they show: no black, blank, clipped or lost
detail; never record a broken frame. `scripts/final-l4-pass.sh` runs a batch
GPU review; its help lists sections and outputs.

## Reference frames

The gfx scenes are og-tests' registry (`crates/og-tests/src/registry.rs`):
`og-gfx --list-checked` names every id held to a frame, a scene or its
`@variant` under `crates/og-tests/references/<tier>/<id>.png`. Metal is the
recording tier (`metal/`); Vulkan and WebGPU (Dawn) keep sets of their own
beside it, and a tier without its own frame of a scene compares against
Metal's. The harness writes actual and diff PNGs for review; a moved
reference does not block landing.

On any hardware GPU, `OG_GFX_CAPTURE=1` (or a scene list) and
`OG_UI_CAPTURE=1` record the suites; record twice to check stability, pin and upload the changed
assets, and commit the manifests in a batch. Release timings run on the L4 with
the `perf` profile: build with `OG_PERF=1 sh packages/engine/scripts/build.sh`
(`--native` omits wasm; `scripts/release-wasm.sh --perf` for wasm).
`scripts/perf.sh` runs the performance checks.

## The asset store

Binary assets are SHA-256 objects at the platform's
`/api/engine-assets/sha256/<hex>`. `og-assets.json` files pin paths,
digests, sizes and visibility; marked `.gitignore` blocks keep pinned
binaries out of Git.

```sh
bun scripts/assets.ts ensure [dir...]
bun scripts/assets.ts verify [dir...]
bun scripts/assets.ts status [dir...]
bun scripts/assets.ts pin <dir> [--private] <path...>
bun scripts/assets.ts push [dir...]
bun scripts/assets.ts on-demand <dir> <subdir> <copy>
```

Objects are cached in `$ORIGIN_ENGINE_CACHE/blobs` (default
`~/.cache/origin-engine`) and work offline once verified. `OG_ASSETS_URL`
overrides the store, `OG_ASSETS_MIRROR` adds a mirror, and private reads and
uploads use `OG_ASSETS_KEY`, else `OG_PLATFORM_DEVELOPMENT_KEY`. Setup and
the gate run `ensure` first; landing and release packing reject modified
pins. `push` is an outward write. Raw generated sources may be private;
player-facing files must be public. A pin with `"delivery": "on-demand"`
stays out of the packed engine: `on-demand` lists it in the package for the
cook to install on first use ([release](release.md#1-distribution-and-installation)).
