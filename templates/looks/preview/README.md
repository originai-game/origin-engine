# Look previews

Engine-rendered scenes show the current look contract, not generated concept
paintings. `preview.json` selects 2D/3D scenes and authored art; `<slug>@<view>`
selects a drawing of the same look, not a variant. `realistic-default` has no
look. [Art](../../../docs/art.md) owns the catalogue and conformance contract.

`render.ts` prepares/cooks scenes and captures looks or creation preview slots.
`--view <view> --screens` includes title, play HUD and results; `--stage-only`
prepares without a renderer. Rebuild `og` after changing embedded presets.

```sh
mkdir -p target/look-previews
ln -f target/debug/libog_host_node.so target/look-previews/og-host.node
OG_NATIVE_ADDON=$PWD/target/look-previews/og-host.node OG_ENGINE_PACKAGE=$PWD/packages/engine \
  bun templates/looks/preview/render.ts --webp
```

Run from the repository root with the matching `og` and native addon built.
Frames go under `target/look-previews/frames/`. Use the tool's help/source for
selection flags. Release previews are drawn by the exact packed engine on a
real GPU through `release.sh previews`, not substituted from checkout images.

`2d/tools/art.ts` prepares authored art from knowledge's art briefs. Generated
answers and its run log stay under ignored `target/look-previews/raw/`;
accepted art is pinned in the asset store. `heroes.ts` captures a showcase in
scratch copies under `target/look-previews/heroes/`, changing only its look.
It does not rewrite the showcase. Source-owned climate/exposure can override
look settings, so inspect captures rather than assuming every preset is visible.
