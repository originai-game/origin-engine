# Tiled terrain

A generated terrain larger than one field (`generate.detail`): a macro level
over the 2048 m island and 4 × 4 detail tiles of 2 m samples, cooked joined
and streamed as one terrain. `tests/views.og.ts` captures the overview, the
oblique over a tile corner, eye level and a ridge for frame review.

The first cook generates every tile (minutes in a debug build); later cooks
read the stage cache under `.og/`. The layer textures are `showcase/open-world`'s,
pinned by the same blobs (`LICENSES.md`).
