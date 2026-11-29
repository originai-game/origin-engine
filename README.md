# Origin Engine

A Rust game engine with a TypeScript game API. The same runtime runs natively
and in a browser Worker with an OffscreenCanvas. Game authors use the prebuilt
engine and `og`; they do not build Rust.

## Working on the engine

Run `.agents/setup` to install the checkout's tools and pinned assets. Toolchain
pins and verification commands are in [the local gate](docs/ci.md).

```sh
cargo build -p og-cli --bin og
./target/debug/og api check
scripts/check.sh quick
```

The public API is Rust-as-IDL in `crates/og-api/api/*.rs`, parsed offline by
`og-idl`. `og api gen` generates host bindings, TypeScript declarations, schemas
and the wiki; never edit those outputs by hand. Use `og api find <words>` and
`og api show <name>` to read the API.

## Documentation

- [Design and ownership](docs/design.md): runtime, authoring, determinism and host boundaries.
- [UI](docs/ui.md): retained TSX, components, style packs and accessibility.
- [Art](docs/art.md): looks, asset conformance and generation briefs.
- [Web export](docs/web-export.md): build output, hosting, Player and providers.
- [Release](docs/release.md): signed archives, installs and release procedure.
- [VFX packs](docs/vfx-packs.md): bundled and downloadable effects.
- [Repository rules](AGENTS.md).

## Source map

- `crates/`: engine, host bindings, cook, IDL generator and `og`.
- `packages/engine/`: TypeScript runtime, UI library, browser shell and tools.
- `packages/create/`: project creation and the game skeleton.
- `packages/knowledge/`: generated API wiki, catalogues and platform scaffold payload.
- `packages/design/`: shared design tokens.
- `templates/`: looks, themes, fonts and preview tools, not gameplay templates.
- `tests/fixtures/`: executable subsystem contracts; `showcase/`: complete games.

The engine ships as [signed downloads](https://origingame.ai/downloads/engine/latest/manifest.json),
not npm releases. See [LICENSE](LICENSE) and the asset-specific attribution files
before reusing bundled media.
