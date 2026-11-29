# Terrain caves

A tunnel, noise pockets, a sinkhole and an arch carved into a cooked hill by
`og.procgen.terrainVolume` (`lib/cave.ts`, shared by the terrain, the cave
model the navmesh bakes and the game). `tests/caves.og.ts` drops a ball into
the sinkhole, walks an agent into the chamber and captures four views.
Run `og test tests/fixtures/terrain-caves` (`--host web` for the web host).
