<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`system`](../system.md) · [index](../index.md)

<a id="type-HookDesc"></a>

### `HookDesc` (desc struct)

A hook's event and declared access.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `on` | `HookEvent` | `"add"` | — | — | — | Add or remove. |
| `reads` | `readonly (AnyReflected \| AnyEvent)[]` | `[]` | — | — | — | What it reads, as a system declares it. |
| `writes` | `readonly (AnyReflected \| AnyEvent)[]` | `[]` | — | — | — | What it writes, as a system declares it. |

```rust
/// A hook's event and declared access.
#[og::desc]
pub struct HookDesc {
    /// Add or remove.
    pub on: HookEvent,
    /// What it reads, as a system declares it.
    pub reads: List<OneOf<AnyReflected, AnyEvent>>,
    /// What it writes, as a system declares it.
    pub writes: List<OneOf<AnyReflected, AnyEvent>>,
}
```

<sub>Module `system` line 71</sub>
