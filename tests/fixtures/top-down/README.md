# Top-down fixture

Real-stack 2D coverage: checked tilesets/maps, keyed GIF animation, atlas packing,
y-sorted sprites, wind-deformed trees, 2D lighting/occluders and Follow2D.
`tests/walk.og.ts` drives steps and tile edits; `tests/sway.og.ts` captures wind.
Commands and invariants belong to `src/main.ts` and those playtests.

`art.ts` prepares map/prop content; raw binaries are pinned in the asset store.
Run `og test tests/fixtures/top-down` from repository root.
