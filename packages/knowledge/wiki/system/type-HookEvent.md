<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`system`](../system.md) · [index](../index.md)

<a id="type-HookEvent"></a>

### `HookEvent` (enum)

What a hook reacts to.

A string: one of the variants below. The zero value is `"add"`.

| Variant | Doc |
|---|---|
| `"add"` | The component was added (spawned with, or inserted into an entity without it): the hook runs after it is in place. |
| `"remove"` | The component is being removed (removed, or its entity despawned): the hook runs before it goes, and reads it. |

```rust
/// What a hook reacts to.
pub enum HookEvent {
    /// The component was added (spawned with, or inserted into an entity without it): the hook runs after it is in place.
    add,
    /// The component is being removed (removed, or its entity despawned): the hook runs before it goes, and reads it.
    remove,
}
```

<sub>Module `system` line 63</sub>
