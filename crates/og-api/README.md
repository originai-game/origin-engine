# og-api

The engine's public API, declared once in `api/`, the generators that
turn it into everything else (design §3.1), and the host-neutral runtime both
hosts wrap. Four crates, so that an edit rebuilds only what compiles it:

| Crate | Holds | Depends on it |
|---|---|---|
| `og-idl` (`crates/og-idl`) | the IDL's model, validator and generators: `read`, `generate`, `write`, `check` | `og` (`og api gen`, `og api check`) |
| `og-records` (`crates/og-records`) | the record and column tables (`RECORDS`, `COLUMNS` and their decl types), which `og_api::host` re-exports; no dependencies | `og-api`, `og`'s cook |
| `og-api` (this crate) | `api/`, generated host traits and typed `OGWire` binary codec; depends on `og-records`, glam and serde_json (for external JSON boundaries) | both hosts, `og-runtime`, pure generators |
| `og-runtime` (`crates/og-runtime`) | the host-neutral runtime the traits call (below) | both hosts |

`og api gen` rewrites only a file whose bytes change, and the generated Rust
carries no IDL prose (a trait method names its TypeScript path; the docs
live in `api/<module>.rs`, the `.d.ts` and the wiki). So a doc-only IDL edit
rewrites the TypeScript, schema and wiki outputs and rebuilds no crate; an
edit to a component field's doc rewrites `RECORDS` (the runtime's
reflection serves it; each doc is written `doc!("...")`, empty with
og-records' `publish` feature, which og-api's forwards to, so a published
game's wasm carries none) and rebuilds the hosts and the cook; an edit that
changes the traits and not the records rebuilds the hosts and not the cook;
a generator edit rebuilds
`og-idl` and `og` only. There is no build script: the outputs are committed
and `og api check` (the gate's drift step) holds them to the IDL.

| Output | Path | Consumer |
|---|---|---|
| TypeScript declarations | `packages/engine/types/index.d.ts` | game code, the shell, the knowledge package |
| runtime binding table | `packages/engine/types/bindings.json` | the TypeScript runtime of both hosts |
| JSON Schema + API catalog | `packages/engine/schema/api.schema.json` | the platform's knowledge package, the wiki generator |
| host traits | `crates/og-api/src/generated/host.rs` (`og_api::host`) | `og-host-web`, `og-host-node`, `og-host-c` implement them |
| typed binary wire codec | `crates/og-api/src/generated/wire.rs` (`og_api::wire`) | runtime and cook generators share IDL defaults, validation and `OGWire` binary encoding/decoding |
| record and column tables | `crates/og-records/src/generated/records.rs` (`og_records`, re-exported as `og_api::host::RECORDS`, `COLUMNS`, ...) | `og-runtime`'s reflection, `og`'s cook |
| wasm-bindgen glue | `crates/og-host-web/src/generated/glue.rs` | the web host's exports |
| napi glue | `crates/og-host-node/src/generated/glue.rs` | the native host's exports |
| C ABI glue | `crates/og-host-c/src/generated/glue.rs` | the C / Hermes host's exports |
| host ABI interface | `packages/engine/src/generated/abi.ts` | the TypeScript runtime (`HostAbi`, `SYMBOLS`) |
| wiki: module/member, file input and component references, and `search.tsv` | `packages/knowledge/wiki/` | agents, through `og api find` / `og api show` / `og api list` and `@origingame/engine` |

Every generated file's header names `crates/og-api/api/`. Wiki pages quote each declaration's Rust IDL text
with the line it starts on, its TypeScript form, its docs, its fields' defaults, ranges and
units, and its binding symbol; `index.md` maps every module, type, function
and member to its anchor (`crates/og-idl/tests/wiki.rs` holds the quotes to
the IDL and every link to an anchor). `og api gen` writes them (`--wiki`
writes the wiki alone and removes a page whose module is gone); `og api check`
regenerates into a temporary directory and fails on any difference, including
a file in one of the generated directories (`og_idl::OUTPUT_DIRS`) that the
generator does not write.

```
og api gen          # after editing crates/og-api/api/<module>.rs
og api gen --wiki   # the wiki pages alone
og api check        # CI: exit 1 and the differing files on drift
```

## The Rust IDL (`crates/og-api/api/`)

`api/mod.rs` lists the part files in declaration order in `pub const PARTS: &[&str]`.
`prelude.rs` carries the `#![og::package("@origingame/engine")]` attribute,
top-level `//!` docs, and `#[og::unit] pub struct <name>;` unit declarations.
Each `<module>.rs` opens one module with `#![og::module(<name>, ...)]` and its
`//!` module docs. A large module continues in `<module>_<subject>.rs` parts
listed right after it (`render.rs` then `render_effects.rs`, `render_looks.rs`, ...;
`physics.rs` then `physics_characters.rs`, ...; `ui_core.rs` and its parts),
each beginning with `#![og::part(<module>)]`. Edit the part that holds the item;
append a new module's filename to `PARTS` in `api/mod.rs`.

All IDL files are standard `rustfmt`-formatted Rust syntax parsed offline by
`og-idl` with `syn` v2 (never compiled as a proc-macro):

- `///` and `//!` doc comments provide all descriptions (multiple lines join as paragraphs).
- Module inner attributes: `#![og::module(name, place = namespace|root|top, publish = false, split(mod), core(Item1, Item2))]` and `#![og::part(module)]`.
- Item attributes: `#[og::aliases("...")]`, `#[og::handle]`, `#[og::desc]`, `#[og::component]`, `#[og::resource]`, `#[og::event]`, `#[og::split(mod)]`, `#[og::union(tag = "kind")]`, `#[og::column(array = ..., stride = N, capacity, list, value = ...)]`, `#[og::callback]`, `#[og::value]`, `#[og::returns("...")]`, `#[og::publish(false)]`, `#[og::host(false)]`, `#[og::custom("...")]`.
- Field / parameter / variant attributes: `#[og::group("Heading", "optional doc")]`, `#[og::default(...)]`, `#[og::min(N)]`, `#[og::max(N)]`, `#[og::step(N)]`, `#[og::unit(name)]`, `#[og::worldspace]`, `#[og::label("...")]`, `#[og::tunable]`, `#[og::readonly]`, `#[og::weak]`, `#[og::optional]`, `#[og::flatten]`, `#[og::name("...")]`, `#[og::pattern("...")]`, `#[og::prop]`.
- Errors and wiki citations name the part file and its 1-based line number.

Two metadata features keep entries short and the entry point narrow:

- `#[og::group("Heading", "optional doc")]` on a struct or record field: the fields
  from it to the next group form a section of the wiki's field table and sit
  under a `// ── Heading ──` comment in the `.d.ts`. Groups never reorder a
  record's fields (the order is the layout).
- `core(name, ...)` in `#![og::module(...)]`: its core tier, the items game code uses.
  `og api show <module>` lists only these (`--all` lists every member).
  The rule is data, not taste: `bun scripts/api-usage.ts --core` prints
  each module's core items from resolved-symbol counts over the fixtures,
  looks' sample sets, the skeleton and the examples; a module no game file
  uses has no `core(...)` and lists everything.

`og api check` also reports descriptions over budget (`og_idl::budget`):
an entry's doc text in Unicode characters, its paragraphs summed, at most
600 for modules, functions and types and 300 for fields, params, props,
variants, cases, returns, consts, values and units. A description keeps
what the entry is, its units and defaults, when it errors and its
contract. Author documentation currently consists of this API reference
and `og api find/show`; the guide system is removed pending redesign.
The check fails when more are over than `budget::BACKLOG`, which falls to
zero as the backlog clears; `og api check --budget` lists them.

| Declaration | Rust IDL form | Means |
|---|---|---|
| function / method | `pub fn name<C: AnyComponent>(...) -> Type {}` | a function (or method inside a `pub trait` / `impl Resource`); `#[og::host(false)]` is TypeScript sugar with no binding symbol or trait method |
| value | `#[og::value] pub const name: Type = ();` | a value the TypeScript runtime provides under the module's path (`og.systems.cameras`); no binding symbol |
| parameter | `#[og::default(...)] #[og::optional] #[og::flatten] name: Type` | a parameter; `flatten` spreads a desc's fields into the wire params |
| const | `pub const NAME: Type = value;` | a constant (`u32`, `i32`, `f32`, `f64`, `String`, `bool`, or `List<String>`) |
| handle | `#[og::handle] pub struct Name;` | a generational handle |
| struct / desc | `#[og::desc] pub struct Name { ... }` | plain data; `#[og::desc]` makes every field optional with a default |
| field | `#[og::default(...)] #[og::min(...)] pub name: Type,` | a struct or record field |
| enum | `pub enum Name { Variant, #[og::pattern("fn(${string})")] Pat }` | fixed string variants plus optional template-string alternatives; the first fixed variant is the zero value |
| union | `#[og::union(tag = "kind")] pub enum Name { Case(Payload) }` | a tagged union; the payload is a struct |
| interface | `pub trait Name: Base { #[og::prop] const p: T; fn m(...); }` | an object with properties and methods |
| callback | `#[og::callback] pub fn Name(...) -> Type {}` | a function game code supplies |
| column | `#[og::column(array = TypedArray, stride = N, value = Type)] pub struct Name;` | a column kind: what a component or resource field stores |
| component / resource / event | `#[og::component]` / `#[og::resource]` / `#[og::event]` `pub struct Name { ... }` | reflected records registered by name (resource methods in `impl Name { ... }`) |

### Types

String enums may add `#[og::pattern("prefix(${string})")]` variants.
Each `${string}` hole accepts arbitrary text; the receiving parser must
validate its contents. Literals cannot contain backticks, backslashes,
dollar signs or newlines. Generators emit TypeScript template-string
unions and anchored JSON Schema patterns, escaping regex punctuation.
Patterns do not allocate numeric enum codes: enum columns and explicit
defaults still accept fixed variants only. Both hosts pass strings to the
same runtime parser, without a host-specific pattern implementation.

Type expressions use standard Rust generic syntax (`Map<List<Entity>>`,
`Array<f32, 16>`, `List<f32, 4>`, `str<48>`):

- Scalars: `Void`, `bool`, `i32`, `u32`, `f32`, `f64`, `String`, `Json`, `Bytes`, and the typed
  arrays `Float32Array`, `Float64Array`, `Uint32Array`, `Int32Array`, `Uint8Array`.
- Generics: `List<T>`, `List<T, N>`, `Map<T>` (string keys), `Option<T>` (null when absent),
  `Result<T>` (`{ok, value} | {ok: false, reason}`), `Partial<T>`,
  `OneOf<A, B>`, `Array<T, N>` (a fixed-length tuple of plain numeric data).
- Reflection: `Fields` (a layout), `AnyComponent`, `AnyResource`, `AnyEvent`,
  `AnyReflected` (component or resource), `ComponentType<F>` and
  `ResourceType<F>` (tokens of a layout `F`), `Value<T>` (what a token stands
  for), `View<C>` (a component's typed column views).
- A function may declare generics `<C: AnyComponent>` (or another reflection
  bound, or `Fields`) and use `C` in its signature.
- Documents: a function may declare `<S: ScreenName>` (or `<C: ComponentName>`)
  for a document's name and use `ScreenProps<S>` (`ComponentProps<C>`) or
  `ScreenValues<S>` in its signature; TypeScript reads them from the `UiScreens`
  and `UiComponents` registries that `og ui types` fills per document, and the
  wire carries the name as a string and the props over `OGWire`.
- Text in a component or resource field: a text column (`#[og::column(..., capacity)] pub struct str;`)
  with its capacity in bytes, `pub name: str<48>` (1 to 4096 bytes of UTF-8).
  The TypeScript value is a `string`, the token's field a `FieldSpec<"str">`;
  `bindings.json` and the record table (`FieldDecl.capacity`) carry the capacity
  to the runtime, which stores the field as og-core's `strN`; the schema gives
  it as `x-og-capacity` and the wiki as `str(48)`. A default is one quoted
  string that fits. Anywhere else (events, structs, parameters) text is `String`.
- A component, resource or event name used as a type means its value.

### Validation

`og_idl::parse` refuses an IDL with any of these, each reported with its line:

- grammar errors, unknown keys, malformed type expressions, extra values on a
  declaration line;
- **unknown types** (and wrong arities, `Value`/`View` of something that is
  not a token, `ComponentType` of something that is not a `Fields` generic);
- **duplicate names**: type names across all modules (and against built-ins),
  modules, columns, units, consts, functions in a module, members of an
  interface including inherited ones, fields, params, variants, cases, and
  names that would collide on `og` or among the package's named exports;
- **missing docs** on the API, units, modules, declarations, params, fields,
  props, variants and cases;
- naming conventions: modules lowercase, types and generics PascalCase,
  functions, params, fields, props and units lowerCamelCase, consts
  SCREAMING_SNAKE_CASE, variants and cases lowercase-first;
- component and resource fields whose type is not a declared column kind;
  a text column without its capacity or with one outside 1 to 4096, or
  used outside a component or resource field;
  `tunable`/`readonly` outside them; `optional` outside plain structs (an
  enum may be a column, `column AudioBus { array Uint32Array; stride 1;
  value AudioBus }`: it stores the variant's index, and the generated record
  table carries the variants, which are part of the layout hash);
- desc fields (and record fields) without a zero value or a `default`;
  defaults of the wrong type or outside `min`..`max`; a range on a
  non-numeric field; an unknown unit;
- a const of a type that is not a u32, i32, f32, f64, String, bool or
  `List.String`; a `List.String` const whose value is not one string of its
  members, whitespace-separated;
- a required parameter after an optional one;
- columns whose name is not their value type, whose array cannot hold the
  value's scalars, or whose stride is not the value's scalar count;
- unions whose payload is not a struct or has a field named like the tag;
  `extends` of something that is not an interface;
- a missing `FieldOptions` struct, which the TypeScript generator needs.

`tests/fixtures/` holds one broken IDL per rule family with the expected
diagnostic in its first comment.

## TypeScript mapping

- `place top` modules export their functions by name
  (`import { defineComponent } from "@origingame/engine"`); `place root`
  functions are members of `og` (`og.game`); other modules become
  `og.<module>` namespaces (`og.load.gltf`).
- Every component, resource and event is a token on `og` (`og.Transform`,
  `og.Time`, `og.KeyDown`) and an exported interface of its value
  (`Transform`). Column kinds become factories (`f32()`, `Vector3()`) and the
  `ColumnKinds` table, from which `View<T>` gives each field its typed array:
  `a.column(og.Transform).position` is a `Float32Array` of stride 3.
- Desc structs have every field optional; a desc parameter is optional when
  everything after it is. Other structs are `readonly`, except the math
  values a column stores (`Vector3`, `Quaternion`, ...), which are plain
  mutable data.
- Handles are branded numbers; enums are string-literal unions; unions are
  discriminated on their tag.

`packages/engine/examples/hello.ts` is the design's §3.2 example and
`packages/engine/tests/contract.ts` asserts the declarations' contract with
`@ts-expect-error`; `bun run typecheck` in `packages/engine` checks both, and
`cargo test -p og-idl` runs that check. The runtime in `packages/engine/src/`
types its exports by the generated declarations, so a runtime member that
drifts from the IDL fails the same check.

## Binding symbols

Each callable gets a host symbol: `og_<module>_<fn>` for module functions,
`og_<interface>_<method>` for members and resource methods,
`og_<interface>_get_<prop>` for props, all in snake_case. They are unique;
the validator refuses a declaration that would repeat one.

## Hosts: traits, wire forms, glue

`og_api::host` (generated) has one trait per module with callables
(`WorldApi`, `ProbeApi`, ...; `math` and `time` declare data only) plus
`Lifecycle` (create, destroy, advance, command, frame, write a resource,
a resource's packed layout and its bytes read and written, set the
dispatcher, the shared buffer, a component's number, a query's archetypes
and a view's columns, a component's packed layout and its bytes read and
written), each method named after its binding symbol. `Host` is all of
them. Every trait is implemented once, in `og_runtime::host_impl`, which
each host expands for itself in its `src/host.rs` beside its `Wire` types and
what it does differently (`HostWire`); its generated glue calls each method,
so a member the IDL gains is a build error on every host until it is there.

Every binding crosses in one wire form, identical on both hosts:

| IDL type | Wire (Rust / TypeScript) |
|---|---|
| `bool`, `i32`, `u32` | themselves |
| `f32`, `f64`, handles (`Entity`, `Material`, ...) | `f64` / `number` (handles are exact below 2^53) |
| `String`, enums | `String` / `string` |
| interface objects (`World`, `Query`, `ArchetypeView`, `System`, probes) | `u32` handle (a world and its probes are the engine id) |
| callbacks (`SystemRun`, `CommandHandler`, `FactsFn`) | `u32` id into the runtime's callback table |
| component, resource and event tokens | the schema name (`og.Transform`, `Health`) |
| `Fields`, structs, lists, maps, options, results, unions, `Value`, `Json` | unified `OGWire` binary encoding (`Self::Bytes` / `Uint8Array`): tagged recursive binary values (`og_api::wire::codec` & `packages/engine/src/runtime/wire.ts`) |
| `Uint32Array` (`ArchetypeView.entities`) | `Wire::Array`: a copied `Uint32Array` |
| `Bytes` (`og.load.imageData`'s file), and `Self::Bytes` (the lifecycle's resource bytes, `og_engine_read_resource` and `og_engine_write_resource_bytes`) | a `Uint8Array`, copied: web, wasm-bindgen's `Vec<u8>`; node, a copying `NodeBytes`; C ABI, `OgBytes` |
| `View<C>` (`ArchetypeView.column`, the lifecycle's `og_engine_view_column`) | `Wire::Views`: web, byte offsets into `memory.buffer`; node, one ArrayBuffer per field over the column |
| `Self::Shared` (the lifecycle's `og_host_shared`) | the shared buffer, 65536 bytes both sides see: web, its byte offset in `memory.buffer`; node, an ArrayBuffer JavaScript owns |

What crosses on every system call is numbers in the shared buffer, never
text, and is valid until the next engine call. A system's dispatch has an
empty payload: bytes 0 to 31 hold four `f64` (the time scale, the hit
stop's ticks left, the scaled dt, the scaled elapsed time), and from word 8
its query's archetypes as `og_engine_query_archetypes` writes them (at word
0 when the runtime asks): the archetype count, how many follow, their tick
and the layout epoch, then per archetype its view handle, entity count,
type count and types. A type is a component's number in that world
(`og_engine_component_id`, its schema id index), which is also what
`og_engine_view_column` takes; the runtime keeps the numbers per engine
until the layout epoch moves. `Query.archetypes`, `ArchetypeView.has` and
`ArchetypeView.column` are `host false`: the runtime answers them from the
description.

`world.get` and `world.set` cross the same way, as the component's packed
bytes (the layout a resource's bytes have, `og_engine_component_layout`:
the layout epoch, the component's number, its size and its fields in name
order). `og_engine_read_component` writes an entity's bytes to the start of
the shared buffer; `og_engine_write_component` takes them from there, with
a count and that many `(offset, size)` word pairs from the next word
boundary: the fields the value named, the only bytes it overwrites. Both
answer the layout epoch, or 0 when refused. The runtime decodes and encodes
only what reads the same as the engine's `OGWire` path; anything else (a refusal, an
`Ease` field, a value encoded differently) goes to `og_world_get` and
`og_world_set`, which word every reason, so a Result is the same either way.

Optional parameters are `Option<..>` / `| undefined`. Exports outside
`publish` builds (the commands module, the probe's non-player members) carry
`#[cfg(not(feature = "publish"))]` in the glue; the traits keep them.

Engine-owned records register under dotted schema names (`og.Transform`,
`og.Time`, `og.Rng`; `bindings.json` gives each record's `schema`), so the
TypeScript token and the schema name coincide and never collide with a game's
own PascalCase names.

## The runtime (`og-runtime`)

`og_runtime` is what the trait methods call: declarations recorded in
call order, engines assembled from them, the tick, the dispatcher and the
view tables. Both hosts depend on it; `og-cli` does not.

- **Declarations** (`defineComponent`, `defineResource`, `defineSystem`,
  `og.game`, `og.commands.register`) are recorded per thread before any
  world exists. `og_engine_create(game)` builds an `og_ecs::World`: the
  engine-owned records in IDL order, then the game's components and
  resources in declaration order, then its systems in declaration order with
  `after`/`before` applied (a stable topological order), then its commands.
  The order is a function of the bundle, so both hosts build the same world.
- **Systems**: each is one `og_ecs` system whose closure (`Fn + Send`,
  capturing ids only) calls the host's dispatcher with the system's callback
  id. While it runs, its declared columns are published as view records, and
  a column is borrowed only when the system takes its view (`a.column`),
  held until the system returns, so `world.get`/`world.set` reach a matched
  entity until then; the JavaScript body's calls back into the host are served from the
  running system's `SystemContext`. The TypeScript dispatcher refuses an id it
  has no system for, which fails the tick with the system's name.
- **Views** are stamped. A view handle is valid for the system call it was
  made in (outside systems, until the next structural change) and refused
  after; the TypeScript `ArchetypeView` throws on stale use with its tick and
  system. `Hooks::invalidate_views(moving)` tells the host when views retire
  and whether memory may move next, so a host may keep a column's buffer
  while the column stays put and must detach it before it moves. Every
  structural change outside systems goes through the runtime, and a running
  system's only structural command is `despawn`, which the runtime
  records; a new structural path must call `queued_structural`.
- **Inside a system**, the world serves the system's views, `Time`, `Rng`,
  `alive`, `find`, `nameOf`, `tick`, `has` (from its own views), and through
  `og_ecs::SystemContext`'s packed-byte calls `get`/`set` (immediate),
  `spawn`/`insert`/`remove`/`despawn` (queued, applied when the system
  returns; the system's views retire as moving), `events` (delivered this
  tick), `emit`, and reading and writing any resource; each is refused by
  the context unless the system declared the type among its reads or writes
  (events too). `instantiate` is still refused inside systems (scenes spawn
  between ticks).
- **Modules** (`runtime/modules.rs`): every world gets physics, the UI and
  audio. The schedule is `og.physics.queries` (records the colliders so
  `og.physics.castRay` answers inside systems), `og.ui.begin`, the game's
  systems, `og.ui.end`, `og.physics`, `og.audio`; the `og.ui` state block
  carries the UI's interaction state. The physics profile is `project.ts`'s
  creation form's (`create.form === "2d"` is 2D; options.project); an
  engine without a project is 3D. The options may defer
  `GameDesc.start` to the first tick boundary (`deferStart`: the web Worker
  attaches its canvas first); the web host reports the CSS viewport
  (`og_web_set_viewport`), native hosts use the render target. The UI, the
  screen-space sprites and text (`screen: true`) go to og-render's overlay,
  drawn over the finished frame whatever the camera; the effect resources
  and components are read by `runtime/fx.rs` during extraction.
- Entity names live in the runtime, not in snapshots or the world hash.
- **Feel modules** (`runtime/feel.rs`): `og.tween` (og-tween, writing
  every registered component) and `og.flipbook` (og-anim) run after the
  game's systems and before `og.anim`; `og.tilemap` (adopts og.Tilemap
  entities, keeps their og-tilemap `MapState`, spawns and despawns the
  merged static colliders as edits land) and `og.camera` (applies queued
  `og.camera.shake/punch/kick`, decays trauma, punch and kick by the
  unscaled tick, moves the camera along an og.CameraRail) after it;
  `og.sprite` (afterimage samples, floating text expiry) after physics and
  audio. Each has a state block. A system's `time` carries the time scale
  (`scale`, `hitStop`, `scaledDt`, `scaledElapsed`) in the shared buffer;
  `og.Time` reads the same through `og.TimeScale`. Extraction draws og.Sprite
  rows (their flipbook frame, flips, nine-slice pieces, y sort keys, blob
  shadows and afterimages), floating texts and tile layers (chunks cached
  per layer and rebuilt when a chunk's version moves), gives flashing
  og.Mesh entities their flash in their instance records (as og.Model's:
  one draw with their unflashed twins, the amount continuous), and applies
  trauma shake, punch, kick and og.CameraZone clamping to the frame only.
  Presets (`og.tween.squash`, `flash`) hold their impact for the tick they
  start in. Tested through TypeScript in `packages/engine/tests/feel.test.ts`.
