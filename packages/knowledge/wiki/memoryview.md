<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `memoryview` module

OGWire metadata around shared native memory. Column and record bytes remain

memory views; their headers and update ranges use these generated records.

- **TypeScript**: functions are none at module level (its members live on the types below); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! OGWire metadata around shared native memory. Column and record bytes remain
//! memory views; their headers and update ranges use these generated records.
#![og::module(memoryview)]
  // declarations follow, each on its own page
```

<sub>Module `memoryview` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`SystemTimeScale`](memoryview/type-SystemTimeScale.md) | struct |  | Time-scale facts delivered to a system callback. |
| [`MemoryArchetype`](memoryview/type-MemoryArchetype.md) | struct |  | One archetype's shared-memory views. |
| [`MemoryQueryPage`](memoryview/type-MemoryQueryPage.md) | struct |  | A page of query metadata written to the shared buffer as OGWire. |
| [`MemoryRange`](memoryview/type-MemoryRange.md) | struct |  | A named component field's native byte range in a partial write. |
| [`MemoryColumn`](memoryview/type-MemoryColumn.md) | struct |  | One zero-copy column's metadata; the column bytes are not serialized. |
