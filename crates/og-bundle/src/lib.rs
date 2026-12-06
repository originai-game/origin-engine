//! Origin Engine `og-bundle`: the cooked bundle's blob formats and the
//! runtime loaders that read what og-cook writes (`docs/design.md` §2.5).
//! Hosts read `cooked/bundle.ogb` and its blobs through [`runtime::Bundle`]
//! without depending on the cook; the container is og-blob's.
//!
//! | module | what it owns |
//! |---|---|
//! | [`format`] | the asset blobs: reflected root and row structs, type hashes, section names |
//! | [`runtime`] | [`runtime::Bundle`] (the manifest as an index), loaders into og-render types and [`runtime::SceneDesc`] |
//! | [`ktx2`] | KTX2 parsing, lossless RGBA8 textures; `.basis` ↔ KTX2 with `basis`/`transcode` |
//! | [`meshopt_codec`] | pure-Rust meshoptimizer vertex and index decoders |
//! | [`qoa`] | the QOA audio codec |
//! | [`opus`] | Opus sounds: Opus packets in self-contained blocks (music and long sounds) |
//! | [`lightmap`] | native baked-lighting records and their KTX2 pages |
//! | [`fx`] | cooked particle emitters, effects, and `.cube` colour tables |
//! | [`look`] | native look values, inheritance, hex colours and `.hex`/`.gpl` palettes; no author parser |
//! | [`shader`] | cooked material shaders and post passes (og-cook compiles them with naga) |
//!
//! Without features it builds for `wasm32-unknown-unknown` (no C).
//! `transcode` adds native Basis Universal transcoding to RGBA8; `basis`
//! the `.basis` → KTX2 wrapping og-cook's encoder uses.

pub use og_blob;
pub mod effect;
pub mod field;
pub mod format;
pub mod fx;
pub mod hlod;
pub mod ktx2;
pub mod lightmap;
pub mod look;
pub mod meshopt_codec;
pub mod motion_action;
pub mod opus;
pub mod qoa;
pub mod runtime;
pub mod shader;
pub mod vfx;
