<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`rng`](../rng.md) · [index](../index.md)

<a id="record-Rng"></a>

### `og.Rng` (resource)

The world's main random stream, seeded from GameDesc.seed (or the replay seed). Its state is part of every snapshot.

Token `og.Rng`, registered under the schema name `og.Rng`; its value type is `Rng`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | read only | The seed the stream started from. |
| `state` | `number` | `0` | — | — | read only | The generator state; snapshot and restore carry it. |

```rust
/// The world's main random stream, seeded from GameDesc.seed (or the replay seed). Its state is part of every snapshot.
#[og::resource]
pub struct Rng {
    /// The seed the stream started from.
    #[og::readonly]
    pub seed: u32,
    /// The generator state; snapshot and restore carry it.
    #[og::readonly]
    pub state: u32,
}
```

<sub>Module `rng` line 48</sub>

<a id="member-Rng-next"></a>

#### `Rng.next`

Uniform in [0, 1).

```ts
Rng.next(): number
```

**Returns** `number`.

Binding symbol `og_rng_next` · publish builds: kept

```rust
/// Uniform in [0, 1).
#[og::custom]
pub fn next() -> f64 {}
```

<sub>Module `rng` line 60</sub>

<a id="member-Rng-range"></a>

#### `Rng.range`

Uniform in [low, high).

```ts
Rng.range(low: number, high: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `low` | `number` | no | The inclusive lower bound. |
| `high` | `number` | no | The exclusive upper bound. |

**Returns** `number`.

Binding symbol `og_rng_range` · publish builds: kept

```rust
/// Uniform in [low, high).
#[og::custom]
pub fn range(
    /// The inclusive lower bound.
    low: f64,
    /// The exclusive upper bound.
    high: f64,
) -> f64 {
}
```

<sub>Module `rng` line 63</sub>

<a id="member-Rng-integer"></a>

#### `Rng.integer`

A uniform integer in [low, high].

```ts
Rng.integer(low: number, high: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `low` | `number` | no | The inclusive lower bound. |
| `high` | `number` | no | The inclusive upper bound. |

**Returns** `number`.

Binding symbol `og_rng_integer` · publish builds: kept

```rust
/// A uniform integer in [low, high].
#[og::custom]
pub fn integer(
    /// The inclusive lower bound.
    low: i32,
    /// The inclusive upper bound.
    high: i32,
) -> i32 {
}
```

<sub>Module `rng` line 72</sub>

<a id="member-Rng-chance"></a>

#### `Rng.chance`

True with probability p.

```ts
Rng.chance(p: number): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `p` | `number` | no | The probability, between 0 and 1. |

**Returns** `boolean`.

Binding symbol `og_rng_chance` · publish builds: kept

```rust
/// True with probability p.
#[og::custom]
pub fn chance(
    /// The probability, between 0 and 1.
    p: f64,
) -> bool {
}
```

<sub>Module `rng` line 81</sub>

<a id="member-Rng-weighted"></a>

#### `Rng.weighted`

An index drawn in proportion to its weight (one draw): `weighted([1, 3])` is 1 three times in four. Zero, negative and non-finite weights are never drawn; -1 when none is positive.

```ts
Rng.weighted(weights: readonly number[]): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `weights` | `readonly number[]` | no | One weight per choice. |

**Returns** `number`.

Binding symbol `og_rng_weighted` · publish builds: kept

```rust
/// An index drawn in proportion to its weight (one draw): `weighted([1, 3])` is 1 three times in four. Zero, negative and non-finite weights are never drawn; -1 when none is positive.
#[og::custom]
pub fn weighted(
    /// One weight per choice.
    weights: List<f64>,
) -> i32 {
}
```

<sub>Module `rng` line 88</sub>

<a id="member-Rng-permutation"></a>

#### `Rng.permutation`

0 to n - 1 in a drawn order (Fisher-Yates, n - 1 draws). A shuffled copy of an array is `rng.permutation(a.length).map((i) => a[i])`.

Also known as: shuffle, random order, Fisher-Yates, shuffle a deck

```ts
Rng.permutation(n: number): readonly number[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `n` | `number` | no | How many indices. |

**Returns** `readonly number[]`.

Binding symbol `og_rng_permutation` · publish builds: kept

```rust
/// 0 to n - 1 in a drawn order (Fisher-Yates, n - 1 draws). A shuffled copy of an array is `rng.permutation(a.length).map((i) => a[i])`.
#[og::aliases("shuffle, random order, Fisher-Yates, shuffle a deck")]
#[og::custom]
pub fn permutation(
    /// How many indices.
    n: u32,
) -> List<u32> {
}
```

<sub>Module `rng` line 95</sub>

<a id="member-Rng-fork"></a>

#### `Rng.fork`

A stream for a subsystem, derived from the seed and a label, so drawing from it leaves the main sequence alone. The same label gives the same stream every time, on every host, wherever the main stream is; og.Rng among a system's reads is enough.

```ts
Rng.fork(label: string): RngStream
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `label` | `string` | no | The subsystem's name, such as `spawner`. |

**Returns** `RngStream`.

Binding symbol `og_rng_fork` · publish builds: kept

```rust
/// A stream for a subsystem, derived from the seed and a label, so drawing from it leaves the main sequence alone. The same label gives the same stream every time, on every host, wherever the main stream is; og.Rng among a system's reads is enough.
#[og::custom]
pub fn fork(
    /// The subsystem's name, such as `spawner`.
    label: String,
) -> RngStream {
}
```

<sub>Module `rng` line 103</sub>

<a id="member-Rng-reset"></a>

#### `Rng.reset`

Return the stream to its seed's first draw, as a fresh start has it: a game's restart (Retry, Play again) calls it so the restarted world draws what a fresh start draws, which a playtest's `restart` check holds it to. Moves the state, so it needs og.Rng among the writes.

Also known as: reseed, restart the random sequence, rewind rng

```ts
Rng.reset(): void
```

**Returns** `void`.

Binding symbol `og_rng_reset` · publish builds: kept

```rust
/// Return the stream to its seed's first draw, as a fresh start has it: a game's restart (Retry, Play again) calls it so the restarted world draws what a fresh start draws, which a playtest's `restart` check holds it to. Moves the state, so it needs og.Rng among the writes.
#[og::aliases("reseed, restart the random sequence, rewind rng")]
#[og::custom]
pub fn reset() {}
```

<sub>Module `rng` line 110</sub>
