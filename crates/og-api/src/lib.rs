//! Origin Engine `og-api`: the host contract generated from the API declared
//! in `api/<module>.rs`, the traits `og-host-web` and `og-host-node` implement
//! (`og api gen` writes `src/generated/host.rs`), and the engine-owned record
//! tables, re-exported from `og-records`. The IDL, its validator and
//! generators are `og-idl`; the host-neutral runtime the hosts wrap is
//! `og-runtime`. Generated files are ignored build outputs, never
//! hand-edited: `og api gen` writes them (`scripts/gen-api.sh` bootstraps
//! without an engine host) and `og api check` validates the inputs.
//!
//! The unified binary wire codec (`OGWire`) and typed readers/writers are
//! shared by runtime bindings and offline generators, so both consume the
//! IDL's defaults and validation. The cook's record-only consumers still
//! depend on `og-records` directly.

/// Pure input protocol vocabulary shared across domains without sideways deps.
pub mod input;

/// Canonical 256 KiB shared-memory data plane layout (`FrameHeader`, `TickCommandBuffer`).
pub mod shared_layout;

/// Typed wire arguments and `OGWire` / `OGW2` binary codecs.
pub mod wire;

/// The host contract generated from the IDL: the traits `og-host-web` and
/// `og-host-node` implement (`og api gen` writes `src/generated/host.rs`).
#[rustfmt::skip]
#[path = "generated/host.rs"]
pub mod host;

/// The IDL's module constants, generated from `api/<module>.rs`
/// (`og api gen` writes `src/generated/consts.rs`; the TypeScript side's is
/// `packages/engine/src/generated/consts.ts`).
#[rustfmt::skip]
#[path = "generated/consts.rs"]
pub mod consts;
