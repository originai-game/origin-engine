<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerCallKind"></a>

### `ServerCallKind` (enum)

Server call kind: read-only query, transactional mutation or external action.

A string: one of the variants below. The zero value is `"query"`.

| Variant | Doc |
|---|---|
| `"query"` | Read-only database query. |
| `"mutation"` | Atomic transactional database mutation. |
| `"action"` | External I/O action that may run queries and mutations. |

```rust
/// Server call kind: read-only query, transactional mutation or external action.
pub enum ServerCallKind {
    /// Read-only database query.
    query,
    /// Atomic transactional database mutation.
    mutation,
    /// External I/O action that may run queries and mutations.
    action,
}
```

<sub>Module `server` line 7</sub>
