//! Source-derived identities shared by every host, independent of target.
//!
//! Top-level entry points (`og-cli`, `og-host-node`, `og-host-web`, `og-host-c`)
//! link `og-build-id` and call [`register`] on startup. Standalone library test
//! binaries that do not link a host fall back to a deterministic fixed-length
//! test identity so edits never force `og-core` and its dependents to rebuild.

use std::sync::OnceLock;

/// Byte length of the hex-encoded SHA-256 engine build identity.
pub const ENGINE_LEN: usize = 64;

/// Number of cook source areas tracked by [`cook`].
pub const COOK_COUNT: usize = 19;

const TEST_ENGINE: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const TEST_COOK: [&str; COOK_COUNT] = [
    "0000000000000000",
    "0000000000000001",
    "0000000000000002",
    "0000000000000003",
    "0000000000000004",
    "0000000000000005",
    "0000000000000006",
    "0000000000000007",
    "0000000000000008",
    "0000000000000009",
    "000000000000000a",
    "000000000000000b",
    "000000000000000c",
    "000000000000000d",
    "000000000000000e",
    "000000000000000f",
    "0000000000000010",
    "0000000000000011",
    "0000000000000012",
];

static ENGINE_ID: OnceLock<&'static str> = OnceLock::new();
static COOK_IDS: OnceLock<&'static [&'static str; COOK_COUNT]> = OnceLock::new();

/// Installs the exact source-derived build identities from `og-build-id`.
pub fn register(engine: &'static str, cook: &'static [&'static str; COOK_COUNT]) {
    debug_assert_eq!(engine.len(), ENGINE_LEN);
    let _ = ENGINE_ID.set(engine);
    let _ = COOK_IDS.set(cook);
}

/// Whether the identities are this build's own ([`register`]), not the test
/// fallback's, which is the same for every source: a result kept under them
/// outlives the code that made it.
pub fn registered() -> bool {
    COOK_IDS.get().is_some()
}

/// Exact source-derived identity of this engine build.
pub fn engine() -> &'static str {
    ENGINE_ID.get().copied().unwrap_or(TEST_ENGINE)
}

/// Content hash of one cook source area (`0..COOK_COUNT`).
pub fn cook(index: usize) -> &'static str {
    COOK_IDS.get().copied().unwrap_or(&TEST_COOK)[index]
}
