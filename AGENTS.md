# Origin Engine

Rust engine, TypeScript API and games. Facts live where they are owned:
`og api`, command help, and the header of the file that owns them. The
repository holds no manuals.

## Ownership

- The engine defines each service interface and ships a default; the
  platform plugs in. No engine code names a platform.
- Platform contracts change only in coordination with the platform, as a
  breaking commit:
  - `packages/knowledge/scripts/{mount,lib,brief}.ts` exports and
    `@origingame/engine/provider`;
  - a release's `manifest.json` and the package's `knowledge/` paths;
  - scaffold `og-project.json`, `project.ts` (`defineProject`) and
    `og inspect project --json`;
  - `og test --json`, `og probe`, `og build --json`,
    `og create --look --premise --no-prompt`, outputs in `dist/` and `og-out/`,
    and the launcher's install events.
- Author documentation is `og api` and command help; add no manuals or skills.
- `showcase/` stands apart: no command, check or release reads it, and it is
  no example to copy. A landing never runs its games or waits for them:
  whoever changes a game runs `showcase/check.sh` on it by hand.

## Principles

- The engine supplies mechanisms and facts; the game decides. No command
  judges taste.
- Fix at the root, never in a game, fixture or test.
- One implementation: no aliases, shims or version numbers. A game-visible
  change is a `!` commit saying what to write instead.
- Split by responsibility, never by size. Optimisations never remove features.
- Frames are judged by eye on a hardware GPU, never by pixel difference.

## Architecture

Deterministic: rendering never feeds back into simulation.

## Building and checking

Run `scripts/check.sh` before handoff, one Cargo command at a time. Tests
guard contracts only. One Cargo target directory per checkout: never set a
private `CARGO_TARGET_DIR`. When disk runs short, clear the build caches in
your own checkout's `target/`, never while a build or test runs there.

## Landing

- Logical commits; a file move is its own commit. Frames of a rendering
  change are reviewed on a GPU; a new look needs the owner's approval.
- Plans and reports go in Amp artifacts; landings to Slack `#engine-dev`.
- Never kill a process you did not start.
