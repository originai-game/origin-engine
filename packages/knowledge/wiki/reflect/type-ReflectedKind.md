<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`reflect`](../reflect.md) · [index](../index.md)

<a id="type-ReflectedKind"></a>

### `ReflectedKind` (enum)

The kind of a reflected type token.

A string: one of the variants below. The zero value is `"component"`.

| Variant | Doc |
|---|---|
| `"component"` | A per-entity component record. |
| `"resource"` | A world-owned singleton record. |
| `"event"` | A queued event payload record. |

```rust
/// The kind of a reflected type token.
pub enum ReflectedKind {
    /// A per-entity component record.
    component,
    /// A world-owned singleton record.
    resource,
    /// A queued event payload record.
    event,
}
```

<sub>Module `reflect` line 6</sub>
