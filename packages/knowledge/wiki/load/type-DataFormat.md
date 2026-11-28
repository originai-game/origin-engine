<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-DataFormat"></a>

### `DataFormat` (enum)

How og.load.data reads a file.

A string: one of the variants below. The zero value is `"json"`.

| Variant | Doc |
|---|---|
| `"json"` | JSON: og.load.dataJson gives the value. |
| `"bytes"` | Bytes as stored: og.load.dataBytes gives them. |

```rust
/// How og.load.data reads a file.
pub enum DataFormat {
    /// JSON: og.load.dataJson gives the value.
    json,
    /// Bytes as stored: og.load.dataBytes gives them.
    bytes,
}
```

<sub>Module `load` line 812</sub>
