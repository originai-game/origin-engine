# Terrain tile streaming

A terrain and tick-driven height sample for
`packages/engine/tests/terrain-stream.test.ts`. Resident and streamed runs must
produce the same simulation hashes while tile residency changes.
Asset-only: the owning test controls cooking and assertions. See `LICENSES.md`.
