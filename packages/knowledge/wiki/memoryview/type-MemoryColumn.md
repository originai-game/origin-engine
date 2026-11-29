<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`memoryview`](../memoryview.md) · [index](../index.md)

<a id="type-MemoryColumn"></a>

### `MemoryColumn` (struct)

One zero-copy column's metadata; the column bytes are not serialized.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `address` | `number` | `0` | — | — | — | Native pointer or wasm byte offset, an integer at most 2^53 - 1. |
| `length` | `number` | `0` | — | — | — | Column size in bytes. |
| `writable` | `boolean` | `false` | — | — | — | Whether the runtime borrowed this column for writing. |

```rust
/// One zero-copy column's metadata; the column bytes are not serialized.
pub struct MemoryColumn {
    /// Native pointer or wasm byte offset, an integer at most 2^53 - 1.
    pub address: f64,
    /// Column size in bytes.
    pub length: u32,
    /// Whether the runtime borrowed this column for writing.
    pub writable: bool,
}
```

<sub>Module `memoryview` line 47</sub>
