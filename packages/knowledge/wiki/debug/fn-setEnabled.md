<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`debug`](../debug.md) · [index](../index.md)

<a id="fn-setEnabled"></a>

### `og.debug.setEnabled`

Show or hide every debug draw and view (`debug:on`, `debug:off`); on by default outside publish builds.

```ts
og.debug.setEnabled(world: World, enabled: boolean): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world drawn in. |
| `enabled` | `boolean` | no | Whether they show. |

**Returns** `void`.

Binding symbol `og_debug_set_enabled` · publish builds: dropped

```rust
/// Show or hide every debug draw and view (`debug:on`, `debug:off`); on by default outside publish builds.
pub fn setEnabled(
    /// The world drawn in.
    world: World,
    /// Whether they show.
    enabled: bool,
) {
}
```

<sub>Module `debug` line 124</sub>
