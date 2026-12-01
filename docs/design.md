# Origin Engine — design

This document owns the engine's architecture and host boundaries. Exact API
members and records come from [`crates/og-api/api/`](../crates/og-api/api/)
(`og api find`, `og api show`). See also [CI](ci.md), [release](release.md),
[web export](web-export.md), [UI](ui.md) and [art](art.md).

## 1. Scope

Games are TypeScript. The engine owns simulation, rendering, assets, UI, the
project skeleton and tools; the platform owns accounts, payments, publication
and the agent loop. They meet only at the host ABI and game-scoped providers.
The engine supplies mechanisms and reports facts; a game chooses its systems,
rules, numbers and outcomes.

## 2. Architecture

### 2.1 Layers

- `og-core`: errors, handles, reflection, deterministic math and time.
- `og-ecs`: reflected archetype storage, scheduling, events and snapshots.
- Feature crates: simulation and presentation; cooked formats (`og-bundle`,
  `og-blob`) sit below them.
- `og-runtime`: the host-neutral engine and its bindings.
- `og-host-web`, `og-host-node`, `og-host-c`: wasm, napi and C ABI adapters.
- `og-idl`: API generation; `og-cli`: the `og` tool.

Every runtime module ships in every engine; on the web, optional modules load
on first use behind the same API ([web modules](web-export.md#modules)).

### 2.2 Threads

The world and TypeScript systems run on the engine thread, a Worker in the
browser; the main thread owns the DOM shell, input and audio unlock. Lanes
([`og-lanes`](../crates/og-lanes/src/lib.rs)) parallelize independent work and
return results in input order, never changing simulation results.

### 2.3 Data model

Reflection is the one schema for ECS records, validation, inspector, Tune,
probe and reference. Components are per-field columns. Structural changes
apply after the system that queued them; events sent in a tick are delivered
at the start of the next. Stale handles (index plus generation) are refused.

### 2.4 Time and determinism

Simulation runs at a fixed tick with seeded randomness and engine time, never
the wall clock. Rendering and decoding never feed back into simulation.
Snapshots and world hashes cover components, resources, events and module
state. Transcendentals come from `og_core::math`; Rapier uses enhanced
determinism. Host input, platform answers and notices arrive at tick
boundaries and are journalled for replay. Saves and peer handshakes require
the exact engine build identity.

### 2.5 Scenes and assets

`og-project.json` marks a project and holds only the `engine` pin.
`project.ts` exports `defineProject(...)` and alone owns `name`, `look` and
`ui` ([UI](ui.md) §3.2). Content modules export checked `file.<kind>(...)`
declarations; raw files live under `assets/`. Author TypeScript evaluates to
schema-checked `OGAV\x01` IR and cooks directly to `.ogb` blobs, with
`cooked/bundle.ogb` as manifest and the look report at `.og/cook/look.json`
([`og-cook`](../crates/og-cook/src/lib.rs)). Loaders refuse stale blobs;
re-cook. Inspector and Tune edit memory; `og set` edits source literals.

### 2.6 Renderer

`og-render` draws a `RenderScene` that `og-runtime` extracts from the ECS, on
the pinned [`wgpu-flash`](https://github.com/originai-game/wgpu-flash) fork.
Backend tiers are capability sets, not different APIs. GPU-less runs report
frames unchecked; GPU hosts are in [CI](ci.md#the-gpu-host).

Native preview shares frames as a GPU image plus a socket control stream
([`shared_frames/`](../crates/og-render/src/gpu/shared_frames/)) carrying
AccessKit tree updates and cursor changes to the host, which owns the window.

### 2.7 Feature systems

Animation, physics, navigation, audio and UI are named systems over reflected
records; crate READMEs locate the code. State that affects future ticks is
saved with the world; audio mixing, GPU resources and UI presentation stay
outside simulation. [UI](ui.md) owns TSX and styling.

### 2.8 Platform SDK as host ABI

Every structured host ABI value is **OGWire**, generated from the IDL; open
payloads use `WireValue`. JSON is only for external documents and transports
(provider services, Player messages, probe JSON-RPC, CLI reports). Native
store libraries export `og_provider_call`
([`og_host.h`](../crates/og-host-c/include/og_host.h)).

**Providers.** [`@origingame/engine/provider`](../packages/engine/src/provider.ts)
is the host contract. The page or native shell, never game code, picks
platform, room, session and content providers. Providers own URLs and
credentials, return opaque game-scoped IDs, answer each request once
(telemetry never) and answer unadvertised methods `unavailable`;
`checkPlatformProvider` checks this. The IDL's `platform.rs` owns service
methods ([Player mapping](web-export.md#platform-services)).
`og.PlatformGrants` records delivery, not proof of payment. Peer-local answers
never write shared lockstep state. Playtests may use the deterministic fake; a
published page never fakes money.

**Rooms.** [`og-net/src/protocol.rs`](../crates/og-net/src/protocol.rs) owns
room requests and events. Peers are numbered from zero in join order; each
sender's messages arrive in order. `og.` channels are engine-only. `og relay`
serves native rooms; the web Player can provide them.

**Game server.** `project.ts` may declare a `server` block; game code calls
`og.server`, whose answers arrive at tick boundaries and are journalled.
[`@origingame/engine/server`](../packages/engine/src/server/index.ts) runs it
on Bun (SQLite, or PostgreSQL via `--database-url`). `og dev` runs it beside
the game, `og test` per playtest, `og build` emits `dist/server/server.js`.

### 2.9 The video producer

`og render` plays a command script at the fixed tick, captures frames and
optional audio, records ticks and hashes in `frames.json` and encodes with
ffmpeg. `og inspect video` and `og inspect compare` report samples and
measurements; the reviewer judges. Video playback time belongs to the tick;
decoding is presentation.

### 2.10 Lockstep

Every peer runs the world; the room carries inputs, commands and hashes.
Rollback predicts up to the game's limit and resimulates from a snapshot when
wrong. Only confirmed ticks are compared, excluding peer-local state. Desync
diagnostics name the first differing tick and fields.

### 2.12 Shared worlds

`og-shared` is authoritative shared presence, separate from lockstep. Clients
simulate locally; the server validates proposals, filters by interest and
sends snapshots. `og world-server` serves it; the host supplies endpoints and
tokens, over WebSocket or WebTransport.

## 3. API surface

### 3.1 One IDL, all hosts

[`og-api`](../crates/og-api/src/lib.rs) is the Rust-as-IDL; `og-idl` generates
declarations, bindings, OGWire codecs, schemas and wiki as build outputs.

### 3.2 TypeScript API

Records, component views and desc objects expose engine memory. Desc fields
are optional with declared defaults; errors are values. Readers refuse
wrong-typed fields; `#[og::strict]` structs also refuse unknown fields and
nulls outside `Option<T>`. Generated declarations and `og check` are the
authority.

### 3.4 Probe

The command channel acts at tick boundaries and serves `og run`, playtests,
replay and capture. Development builds expose it, dumps and the probe from the
first frame; `publish` compiles them out. See
[`og-probe`](../crates/og-probe/src/lib.rs) and
[the web wire](web-export.md#the-og-probe-wire).

### 3.6 Inspector and gizmos

Reflection supplies editable fields. Picking carries source provenance (UI
picking adds rectangle and style rules). The inspector edits memory only.

## 4. Play surface

The engine's shell owns the exported page, boot, play gate, audio unlock and
canvas; the platform Player is a host provider ([web export](web-export.md)).

## 5. Executors

Native headless execution runs scripts and playtests; without a GPU, frames
are unchecked. `og test --json`, `og build --json`, `og inspect project
--json` and `og probe` are platform contracts.
[`og-cli/src/spec.rs`](../crates/og-cli/src/spec.rs) owns the command tree,
help and MCP schemas. `og add kit` copies a kit from `templates/kits/`
(shipped as `create/kits/`) into the project, which then owns it.
