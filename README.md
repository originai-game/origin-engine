# Origin Engine

A Rust game engine with a TypeScript game API, running natively and in a
browser Worker. Game authors use the prebuilt engine and `og`; they never build
Rust. The engine ships as [signed downloads](https://origingame.ai/downloads/engine/latest/manifest.json).

## Working on the engine

Run `.agents/setup` first; toolchain and gate are in [CI](docs/ci.md).

```sh
cargo build -p og-cli --bin og
./target/debug/og api check
scripts/check.sh quick
```

The API is Rust-as-IDL in `crates/og-api/api/*.rs`; `og api gen` writes the
bindings, declarations and wiki. Read it with `og api find` and `og api show`.

## Documentation

- [Design](docs/design.md), [UI](docs/ui.md), [Art](docs/art.md),
  [Web export](docs/web-export.md), [Release](docs/release.md),
  [VFX packs](docs/art.md#3-effect-packs), [repository rules](AGENTS.md).

## Layout

- `crates/`: engine, hosts, cook, IDL generator and `og`.
- `packages/engine/`: TypeScript runtime, UI, browser shell and tools.
- `packages/create/`, `packages/knowledge/`, `packages/design/`: project
  creation, API wiki and platform payload, design tokens.
- `templates/`: looks, fonts and preview tools.
- `tests/fixtures/`: subsystem contracts; `showcase/`: complete games.

See [LICENSE](LICENSE) and asset attribution files before reusing media.
