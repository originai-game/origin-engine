<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavLinkKind"></a>

### `NavLinkKind` (enum)

How an agent crosses an off-mesh link.

A string: one of the variants below. The zero value is `"jump"`.

| Variant | Doc |
|---|---|
| `"jump"` | Through the air on an arc, in its length over the agent's speed (at least 0.3 s). |
| `"ladder"` | Climbing, at half the agent's speed. |
| `"door"` | Walking through at the agent's speed, while the link is open (og.nav.setLinkOpen). |
| `"teleport"` | At once: on the far side the tick after it is reached. |

```rust
/// How an agent crosses an off-mesh link.
pub enum NavLinkKind {
    /// Through the air on an arc, in its length over the agent's speed (at least 0.3 s).
    jump,
    /// Climbing, at half the agent's speed.
    ladder,
    /// Walking through at the agent's speed, while the link is open (og.nav.setLinkOpen).
    door,
    /// At once: on the far side the tick after it is reached.
    teleport,
}
```

<sub>Module `nav` line 276</sub>
