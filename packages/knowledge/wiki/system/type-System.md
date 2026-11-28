<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`system`](../system.md) · [index](../index.md)

<a id="type-System"></a>

### `System` (interface)

A registered system.

```rust
/// A registered system.
#[og::custom]
pub trait System {
  // members follow, each quoted below
```

<sub>Module `system` line 126</sub>

<a id="member-System-name"></a>

#### `System.name` (property)

The system's unique name.

```ts
readonly name: string
```

Binding symbol `og_system_get_name` · publish builds: kept

```rust
/// The system's unique name.
#[og::prop]
const name: String;
```

<sub>Module `system` line 129</sub>

<a id="member-System-reads"></a>

#### `System.reads` (property)

What it reads.

```ts
readonly reads: readonly AnyReflected[]
```

Binding symbol `og_system_get_reads` · publish builds: kept

```rust
/// What it reads.
#[og::prop]
const reads: List<AnyReflected>;
```

<sub>Module `system` line 132</sub>

<a id="member-System-writes"></a>

#### `System.writes` (property)

What it writes.

```ts
readonly writes: readonly AnyReflected[]
```

Binding symbol `og_system_get_writes` · publish builds: kept

```rust
/// What it writes.
#[og::prop]
const writes: List<AnyReflected>;
```

<sub>Module `system` line 135</sub>
