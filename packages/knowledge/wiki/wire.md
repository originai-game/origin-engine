<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `wire` module

Open OGWire data: natural JavaScript values, with exact floats and typed arrays.

- **TypeScript**: functions are none at module level (its members live on the types below); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
/// Open OGWire data: natural JavaScript values, with exact floats and typed arrays.
pub mod wire {
  // declarations follow, each on its own page
```

<sub>Module `wire` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`WireValue`](wire/type-WireValue.md) | union |  | A recursive open value carried directly by OGWire's primitive tags, never a wrapper object. |
