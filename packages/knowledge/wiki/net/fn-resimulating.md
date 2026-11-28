<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="fn-resimulating"></a>

### `og.net.resimulating`

Whether the tick running is a rollback's re-simulation: the world was rewound and this tick runs again, so its presentation already happened once. The engine already plays each sound once and snaps the view; a game's own presentation checks this. False in lockstep and alone. Callable from a system.

```ts
og.net.resimulating(world: World): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `boolean`.

Binding symbol `og_net_resimulating` · publish builds: kept

```rust
/// Whether the tick running is a rollback's re-simulation: the world was rewound and this tick runs again, so its presentation already happened once. The engine already plays each sound once and snaps the view; a game's own presentation checks this. False in lockstep and alone. Callable from a system.
pub fn resimulating(
    /// The world.
    world: World,
) -> bool {
}
```

<sub>Module `net` line 307</sub>
