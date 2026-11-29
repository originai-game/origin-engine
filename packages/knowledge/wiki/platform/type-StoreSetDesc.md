<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-StoreSetDesc"></a>

### `StoreSetDesc` (desc struct)

A write to the store.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `key` | `string` | `""` | — | — | — | The key: 1 to 64 of letters, digits, `.`, `_` and `-`. |
| `value` | `WireValue` | `null` | — | — | — | Any JSON value, at most 64 KiB encoded. |
| `revision` | `number` | `0` | — | — | — | Write only if the key is at this revision (a conflict otherwise, whose error carries the revision the key is at now); 0 writes whatever is there (the last write wins). |
| `create` | `boolean` | `false` | — | — | — | Write only if the key has never been written (a conflict otherwise); revision is then ignored. |

```rust
/// A write to the store.
#[og::desc]
pub struct StoreSetDesc {
    /// The key: 1 to 64 of letters, digits, `.`, `_` and `-`.
    pub key: String,
    /// Any JSON value, at most 64 KiB encoded.
    pub value: WireValue,
    /// Write only if the key is at this revision (a conflict otherwise, whose error carries the revision the key is at now); 0 writes whatever is there (the last write wins).
    pub revision: u32,
    /// Write only if the key has never been written (a conflict otherwise); revision is then ignored.
    pub create: bool,
}
```

<sub>Module `platform` line 39</sub>
