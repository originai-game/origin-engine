# og-api

The engine's public contract, declared in Rust-as-IDL under [`api/`](api/).
The parts listed in `api/mod.rs` are parsed offline with `syn` by `og-idl`;
they are not a separately compiled implementation.

- `og-idl` owns the model, validation and generators.
- `og-records` owns generated record/column tables for reflection and cook.
- `og-api` owns generated host traits, constants and typed OGWire readers/writers.
- `og-runtime` implements the bindings; web, napi and C hosts adapt them.

Complex ABI values use binary OGWire. JSON at provider, Player and probe
boundaries is separate. Exact source-derived engine identity pins engine-owned
saves and handshakes; there is no IDL or wire format revision.

```sh
cargo build -p og-cli --bin og
./target/debug/og api gen
./target/debug/og api check
```

Generation owns Rust tables/glue, TypeScript declarations, wire codecs,
author schemas and `packages/knowledge/wiki/`. Never hand-edit generated files.
Use `og api find` and `og api show` for members and checked author declarations.
Architecture and host ownership are in [design](../../docs/design.md#31-one-idl-all-hosts).
