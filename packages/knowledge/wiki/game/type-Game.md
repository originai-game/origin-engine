<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-Game"></a>

### `Game` (interface)

A declared game, the bundle's default export.

```rust
/// A declared game, the bundle's default export.
#[og::custom]
pub trait Game {
  // members follow, each quoted below
```

<sub>Module `game` line 590</sub>

<a id="member-Game-tick"></a>

#### `Game.tick` (property)

GameDesc.tick, or 60 when unset. The engine uses the checked project.ts startup tick when supplied by the host, as og run and og build do.

```ts
readonly tick: number
```

Binding symbol `og_game_get_tick` · publish builds: kept

```rust
/// GameDesc.tick, or 60 when unset. The engine uses the checked project.ts startup tick when supplied by the host, as og run and og build do.
#[og::prop]
const tick: u32;
```

<sub>Module `game` line 593</sub>

<a id="member-Game-systems"></a>

#### `Game.systems` (property)

The systems in declaration order.

```ts
readonly systems: readonly System[]
```

Binding symbol `og_game_get_systems` · publish builds: kept

```rust
/// The systems in declaration order.
#[og::prop]
const systems: List<System>;
```

<sub>Module `game` line 596</sub>
