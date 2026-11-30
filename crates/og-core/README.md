# og-core

Shared vocabulary: errors, generational handles, reflection, packed values,
deterministic math/randomness/time, byte readers/writers, hashes and collections.
[`src/lib.rs`](src/lib.rs) is the module map; `og-core-derive` implements the
reflection derive. No tick utility reads wall-clock time.

Reflection is the shared schema for ECS, author validation, tooling and API
reference. Packed layouts are little-endian; schema checks own accepted values.
Simulation uses `og_core::math` rather than host transcendental functions.
[`src/build_identity.rs`](src/build_identity.rs) exposes the process-wide
source-derived engine and cook identities registered by `og-build-id` in
top-level hosts and `og-cli`.

Architecture and determinism are specified in [design](../../docs/design.md).
