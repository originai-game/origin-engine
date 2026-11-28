<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="fn-capabilities"></a>

### `og.destruction.capabilities`

What destruction does on this device.

```ts
og.destruction.capabilities(world: World): DestructionCapabilities
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `DestructionCapabilities`.

Binding symbol `og_destruction_capabilities` · publish builds: kept

```rust
/// What destruction does on this device.
pub fn capabilities(
    /// The world.
    world: World,
) -> DestructionCapabilities {
}
```

<sub>Module `destruction` line 391</sub>
