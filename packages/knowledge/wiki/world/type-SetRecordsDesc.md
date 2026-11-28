<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-SetRecordsDesc"></a>

### `SetRecordsDesc` (desc struct)

How SaveEdit.setRecords writes a type.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `into` | `string` | `""` | — | — | — | The type to write them as, one this build declares; empty: the type itself (as this build declares it). |
| `records` | `readonly SaveRecord[]` | `[]` | — | — | — | The new values; a field a record leaves out takes its default, a key the type lacks is refused. |

```rust
/// How SaveEdit.setRecords writes a type.
#[og::desc]
pub struct SetRecordsDesc {
    /// The type to write them as, one this build declares; empty: the type itself (as this build declares it).
    pub into: String,
    /// The new values; a field a record leaves out takes its default, a key the type lacks is refused.
    pub records: List<SaveRecord>,
}
```

<sub>Module `world` line 67</sub>
