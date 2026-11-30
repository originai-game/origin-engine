# Origin Engine — design

This document owns the engine's architecture and host boundaries. Exact API
members, record fields and checked author declarations come from
[`crates/og-api/api/`](../crates/og-api/api/), queried with `og api find` and
`og api show`. Operational details live in [CI](ci.md), [release](release.md),
[web export](web-export.md), [UI](ui.md) and [art](art.md).

## 1. Scope

Games are TypeScript. The engine owns simulation, rendering, assets, UI, the
project skeleton and tools. The platform owns accounts, payments, publication
and the agent loop. The boundary is the host ABI and game-scoped providers;
neither repository imports the other's internals.

The engine supplies mechanisms and reports facts. A game selects its systems,
rules, numbers and outcomes. Project creation supplies navigation and menus,
not gameplay, levels or balance. There is one current API and content shape;
engine releases and their changelog identify breaking changes.

## 2. Architecture

### 2.1 Layers

- `og-core`: shared errors, handles, reflection, deterministic math and time.
- `og-ecs`: reflected archetype storage, scheduling, events and snapshots.
- Feature crates: simulation and presentation mechanisms, with cooked formats
  below runtime consumers in `og-bundle` and `og-blob`.
- `og-runtime`: the host-neutral engine and binding implementations.
- `og-host-web`, `og-host-node`, `og-host-c`: wasm, napi and C ABI adapters.
- `og-idl`: offline API parsing, validation and generation; `og-cli`: `og`.

Runtime modules ship in every engine. Optional web capabilities load on first
use, not through different game APIs; [web modules](web-export.md#modules)
describe delivery. Host bindings wrap one implementation.

### 2.2 Threads

The world and TypeScript systems run on the engine thread. In a browser this is
a Worker; the main thread owns the DOM shell, input and audio unlock. Lanes
parallelize independent work and return results in input order. They do not run
TypeScript systems concurrently or change simulation results. See
[`og-lanes`](../crates/og-lanes/README.md).

### 2.3 Data model

Reflection is the schema for ECS records, author validation, inspector, Tune,
probe and generated reference. Components are stored as per-field columns.
Systems declare access; structural changes are queued and applied after the
system. Events sent during a tick are available on the following tick.
Handles carry an index and generation; stale handles are refused.

### 2.4 Time and determinism

Simulation advances at a fixed tick with seeded randomness. Tick code reads
engine time, never the wall clock. Rendering and decoding do not feed back into
simulation. Snapshots and world hashes include module state blocks as well as
components, resources and events. Engine-owned saves and peer handshakes require
the exact source-derived engine build identity, not a format revision.

The shared math uses deterministic scalar operations; simulation transcendental
functions come from `og_core::math`. Rapier uses enhanced determinism. Host
input, platform answers and notices are delivered at tick boundaries and can
be journalled for replay.

### 2.5 Scenes and assets

`og-project.json` is the sole project marker and contains only the concrete
`engine` pin. `project.ts` exports `defineProject(...)` and solely owns the
required nonempty `name`, optional `look` (preset string or content reference)
and optional `ui` (typed pack and seed colours; [UI](ui.md) §3.2). Content modules
export checked `file.<kind>(...)` declarations from the engine's author API.
`ref(...)` names content IDs. Raw files live under `assets/` and enter the cook
through import declarations.

Author TypeScript is evaluated to schema-checked `OGAV\x01` binary IR, then cooked
directly to `.ogb`, without a text intermediary. `cooked/bundle.ogb` is the
binary manifest; incremental sidecars are `.og/cook/*.ogb`. The platform-facing
look report remains JSON at `.og/cook/look.json`. Content hashes and
source-derived cook identities invalidate affected outputs. Runtime loaders
validate blob layouts and stamps; re-cooking is the remedy for stale output.
See [`og-cook`](../crates/og-cook/README.md) and
[`og-blob`](../crates/og-blob/README.md).

Scenes and prefabs consume captured native TS data. Inspector and Tune edit
memory only; `og set` edits checked source literals and diagnoses computed
values rather than inventing source writes. Content and asset walkers do not
follow directory symlinks or recurse into generated outputs and installs.

### 2.6 Renderer

`og-render` consumes a `RenderScene`, independent of the ECS. `og-runtime`
extracts presentation state. The wgpu/naga dependency is the pinned
[`wgpu-flash`](https://github.com/originai-game/wgpu-flash) fork, not a vendored
copy. Backend tiers report capabilities, not a different game API. GPU-less
runs report frames unchecked. Rendering quality is reviewed on real GPUs;
timings and recorded references use NVIDIA L4 Vulkan ([CI](ci.md#the-gpu-host)).

**Shared frames.** Native preview exports a GPU image and a length-prefixed
socket control stream. The host owns its window and OS integration; the engine
never attaches an accessibility adapter to another process's window. The
current message types and transport are in
[`og-render/src/gpu/shared_frames/`](../crates/og-render/src/gpu/shared_frames/).
Accessibility subscribers receive AccessKit tree updates in socket order,
starting with a full tree; reconnecting starts a new tree. Bounds are shared
frame physical pixels, transformed and clipped by the host. The host forwards
advertised actions unchanged. Cursor subscribers receive the current CSS
keyword and optional RGBA image/hotspot, then changes. Both handshakes use the
exact engine build identity.

### 2.7 Feature systems

Animation, physics, navigation, audio and UI are named systems over reflected
records. Their crate READMEs locate implementations; exact game-facing members
are in the generated API. Each mechanism's state that affects future ticks is
saved with the world. Audio mixing, GPU resources and UI presentation remain
outside simulation. [UI](ui.md) owns the TSX and styling contracts.

### 2.8 Platform SDK as host ABI

Every structured host ABI value uses the binary **OGWire** codec generated
from the IDL. Open payloads use the IDL's recursive `WireValue`, preserving
IEEE-754 numbers and typed-array kinds without JSON conversion or wrappers.
JSON remains an external document or transport format for provider services,
Player messages and the probe's JSON-RPC, never a second engine ABI codec.
The web viewport takes the IDL's `Viewport` in OGWire and answers an OGWire
`Result<void>`; native hosts construct the same typed value.
Native replay, UI-frame/accessibility and JSX compiler extras use the IDL's
`native_host.rs` reports in OGWire `Result` values. CLI reports and source-map
documents remain JSON outside that ABI. Store libraries export
`OgValue og_provider_call(const uint8_t *, uint32_t)`: an OGWire
`NativeProviderCall` request and an `OG_BYTES` reply containing OGWire
`Result<WireValue>`, borrowed until the next library call. The shell copies the
reply; an unavailable library is an error value, distinct from a null payload.
ECS columns and packed records remain native memory views. Their layouts are
reflection-derived; query pages, column descriptors, partial-write ranges and
resource-copy envelopes use IDL-generated OGWire records. System time-scale
facts travel in the typed callback payload, not a separate shared header.

**Providers.** [`@origingame/engine/provider`](../packages/engine/src/provider.ts)
is the host contract. A page or native shell chooses platform, room, session
and content providers; game code does not. Providers own URLs and credentials,
return opaque game-scoped IDs, answer each request once (telemetry never), and
answer unadvertised methods `unavailable`. A published page never fakes money.
`checkPlatformProvider` lets provider authors check the contract.

The IDL's `platform.rs` owns service methods and error vocabulary. The shell
maps Player methods to it; [web export](web-export.md#platform-services) owns
that mapping. `og.PlatformGrants` records delivery, never proof of payment.
Entitlements are the host's answer. Ads pause play and answer after resume.
Notices arrive at the next tick's start. Peer-local platform answers must not
write shared lockstep state. Local development and playtests can use the
deterministic fake, never a published payment substitute.

**Rooms.** The engine queues `create`, `join`, `quick`, `leave`, `send`; the host
delivers `joined`, `peer_joined`, `peer_left`, `message`, `left`, `error`.
[`og-net/src/protocol.rs`](../crates/og-net/src/protocol.rs) owns the shapes.
Peer numbers start at zero in join order and are not reused. Each sender's
messages arrive in order, followed by its departure. `og.` channels are
engine-only. Game messages are limited to 64 KiB; engine messages to 16 MiB.
`og relay` provides native/self-hosted rooms; the web Player can provide
`room.*`. Relay clients reconnect and rejoin; sends while disconnected are not
retained. A web Play link's `?room=` requests a join.

**Game server.** A project may declare an optional `server` block in
`project.ts` (`entry`, `contract`, `db`). Pure contract (`defineContract`) and
database (`defineDatabase`) declarations from `@origingame/engine/schema` are
evaluated by `og-cook`'s closed realm to emit `.og/types/server/index.d.ts`
(augmenting `@origingame/engine/server-client`) and an isolated `server/`
checker target. Game code calls `og.server` (`query`, `mutate`, `action`,
`result`, `notice`, `info`); requests and replies cross the host ABI in OGWire,
arrive at fixed tick boundaries (`og.ServerAnswered`, `og.ServerNotice`), record
into `og.platform.journal`, and are withheld from shared lockstep write systems.
[`@origingame/engine/server`](../packages/engine/src/server/index.ts) runs on
Bun with standalone HS256/JWKS authentication, zero-trust schema validation,
ACID mutations with idempotency keys and transactional outbox WebSocket notices,
leased crons, and a forced-index database layer (`bun:sqlite` WAL by default,
`Bun.sql` PostgreSQL via `--database-url`, declarative schema diff that refuses
destructive changes without `--allow-data-loss`). `og dev` and `og dev --web`
start and hot-reload the server alongside the game (proxying `/_server/*` on
the same origin for web), `og test` runs an isolated `:memory:` server per
playtest, `og build` emits `dist/server/server.js`, and `og serve` hosts `dist/`
and its backend standalone.

### 2.9 The video producer

`og render` plays a command script at the fixed tick and captures frames and
optional offline-mixed audio. `frames.json` records ticks and hashes;
`--contact-sheet` produces labelled review frames. ffmpeg encodes the result.
`og inspect video` extracts timestamped samples, cuts and palettes without
choosing a segment or scoring taste. Paid asset generation remains outside
the engine. Checked video declarations cook to textures or streamed chunks;
the tick owns playback time and decoding is presentation.

### 2.10 Lockstep

Every peer runs the world; a room carries inputs, commands and hashes.
`og.net` gates ticks on seat inputs. Rollback mode predicts within the game's
limit, restores a snapshot on a wrong prediction and resimulates. Only confirmed
ticks are compared. Peer-local input, room and platform state is excluded from
the shared hash. Authority snapshots support start, late join and rejoin;
desync diagnostics identify the first differing tick and fields.

### 2.11 Model review

Development camera commands and turntables capture models without changing
simulation. `og inspect compare` reports measurements and makes a comparison sheet;
the reviewer chooses thresholds and judges the image.

### 2.12 Shared worlds

`og-shared` is authoritative shared presence, separate from lockstep. Each
client simulates locally; the server validates avatar proposals, filters by
interest, and sends binary snapshots. Shared objects use expected mutation
counters; they are not an engine format version. The server can persist objects.
`og world-server` owns serving, token verification, health, metrics and draining.
The host supplies endpoints and tokens, with no built-in platform issuer.
Session providers select WebSocket or WebTransport; host input is replayable
without retaining the credential in the journal.

## 3. API surface

### 3.1 One IDL, all hosts

[`og-api`](../crates/og-api/README.md) describes Rust-as-IDL and generation.
`og-idl` parses the parts listed in `api/mod.rs` with `syn`. Declarations,
bindings, OGWire readers/writers, schemas and wiki are generated together.
They are ignored build outputs, generated before compilation and packaging.
A binding available on one host but not another
is a bug; backend restrictions are capabilities.

### 3.2 TypeScript API

Records, typed component views and desc objects expose engine memory and
operations. Desc fields are optional with explicit defaults; errors are values.
Generated OGWire readers validate supplied desc fields against their declared
types, including scalar kinds, list element types and enum tags; malformed
values are refused rather than coerced through JSON. Omitted fields retain
their declared defaults.
IDL structs marked `#[og::strict]` reject unknown fields and accept supplied null
only for a declared `Option<T>`. Startup options and project startup structs are
strict: omit absent fields, including `CreateOptions.project`, instead of null.
Native JSON adapters preserve whole open numbers within the signed or unsigned
64-bit integer range as JSON integers, except negative zero. Startup presence
and lockstep protocol fields retain their integer meaning after OGWire.
Generated declarations and `og check` are the authority for accepted inputs.

### 3.3 Command channel

Commands schedule input and inspect or change the world at tick boundaries.
`og run`, playtests, replay and capture use the same channel. Commands report
what happened, not a qualitative score.

### 3.4 Probe

Development builds expose the command channel, dumps, capture and probe from
the first frame. The transport-neutral native entry is JSON-RPC; the web shell
bridges asynchronous Worker calls. Handshakes use exact engine build identity.
Publish compiles out tool-only members, retaining the player surface.
See [`og-probe`](../crates/og-probe/README.md) and
[the web wire](web-export.md#the-og-probe-wire).

### 3.5 Hot reload

`og dev` watches the game and reloads checked changes; `og dev --web` serves the
browser development build. Runtime edits and source edits remain separate.

### 3.6 Inspector and gizmos

Reflection supplies editable fields and diagnostics. Picking carries source
provenance; UI picking also carries the element's rectangle and style rules.
The inspector edits memory, and prefab revert restores cooked values in memory.
There is no inspector source-save or prefab-apply protocol.

## 4. Play surface

The engine's shell owns the exported page, boot progress, play gate, audio
unlock, canvas and lifecycle. The platform Player is a host provider, framed
or top-level, not a second game implementation. [Web export](web-export.md)
states the hosting and origin checks.

## 5. Executors

Native headless execution powers scripted runs and playtests. A missing GPU
does not prevent simulation, but frames stay unchecked. `og test --json`,
`og build --json`, `og inspect project --json` and `og probe` are platform contracts;
their outputs are owned by the command implementations and generated types.
Use command help for options, not a second author manual.

`crates/og-cli/src/spec.rs` owns the command tree, scopes, arguments and MCP
schemas. CLI help and in-process MCP tools consume that tree. The launcher's
project-input/boolean table is generated by `og api gen` during the build.
External file inputs and outputs declared by the spec resolve
against the caller's working directory before project selection changes cwd;
project-owned edit destinations and content IDs remain project-relative.
MCP returns declared image outputs as deduplicated PNG blocks. Author commands
resolve `--project` to the nearest project marker; repository maintenance
commands are excluded from game-author MCP discovery. `og check` owns static
content contracts and budgets; `og doctor` owns host readiness and engine pin
compatibility. `og session` owns persistent project/port game processes and
their bounded logs. `session warm` prepares the bundle and warms the reusable
execution host without starting a game; `start` owns the selected probe port.
Status, logs and stop read the saved owner without evaluating `project.ts`.

Default creation supplies only navigation. `og add kit` copies a compatible
kit's TypeScript gameplay, content, HUD and smoke playtest into the project;
`og create --kit` chains that operation. The project owns and edits these
files. Kit sources live in `templates/kits/` and ship under `create/kits/`.

## 6. Failure modes

Malformed content, stale blobs, invalid handles and unsupported operations
return diagnostics. Exact build mismatches require the matching engine;
there is no format migration or fallback reader. Crashes and unrendered frames
are not passing results. [CI](ci.md) owns reporting and verification.
