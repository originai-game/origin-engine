# og-cli

The `og` executable. Commands live in `src/commands/`; TypeScript tools run
from `packages/engine/src/node/` using Bun. Package discovery checks
`OG_ENGINE_PACKAGE`, the project's engine package and the checkout.
Use `og --help` and each command's help for the current command surface.

`src/relay.rs` forwards SIGINT, SIGTERM and SIGHUP to child tools. `og dev`
owns its game process group and stops the group on exit; SIGKILL cannot be
forwarded. Device runs let their Bun tool clean up browser/ADB resources.
Integration tests under `tests/cli/` use the built executable, never invoke
Cargo themselves. [CI](../../docs/ci.md) owns build and test commands.
