//! Origin Engine `og-probe`: the command channel and the probe, over a world
//! the host owns (IDL `commands`, `probe`).
//!
//! | item | what it is |
//! |---|---|
//! | [`Probe`] | the current RuntimeProbe contract + `hello`, `capture`, `sweep`, `reload`, `snapshot`, `restore`, `dump`, `commands`; the command channel's scheduler and actions |
//! | [`Probe::call`] | the transport-free JSON-RPC 2.0 entry (`call(json) -> json`) |
//! | [`server::ProbeServer`] | the loopback WebSocket at `127.0.0.1:<port>/probe` (feature `ws`, native only) |
//! | [`command`] | the script grammar ([`command::parse`]), registry entries, reports, outputs |
//! | [`hooks`] | what hosts and modules provide: [`Capture`], [`UiTree`] (+ [`StaticUi`]), [`Reloader`] |
//! | [`input`] | [`InjectedInput`], the `Input` resource, the [`InputSink`] seam |
//! | [`Names`] | probe entity ids: names, or `#<index>.<generation>` |
//!
//! Rules: a refusal is `false`/`null` exactly as the current probe contract; a JSON-RPC
//! error is only for a malformed call, an unknown method (`-32601`) or a
//! fault. The probe never writes files and never reads a clock; every call
//! is answered on the world's thread between ticks. With the `publish`
//! feature only the player-facing members answer, and only their code and
//! the command actions that change the world are built in (the members
//! and actions for tools, `describe`, `expect`, `dump_*` and
//! the rest, are compiled out, with what only they read).
//!
//! `hello` requires the exact engine build identity. `ui` and `ui_act`
//! (`src/probe/semantic.rs`) drive the UI by its accessibility tree. The
//! members are declared in `crates/og-api/api/commands.rs` and `probe.rs`;
//! the browser side of the wire is `packages/engine/shell/wire.ts`.

// What only the compiled-out members read is unused in a publish build.
#![cfg_attr(feature = "publish", allow(dead_code, unused_imports))]

pub mod assertions;
pub mod command;
mod describe;
pub use describe::Joints;
pub mod expect;
pub mod frame;
pub mod hooks;
pub mod input;
mod names;
mod probe;
pub mod protocol;
pub mod rpc;
#[cfg(not(feature = "publish"))]
pub mod seam5_hooks;
#[cfg(all(feature = "ws", not(target_arch = "wasm32")))]
pub mod server;
mod value;

pub use command::{
    CommandDesc, CommandInfo, CommandStep, CommandsReport, DumpHandler, Inbox, LogLine, Output,
    ParseError, Payload,
};
pub use expect::{ExpectResult, Status};
pub use frame::Rgba;
pub use hooks::{
    Capture, DrawReason, Drawn, Pick, PrefabEdit, Rebuilt, Reloader, SceneAuthor, SceneView, Seen,
    SeenView, SemanticNode, Shown, ShownJoint, StaticUi, UiElement, UiTree, Viewpoint, pick_ui,
};
pub use input::{InjectedInput, InputSink};
pub use names::Names;
pub use probe::{
    AfterTickFn, BUILD, DeriveFn, ENGINE_VERSION, FRAME_UNCHECKED, GateFn, Heard, InputFilterFn,
    ListenFn, MAX_CAPTURE_EDGE, MAX_CAPTURE_VIEWS, MAX_SNAPSHOTS, MAX_SWEEP_VALUES, MEMBERS,
    PLAYTEST_MAX_TICKS, PROBE_PROGRAM_MAX_OPERATIONS, PUBLISH_MEMBERS, Part, Probe, ReaderFn,
    SweepDesc, TimerFn, UiAct, resource_json, served_members, time_json,
};
#[cfg(not(feature = "publish"))]
pub use probe::{Played, Player, RUN_OPS};
pub use protocol::{DebugView, FrameTelemetry, PROTOCOL_VERSION, ProbeRequest, ProbeResponse};
#[cfg(feature = "schema")]
pub use protocol::{ProbeMemberSchema, member_schema};
#[cfg(not(feature = "publish"))]
pub use seam5_hooks::{Seam5Facts, TableProbe};
