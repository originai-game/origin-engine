<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-grid"></a>

### `og.nav.grid`

A grid agents and path queries plan on. Runtime edits (og.nav.setCost) are world state.

```ts
og.nav.grid(world: World, desc?: NavGridDesc): Result<Navigation>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `NavGridDesc` | yes | Its size, cell size, origin and costs. |

**Returns** `Result<Navigation>`: Refused for costs of the wrong length.

Binding symbol `og_nav_grid` · publish builds: kept

```rust
/// A grid agents and path queries plan on. Runtime edits (og.nav.setCost) are world state.
#[og::returns("Refused for costs of the wrong length.")]
pub fn grid(
    /// The world.
    world: World,
    /// Its size, cell size, origin and costs.
    desc: NavGridDesc,
) -> Result<Navigation> {
}
```

<sub>Module `nav` line 572</sub>
