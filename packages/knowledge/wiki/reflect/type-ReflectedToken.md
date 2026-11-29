<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`reflect`](../reflect.md) · [index](../index.md)

<a id="type-ReflectedToken"></a>

### `ReflectedToken` (struct)

Reflected token metadata transported between the runtime and a host.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `ReflectedKind` | `"component"` | — | — | — | Whether the token names a component, resource or event. |
| `name` | `string` | `""` | — | — | — | Registered type name. |

```rust
/// Reflected token metadata transported between the runtime and a host.
pub struct ReflectedToken {
    /// Whether the token names a component, resource or event.
    pub kind: ReflectedKind,
    /// Registered type name.
    pub name: String,
}
```

<sub>Module `reflect` line 16</sub>
