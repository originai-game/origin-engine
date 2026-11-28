<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-Query"></a>

### `Query` (interface)

A set of matched archetypes. Iterate archetypes, never entities one by one.

```rust
/// A set of matched archetypes. Iterate archetypes, never entities one by one.
#[og::custom]
pub trait Query {
  // members follow, each quoted below
```

<sub>Module `world` line 503</sub>

<a id="member-Query-archetypes"></a>

#### `Query.archetypes`

The matched archetypes this tick.

```ts
Query.archetypes(): readonly ArchetypeView[]
```

**Returns** `readonly ArchetypeView[]`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The matched archetypes this tick.
#[og::host(false)]
fn archetypes() -> List<ArchetypeView>;
```

<sub>Module `world` line 506</sub>

<a id="member-Query-count"></a>

#### `Query.count`

The number of matched entities.

```ts
Query.count(): number
```

**Returns** `number`.

Binding symbol `og_query_count` · publish builds: kept

```rust
/// The number of matched entities.
fn count() -> u32;
```

<sub>Module `world` line 509</sub>
