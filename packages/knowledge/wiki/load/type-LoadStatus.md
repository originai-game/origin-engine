<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-LoadStatus"></a>

### `LoadStatus` (enum)

Where a load is.

A string: one of the variants below. The zero value is `"pending"`.

| Variant | Doc |
|---|---|
| `"pending"` | Still loading. |
| `"ready"` | Loaded; it can be instantiated. |
| `"failed"` | Failed; og.load.error gives the reason. |

```rust
/// Where a load is.
pub enum LoadStatus {
    /// Still loading.
    pending,
    /// Loaded; it can be instantiated.
    ready,
    /// Failed; og.load.error gives the reason.
    failed,
}
```

<sub>Module `load` line 81</sub>
