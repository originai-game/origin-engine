# og-api

The engine's public contract, declared in Rust-as-IDL under [`api/`](api/).
The parts listed in `api/mod.rs` are parsed offline with `syn` by `og-idl`;
they are not a separately compiled implementation.

- `og-idl` owns the model, validation and generators.
- `og-records` owns generated record/column tables for reflection and cook.
- `og-api` owns generated host traits, constants and typed OGWire readers/writers.
- `og-runtime` implements the bindings; web, napi and C hosts adapt them.

Structured ABI values use binary OGWire; open payloads use the IDL's recursive
`WireValue`, including exact floats and typed-array kinds. JSON documents and
external provider, Player and probe transports are separate from the engine
ABI. Exact source-derived engine identity pins engine-owned
saves and handshakes; there is no IDL or wire format revision.

```sh
sh scripts/gen-api.sh
cargo build -p og-cli --bin og
./target/debug/og api gen
./target/debug/og api check
```

Generation owns Rust tables/glue, TypeScript declarations, wire codecs,
author schemas and `packages/knowledge/wiki/`. These are ignored build outputs;
never hand-edit them. `scripts/gen-api.sh` bootstraps Rust and TypeScript checks
without building an engine host; the author declarations compile the cook's
real schemas. The package build bootstraps with `og-idl-gen`, then runs its
built `og api gen` for the complete release output, including cooked examples,
presets and launcher metadata. `og api check` validates inputs, not file drift.
Use `og api find` and `og api show` for members and checked author declarations.
Architecture and host ownership are in [design](../../docs/design.md#31-one-idl-all-hosts).
