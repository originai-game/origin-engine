# Advanced Terrain Erosion Filter

Rune Skovbo Johansen, copyright © 2025, [fade approach](https://www.shadertoy.com/view/wXcfWn)
([article](https://blog.runevision.com/2026/03/fast-and-gorgeous-erosion-filter.html)).
Rust port in `crates/og-worldgen/src/terrain/recipe/erosion_filter.rs` from
`ErosionFilter` and `PhacelleNoise` in Luke Mitchell's 2026 [C# translation](https://github.com/lpmitchell/AdvancedTerrainErosion/blob/57e79cc331d17e2a45c897bea9c4c022d1fc5551/package/Runtime/LPMGames.Terrain.Erosion/AdvancedTerrainErosion.cs).
Both methods are MPL-2.0 (`LICENSE`), as identified in their headers and
`THIRD_PARTY_NOTICES.md`. The MIT terrain source and cube mapping are not used.

Changes: seeded integer cell jitter, deterministic engine math, fixed style
parameters, neutral initial fade target and no unused derivative output.
Positive and negative halves of the signed ridge map drive ridge and drainage bands.
