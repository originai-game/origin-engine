# Origin Engine repository guidance

Current rules only; history is in git. Design `docs/design.md`, UI
`docs/ui.md`, gate and toolchain `docs/ci.md`, release `docs/release.md`.
Platform contracts implemented here:
`origingame/docs/game-workflow.md` and
`origin-agent/packages/contracts/src/probe.ts` (current probe shape, exact engine build identity).

## Ownership

- This repository owns the engine runtime, its TypeScript API, the cook, the
  `og` tool, the project skeleton, the built-in UI components and style
  packs, and the generated wiki.
- **The engine stands alone; the platform plugs in.** For every service a
  game uses (player identity, storage, payments, publishing, game servers)
  the engine defines the interface and ships a working default, so a game
  builds, runs and deploys without the platform. The platform
  (`originai-game/origin-agent`, `originai-game/origingame`) is one
  implementation of those interfaces, reached through the host ABI with
  game-scoped tokens; its threads and agent loop stay there. Neither side
  imports the other's internals, and no engine code names a platform.
- The platform consumes released versions only: the signed archives at
  `https://origingame.ai/downloads/engine/<version>/` (`docs/release.md` §1).
  A version is tested locally before a sandbox installs it. Development
  sandboxes are InstaBox (`tests/install/instabox.ts`); E2B is production.
- Public contracts with the platform; a change to one is coordinated with the platform and recorded in a breaking commit (`!` plus what to write instead; `docs/release.md` §3), never kept compatible:
  - `packages/knowledge/scripts/mount.ts`: `installed`, `mount`, `summary`.
  - `packages/knowledge/scripts/lib.ts`: `payload`, `defaultRoots`,
    `PayloadFile`, `Roots`.
  - `packages/engine/src/provider.ts` (`@origingame/engine/provider`), the current provider shape without a format version (`docs/design.md` §2.8 Providers).
  - `packages/knowledge/scripts/brief.ts`: `artBrief`, `readLook`,
    `presetLook` (`docs/art.md` §2.2).
  - A version's `manifest.json` at `/downloads/engine/<version>/` and
    `latest/` (`docs/release.md` §1).
  - The engine package's `knowledge/looks/catalogue.json`,
    `knowledge/presets/`, `knowledge/scaffold/` (`origin-engine.json`,
    `distribution.json`, `template/`) and `knowledge/wiki/` paths
    (`docs/release.md` §2, `packages/knowledge/knowledge.json`).
  - Scaffold `og-project.json` (only concrete `engine`) and `project.ts`
    (`defineProject`, sole name/look/UI authority), plus the
    checked JSON from `og inspect project --project . --json`; the platform never evaluates TS.
  - `og test --json`, `og probe`, `og build --json` and where outputs land
    (`dist/` and `og-out/`); `og create --look --premise
    --no-prompt`; the launcher's install events
    (`docs/release.md` §1 The launcher's events).
- The engine ships no skills. Author documentation is temporarily the API
  reference, queried through `og api find` and `og api show`, plus `og`
  command help. The guide system is deleted pending redesign; do not add
  replacement manuals under another name.
- **Docs state current contracts only.** A tracked Markdown file says what
  the code does now and how to build, test or release it, briefly, in the
  one doc that owns the topic; others link to it. Audits, reviews, plans,
  proposals, status, roadmaps, journals and verification reports go in Amp
  artifacts or the thread, never in the tree. The commit that changes a
  behaviour updates or deletes the doc sentence it falsifies.

## Principles

- **The engine supplies facts and tools; the agent decides.** No engine
  command scores or refuses on taste; the agent chooses thresholds. A
  shipped system carries out a rule the game wrote into its components and
  reports what it did; it never picks a value, ranks a play by taste or
  decides an outcome the game did not state.
- **Project-owned white-box kits; mechanisms by name.** Project-owned kits
  may supply gameplay source that the game owns and edits. Default `og create` writes one
  project structure with a connected menu/navigation shell configured by
  project.ts's `create` choices (platform, input, languages and look/UI
  pack). Interactive films use the same shell over the engine's FlowScreen.
  The shell supplies no gameplay, levels, rules or balance. The engine
  ships mechanisms; project-owned kits compose them: primitives report facts
  (a hit, an overlap, a candidate) and the small systems in `og.systems`
  carry out the rules their components state (a window, a cooldown, a
  stack limit). A game lists each system it uses by name, sets every number
  (a zero value does nothing) and may copy a system's source to change it.
  Shared runtime mechanisms hold no level, rule set, balance or genre's gameplay
  composition; those belong to the project's source, including its kits. Presentation presets may be named for a
  genre (a `@layouts/shooter` HUD arrangement, a built-in genre
  component); they place and style UI and decide no rule.
- **Fix at the root; port the state of the art.** A problem is fixed where it
  arises, never worked around in a game, component or test. A missing feature
  starts from current papers and permissive implementations; keep their
  licences under `third_party/` or in the header.
- **One implementation, no compatibility.** The game API, components,
  defaults and save formats change whenever a cleaner design needs it; old
  games and old saves are not supported. A replacement deletes what it
  replaces in the same stack: no second path, legacy field, alias, shim,
  save or schema migration, or version fallback. A change a game sees is a
  breaking commit saying what to write instead (`docs/release.md` §3).
- **One current format, no format numbers.** Author and platform documents carry their current shape, never schema, layout or format revision fields. The engine release is the product version. Internal caches use content hashes; saves and engine-owned peer handshakes use the exact source-derived engine build identity. Game save versions and live mutation counters are not engine format revisions.
- **Size and speed cuts never cost features.** Data only some games need
  is loaded or packed on demand; an optimisation never removes what a frame
  shows. A cost worth cutting goes behind a quality tier or a setting the
  game chooses.
- **A value whose doc records its reason changes with a new reason.** A
  constant or default whose comment cites a measurement, a paper or a fixed
  bug changes only with a new measurement or source, and its doc changes in
  the same commit.
- **Frames are judged on quality, never on their difference.** Any change
  may move frames. A frame is reviewed for what it shows (against commercial
  games: no black, broken, clipped or lost detail), never by its pixel
  difference from the old one; reports carry no diff numbers. A reference is
  only the last recorded frame, refreshed in batches.
- **Structure before size.** A refactor makes the structure clear: state
  owned by its stage, pipelines as named steps, boundaries carried by types.
  No file is split for its line count.
- **A cleanup deletes only what the owner names obsolete.** Unfinished
  features stay in the tree until they are rebuilt.

## Non-negotiable contracts

- **Rust stays inside the engine.** Game code is TypeScript; a game author
  never runs `cargo`.
- **One API, two hosts.** The TypeScript API is generated from one IDL
  (`crates/og-api/api/*.rs`) for the wasm and native hosts; a member on one
  and not the other is a bug. Backend limits are capability queries.
  Generated API files (types, records, host glue and wiki) are ignored build outputs; never hand-edit or commit them. The engine build and release package generate them at their existing paths.
- **Deterministic by construction.** Fixed tick, seeded randomness, no wall
  clock in the tick, whole-world snapshot and restore. Rendering never feeds
  back into simulation (`docs/design.md` §2.4).
- **Observable from the first frame.** The command channel, the probe, the
  dumps and frame capture exist in every build except `publish`.
- **Reflection is the single schema** for the inspector, Tune, the probe,
  scene records and the wiki. Author configuration is `project.ts`, with ordinary
  `og-project.json` as the sole project marker and concrete engine pin;
  `project.ts` is the sole name/look/UI authority.
  Content TS evaluates to schema-checked `OGAV\x01` binary IR and cooks directly
  into `.ogb` blobs and binary `cooked/bundle.ogb` manifests without any text
  intermediary. Scene/prefab/scatter consume captured native TS data;
  Inspector/Tune changes memory only, while `og set` edits checked TS literals.
  Looks consume checked TS and native binary values, including embedded presets.
- **One wire.** Every structured value crossing TS and Rust is `OGWire`, its
  readers and writers generated from the IDL on both sides. Batched command
  streams (such as UI ops) declare their layout in the IDL and are generated
  the same way. No hand-written codec, second value format or JSON on the
  boundary; external JSON is only the probe and platform documents.
- **The API is for a reader who has never seen it.** Zero-value desc structs,
  no hidden state, errors as values, the three.js vocabulary where it fits.
- **Structure rules** (`docs/design.md` §2.1): a runtime module is built
  into every engine and split out of the web module, loaded on its first
  call (`wasm-modules.json`); a binding is written once for every host;
  cooked formats sit below feature crates; a tier is a capability set
  (§2.6 Tiers).
- **wgpu is our fork, wgpu-flash.** It is ours and built for speed
  (`https://github.com/originai-game/wgpu-flash`, pinned at a commit in
  `Cargo.toml`'s `[patch.crates-io]`, whose comment lists its patches). It
  is based on a wgpu release, and we submit nothing upstream. Its crates
  keep the names wgpu and naga, which `[patch.crates-io]` needs. wgpu is
  never vendored into this tree.
- **The web engine runs in a Worker** with an OffscreenCanvas; the main
  thread owns input and the shell.
- **One design language.** `packages/design/tokens/*.css` generates the
  default style pack (`crates/og-ui-next/default/pack.json`) and
  `packages/design/tokens.json`, both by og-ui-next and drift-checked
  (`scripts/gen-pack.sh`, `scripts/gen-tokens.sh`); origin-agent pins the
  design package by version. Brand surfaces use `packages/brand`. A game's
  style pack restyles the built-in components through tokens and parts.

## Building and testing

- Toolchain pins live only in `docs/ci.md` §Toolchain.
- **One target directory per checkout.** Never set a private
  `CARGO_TARGET_DIR`, copy the tree or delete a `target/`; use
  `cargo clean -p` or `scripts/clean-targets.sh`.
- **Run `scripts/check.sh` before handoff.** It generates build inputs, applies workspace formatting with `cargo fmt`, then runs workspace/all-target Clippy (including Rust typechecking) and the TS typecheck. There is no separate formatting, native `cargo check`, changelog or generated-output drift check. `scripts/check.sh full --all` runs periodically on main, never as a per-head wait (`docs/ci.md` §Lanes). Use `--all` to force checks, never touch files or delete `target/og-gate/`. GPU steps take slots through `scripts/lock.sh` (source it, never copy it).
- **Tests never run `cargo`.** Rust tests use `env!("CARGO_BIN_EXE_og")`, bun
  tests `tests/support/og-bin.ts`.
- **Tests are few and guard contracts.** A test exists only for one of: a
  public contract (the list above and the IDL); determinism
  (fixed tick, seeded randomness, snapshot and restore, replay); a crash or
  validation failure on a host (shader and pipeline validation, wasm and
  native parity); or one end-to-end path per public subsystem. Nothing else gets
  a test: not a private helper, a call order, a format, a default or
  constant, a near-duplicate case, or a look.
- **A fix brings no test by default.** Add one only when the bug broke one
  of the kinds above and can plausibly come back; otherwise the fix, its
  commit message and the evidence in the report are enough. "It fails
  without the fix" is not a reason to keep a test. Extend an existing test
  before writing a new one, and never append to a shared inline
  `mod tests`.
- **Quality is never a test.** Looks, layout and feel are judged by eye on
  captures; no pixel, number or snapshot test stands in for them, and green
  tests never mean the work is done.
- **Deleting a test is ordinary work.** A test outside the kinds above, or
  whose regression nobody can name, is deleted with the helpers and
  fixtures only it used. A cleanup only lowers the test count.
- **GPU results.** A missing
  GPU makes a test skipped or unchecked, never passed. Lavapipe is neither
  a standard nor a check: a GPU result from lavapipe is unchecked, and no
  frame, timing or landing is judged on it. SwiftShader (headless Chrome's
  CPU WebGPU) is a functional check only, that the web path runs.
- **WebGPU is a first-class target, equal to Vulkan.** Players run the web
  build, so a head that changes rendering or a look has its frames captured
  on both native Vulkan and WebGPU (Node + Dawn, `og test --host web
  --capture`) and judged on both; timings report both. A feature beyond
  WebGPU's limits goes behind a capability query.
- **GPU hosts.** Frames are reviewed for quality on any hardware GPU
  with Vulkan (any vendor or model; through the workspace plugins `colab-gpu` or
  `modal-gpu`, whichever allocates first), or Metal on macrunner; only a
  software rasterizer is unchecked. A
  checkout's frames are captured with `colab_gpu_capture_frames` or
  `modal_gpu_capture_frames`; no per-thread staging scripts. A Mac
  satellite packs and signs apps only and never renders frames. Timings and
  recorded references come only from an NVIDIA L4 (Vulkan and WebGPU
  through Dawn) and name it (`docs/ci.md` §The GPU host, §Reference
  frames); the `gcp-l4` orb is retired. Metal and DX12 keep no reference
  set of their own (a
  `references/metal/` frame exists only until an L4 records it).
  macrunner and studio-win are development and packing hosts
  (`docs/release.md` §3); their failures are never a landing gate, and
  Windows-only gate failures are not worth a stream's time.
- A moved reference never blocks a landing: the engine's reference suites
  report it with its actual and diff PNGs (`docs/ci.md` §Landing); a crash,
  a black or blank frame or an unchecked frame fails. Never record a black
  or broken frame.

## Pitfalls

- Never kill a process you did not start (`pgrep -f` matches other
  checkouts' gates); never edit a shell script a running shell is reading.
- `local main` can be ahead of `origin/main`: compare full object ids.
- Look presets are `include_str!` into og-cook: rebuild `og` before capturing
  after a preset edit.
- A text change must not change other fonts' cooked output, charset or mode.
- Walkers and packagers never follow directory symlinks and skip `.og/`,
  `cooked/`, `og-out/` and installs.
- The platform development key is full-featured: when a flow fails with it,
  fix the credential contract, not the flow.

## Streams and landing

- The coordinator delegates streams with `create_thread`, each owning a
  feature area on one branch, overlapping ones in order. Every stream
  thread runs Amp's own mode with model `openai/gpt-6.1-sol` and the `fast`
  feature, project `origingame/origin-engine`; no other model. A stopped
  thread is not resumed.
- A stream finishes its work whole and sends it as one stack of logical commits (a move and a logic edit never share one). Authors run `scripts/check.sh` and a targeted test for changed behavior. Verification never runs for hours: no full gate, fixtures or L4 run for an ordinary head.
- **Landing** is fast: land a head on the author's fast checks as a fast-forward of origin/main. The periodic full gate's failures get fix heads, not more per-head checks.
  A head that changes rendering or a look has its frames captured on a real GPU
  and looked at for quality before it lands (a new feature's look needs
  the owner's approval). Every other head is landed by its own thread.
- A file move is its own verbatim commit, reviewed with
  `git diff --color-moved`.
- Record game-visible changes in commit messages; breaking subjects use `!` and include what to write instead (`docs/release.md` §3). Release builds `packages/engine/changelog.json` from commits; do not hand-edit it. Docs-only commits go to main directly.
- Report landings and failures to Slack `#engine-dev` with the SHA range and
  gate result.
