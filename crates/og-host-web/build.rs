//! Build script for `og-host-web`.
//!
//! Optional capabilities ship as independent `og-cap-*.wasm` `cdylib` modules
//! loaded asynchronously via `CapabilityVTable`, so `og-core.wasm` emits no
//! Binaryen relocation sections (`--emit-relocs`).
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
}
