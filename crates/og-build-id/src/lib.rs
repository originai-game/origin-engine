//! Exact source-derived engine and cook build identities.
//!
//! Only top-level host and CLI crates (`og-cli`, `og-host-node`, `og-host-web`,
//! `og-host-c`) depend on this crate and call [`init`] on startup. Keeping the
//! workspace-wide build script here prevents every source edit from
//! invalidating `og-core` and recompiling the library graph.

/// Exact source-derived SHA-256 identity of the engine build.
pub const ENGINE: &str = env!("OG_BUILD_ID");

/// Content hashes of the cook's 19 source areas, never hand-bumped revisions.
pub const COOK: [&str; og_core::build_identity::COOK_COUNT] = [
    env!("OG_BUILD_BLOB"),
    env!("OG_BUILD_TEXTURE"),
    env!("OG_BUILD_MODEL"),
    env!("OG_BUILD_ANIM"),
    env!("OG_BUILD_FRACTURE"),
    env!("OG_BUILD_AUDIO"),
    env!("OG_BUILD_FONT"),
    env!("OG_BUILD_VIDEO"),
    env!("OG_BUILD_VECTOR"),
    env!("OG_BUILD_SCENE"),
    env!("OG_BUILD_DATA"),
    env!("OG_BUILD_NAV"),
    env!("OG_BUILD_LOOK"),
    env!("OG_BUILD_SHADER"),
    env!("OG_BUILD_UI"),
    env!("OG_BUILD_EFFECT"),
    env!("OG_BUILD_LIGHTING"),
    env!("OG_BUILD_TERRAIN"),
    env!("OG_BUILD_HLOD"),
];

/// Registers the exact source-derived build identities in `og-core`.
pub fn init() {
    og_core::build_identity::register(ENGINE, &COOK);
}
