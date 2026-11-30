<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-rig"></a>

### `og.load.rig`

Load a checked file.rig humanoid map for og.anim.retarget and og.anim.humanoid. Its native fields name the scheme, explicit bone overrides and optional ankle heights. Loading the same ID again answers the same handle.

```ts
og.load.rig(world: World, path: string): Result<Rig>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose animation uses it. |
| `path` | `string` | no | The canonical rig content ID, such as base/rigs/strider. |

**Returns** `Result<Rig>`: Refused for a content ID not declared in the bundle or a cook stamp mismatch.

Binding symbol `og_load_rig` · publish builds: kept

```rust
/// Load a checked file.rig humanoid map for og.anim.retarget and og.anim.humanoid. Its native fields name the scheme, explicit bone overrides and optional ankle heights. Loading the same ID again answers the same handle.
#[og::returns("Refused for a content ID not declared in the bundle or a cook stamp mismatch.")]
pub fn rig(
    /// The world whose animation uses it.
    world: World,
    /// The canonical rig content ID, such as base/rigs/strider.
    path: String,
) -> Result<Rig> {
}
```

<sub>Module `load` line 685</sub>
