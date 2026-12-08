# Origin Engine — design

The engine's architecture and host boundaries. API members come from
[`crates/og-api/api/`](../crates/og-api/api/) (`og api show`).

## 1. Scope

The engine owns simulation, rendering, assets, UI and tools; the platform owns
accounts, payments, publication and the agent loop. They meet only at the
host ABI and providers. The engine supplies mechanisms and reports facts; a
game chooses its rules, numbers and outcomes.

## 2. Architecture

### 2.1 Layers

`crates/og-core/tests/layers.rs` owns crate layers; `scripts/gate/sim-deps.ts`
keeps simulation crates off the renderer. Every runtime module ships in every
engine ([web modules](web-export.md#modules)).

### 2.2 Threads

The engine runs in a Worker in the browser. Lanes never change simulation
results.

### 2.3 Data model

Reflection is the one schema. Structural changes and events apply at the
next boundary; stale handles are refused.

### 2.4 Time and determinism

Fixed tick, seeded randomness, engine time, never the wall clock (Clippy
enforces it). Rendering and decoding never feed back. Host input and platform
answers arrive at tick boundaries and are journalled. Saves and peers require
the exact build identity.

### 2.5 Scenes and assets

`project.ts` alone owns `name`, `look` and `ui` ([UI](ui.md) §3.2). Content
cooks to `.ogb` ([`og-cook`](../crates/og-cook/src/lib.rs)); loaders refuse
stale blobs. Inspector and Tune edit memory; `og set` edits source.

### 2.6 Renderer

Upstream [`wgpu`](https://github.com/gfx-rs/wgpu); tiers are
capability sets. GPU hosts are in [CI](ci.md#the-gpu-host).

### 2.7 Feature systems

State that affects future ticks is saved with the world; audio, GPU and UI
presentation stay outside simulation.

### 2.8 Platform SDK as host ABI

Every host ABI value is OGWire. The shell, never game code, picks providers
([`provider.ts`](../packages/engine/src/provider.ts)); providers own URLs and
credentials, return game-scoped IDs and answer unadvertised methods
`unavailable`. `og.PlatformGrants` records delivery, not proof of payment.
Peer-local answers never write shared lockstep state; a published page never
fakes money. Rooms: [`protocol/mod.rs`](../crates/og-net/src/protocol/mod.rs). Game
server answers arrive at tick boundaries.

### 2.9 The video producer

`og render` and `og inspect video` measure; the reviewer judges. Video time
belongs to the tick.

### 2.10 Lockstep

Only confirmed ticks are compared, excluding peer-local state.

### 2.12 Shared worlds

`og-shared` is authoritative presence, separate from lockstep.

## 3. API surface

### 3.1 One IDL, all hosts

[`og-api`](../crates/og-api/src/lib.rs) is the IDL; its outputs are build
outputs.

### 3.2 TypeScript API

Errors are values. Generated declarations and `og check` are the authority.

### 3.4 Probe

[`og-probe`](../crates/og-probe/src/lib.rs) acts at tick boundaries; `publish`
compiles tools out ([web wire](web-export.md#the-og-probe-wire)).

### 3.6 Inspector and gizmos

The inspector edits memory only.

## 4. Play surface

The engine's shell owns the page ([web export](web-export.md)).

## 5. Executors

[`og-cli/src/action`](../crates/og-cli/src/action/mod.rs) owns typed CLI
actions, help and runtime schemas; [`og-cli/src/commands/mcp.rs`](../crates/og-cli/src/commands/mcp.rs)
and [`og-cli/src/codemode`](../crates/og-cli/src/codemode/mod.rs) own the
5-tool MCP surface and Rust Code Mode sandbox.
