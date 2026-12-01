# Origin Engine

Rust engine core; TypeScript API, tools and games (TS/TSX). Docs: design
`docs/design.md`, UI `docs/ui.md`, build and toolchain `docs/ci.md`, release
`docs/release.md`.

## Ownership

- This repository owns the engine runtime, its TypeScript API, the cook, the
  `og` CLI, the project skeleton, and the built-in UI components and style packs.
- **The engine stands alone; the platform plugs in.** For each service a game
  uses (identity, storage, payments, publishing, servers) the engine defines the
  interface and ships a working default. The platform (`origin-agent`,
  `origingame`) implements it through the host ABI. No engine code names a
  platform, and the platform consumes released versions only
  (`https://origingame.ai/downloads/engine/<version>/`).
- Platform contracts change only in coordination with the platform, as a
  breaking commit:
  - `packages/knowledge/scripts/{mount,lib,brief}.ts` exports and
    `@origingame/engine/provider`;
  - a release's `manifest.json` and the package's `knowledge/` paths;
  - scaffold `og-project.json`, `project.ts` (`defineProject`) and
    `og inspect project --json`;
  - `og test --json`, `og probe`, `og build --json`,
    `og create --look --premise --no-prompt`, outputs in `dist/` and `og-out/`,
    and the launcher's install events.
- Author documentation is `og api find` / `og api show` and command help. Do
  not add manuals or skills.

## Principles

- **The engine supplies mechanisms and facts; the game decides.** No command
  judges taste. Runtime systems hold no levels, rules or balance; those live in
  the project's own source, including its kits. Presentation presets are fine.
- **Fix at the root**, never in a game, fixture or test.
- **One implementation, no compatibility.** A replacement deletes what it
  replaces: no aliases, shims, migrations or format/schema version numbers. A
  game-visible change is a commit with `!` and what to write instead.
- **Structure before size.** Split by responsibility, never by line count.
- Optimisations never remove features; costs go behind quality tiers.
- Frames are judged by eye for quality, never by pixel difference.

## Architecture

- Game code is TS/TSX; a game author never runs `cargo`.
- One IDL (`crates/og-api/api/*.rs`) generates the API for the wasm and native
  hosts. Generated files are gitignored (`sh scripts/gen-api.sh`); never edit or
  commit them.
- **One wire:** every value crossing TS and Rust is `OGWire`, generated from
  the IDL. No JSON or hand-written codec on the boundary (the probe and platform
  documents excepted).
- Deterministic: fixed tick, seeded randomness, whole-world snapshot and
  restore; rendering never feeds back into simulation.
- `project.ts` is the project's only authority (name, look, UI);
  `og-project.json` marks the project and pins the engine. Content TS cooks to
  binary `.ogb`.
- wgpu is our fork, wgpu-flash, pinned in `Cargo.toml`'s `[patch.crates-io]`;
  never vendored.
- The web engine runs in a Worker with an OffscreenCanvas.
- `packages/design/tokens/*.css` generates the default style pack; games restyle
  built-in UI through tokens and slots.
- Scripts and tooling are TypeScript (Bun), not Python.

## Building and checking

- Toolchain pins: `docs/ci.md` §Toolchain. One `target/` per checkout; no
  private `CARGO_TARGET_DIR`.
- **Before handoff, run `scripts/check.sh`** (gen-api, fmt, workspace Clippy,
  TS typecheck). It is the required check.
- Run a crate's tests only when you changed its behaviour. A pure move, split
  or rename needs only `check.sh`. After a rebase, rerun it only if the rebase
  brought in code conflicts. Run one Cargo command at a time; parallel ones
  wait on the same lock.
- Tests guard contracts only: public contracts, determinism, host crashes or
  validation, one end-to-end path per subsystem. No tests for helpers,
  defaults, formats or looks; a fix brings no test by default.
- Frames render on any machine with a hardware GPU (any vendor or model,
  Vulkan and WebGPU; `colab-gpu`/`modal-gpu` when the orb has none). Never
  on a CPU rasterizer: without a GPU the renderer refuses and says so. The
  NVIDIA L4 is only the release performance baseline. The Mac satellite packs
  and signs apps; it never renders.

## Landing

- A stream sends one stack of logical commits on origin/main; a file move is
  its own verbatim commit.
- Heads land as a fast-forward on the author's `check.sh`. The full gate runs
  periodically on main; its failures get fix heads.
- A head that changes rendering or a look has its frames reviewed on a GPU
  before it lands; a new look needs the owner's approval.
- Release notes come from commit messages; never hand-edit
  `packages/engine/changelog.json`. Docs-only commits go straight to main.
- Tracked Markdown states current behaviour, briefly, in the one doc that owns
  it. Plans, reviews and reports go in Amp artifacts.
- Report landings and failures to Slack `#engine-dev` with the SHA range.

## Pitfalls

- Never kill a process you did not start.
- Look presets are `include_str!` into og-cook: rebuild `og` after editing one.
