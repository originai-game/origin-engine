<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`memoryview`](../memoryview.md) · [index](../index.md)

<a id="type-MemoryRange"></a>

### `MemoryRange` (struct)

A named component field's native byte range in a partial write.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `offset` | `number` | `0` | — | — | — | Byte offset within the packed component. |
| `size` | `number` | `0` | — | — | — | Bytes to copy from shared memory. |

```rust
/// A named component field's native byte range in a partial write.
pub struct MemoryRange {
    /// Byte offset within the packed component.
    pub offset: u32,
    /// Bytes to copy from shared memory.
    pub size: u32,
}
```

<sub>Module `memoryview` line 39</sub>
