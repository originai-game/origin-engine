# Side-scroller fixture

Real-stack 2D coverage: keyed GIF flipbooks and sprite graph events, destructible
pixel terrain, 2D lights/shadows, Follow2D, parallax tilemaps and cooked VFX2D.
`tests/slash.og.ts` drives movement and a slash, checks events/destruction and
captures the result. `src/main.ts` owns its commands and assertions.

`art.ts` prepares scene art/import declarations; pinned binaries come from the
repository asset store. It is a subsystem fixture, not a starter game or a
performance baseline. Run `og test tests/fixtures/side-scroller` from repo root.
