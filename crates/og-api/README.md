# og-api

The engine's public contract, declared as Rust-as-IDL in [`api/`](api/) and
parsed offline by `og-idl`, which generates host traits, OGWire codecs,
TypeScript declarations, schemas and the wiki. `og-runtime` implements the
bindings; the web, napi and C hosts adapt them. Generated files are ignored
build outputs; never hand-edit them.

```sh
sh scripts/gen-api.sh          # bootstrap without an engine host
./target/debug/og api gen
./target/debug/og api check    # validates inputs, not file drift
```

See [design](../../docs/design.md#31-one-idl-all-hosts).
