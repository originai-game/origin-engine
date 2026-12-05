# Test fixtures

Small real-stack projects or asset sets for public subsystem contracts, not
game templates. Each runnable project owns playtests under `tests/`, each headed by what it
checks; a README only explains setup the source does not make obvious.
Asset-only fixtures are read by the owning Rust/TypeScript tests.

`scripts/check.sh full --only fixtures` tests changed runnable fixtures and a
fresh creation skeleton. `--all` forces the selection. The scheduler and input
closure live in [`scripts/gate/`](../../scripts/gate/); [CI](../../docs/ci.md)
owns gate commands, assets and unchecked-GPU reporting.

Author content is checked TypeScript; raw binaries are pinned by
`og-assets.json`. Preserve adjacent licence/attribution files. Reference frames
are reviewed on real GPUs; old timings or pixel similarity do not establish
current quality. Run an individual project with `og test tests/fixtures/<name>`.
