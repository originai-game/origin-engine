<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-buildings"></a>
### `file:buildings`

Buildings on a terrain's plots: each plot its plots stage laid (`settled.plots` of the cooked terrain, never regenerated) draws a rule by weight among those whose bounds accept it, and its building (og.procgen.building's mechanism) is built on the cooked heights; when it does not fit, the other accepting rules are tried in order, and a plot none fits stays empty. Every building is its own entity (`plot-<n>`, at its footprint's middle on its ground floor): a model per storey (`<id>#building-<n>#storey-<k>`, a primitive per material, each part's material drawn by label from `materials`, never reduced by a prop's face budget), a reflection probe per storey boxed to its rooms, its solid surfaces as one triangle mesh (`<id>#building-<n>#collision`, floors and treads included, which its trimesh og.Collider names and a file.navmesh walks) and each door leaf a child og.Door (kinematic box, og.Interactable, its navmesh link numbered from 1 across the asset, which a navmesh bake seals and links). The pieces its openings, corners and furnishing rules place are one instance set (`<id>#instances`) drawn and collided per kind, as a scatter's. Everything is terrain-local: place this scene where the terrain's entity stands.

Also known as: fill plots with buildings, settlement buildings, village houses, town on terrain, procedural houses, building generator, facades, roofs, interiors

Checked `file["buildings"](input)` declaration from `@origingame/engine/author`.

```ts
/** Buildings on a terrain's plots: each plot its plots stage laid
(`settled.plots` of the cooked terrain, never regenerated) draws a
rule by weight among those whose bounds accept it, and its building
(og.procgen.building's mechanism) is built on the cooked heights;
when it does not fit, the other accepting rules are tried in order,
and a plot none fits stays empty. Every building is its own entity
(`plot-<n>`, at its footprint's middle on its ground floor): a
model per storey (`<id>#building-<n>#storey-<k>`, a primitive per
material, each part's material drawn by label from `materials`,
never reduced by a prop's face budget), a reflection probe per
storey boxed to its rooms, its solid surfaces as one triangle mesh
(`<id>#building-<n>#collision`, floors and treads included, which
its trimesh og.Collider names and a file.navmesh walks) and each
door leaf a child og.Door (kinematic box, og.Interactable, its
navmesh link numbered from 1 across the asset, which a navmesh
bake seals and links). The pieces its openings, corners and
furnishing rules place are one instance set (`<id>#instances`)
drawn and collided per kind, as a scatter's.
Everything is terrain-local: place this scene where the terrain's
entity stands. */
export type Input = ({
/** The material library each part's label draws its material from. */
readonly "materials": (InputDefinitions["ContentRef"]);
/** Each piece kind (an opening's, corner's or furnishing's
`kind`), by index; null places nothing of that kind; absent, no
pieces are placed. */
readonly "pieces"?: ((ReadonlyArray<(((InputDefinitions["ScatterKind"])) | ((null)))> | (number extends ((((InputDefinitions["ScatterKind"])) | ((null)))) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** The rules, in order. */
readonly "rules": (ReadonlyArray<(InputDefinitions["BuildingsRule"])> | (number extends ((InputDefinitions["BuildingsRule"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Seeds the draws (a plot's rule, its building's seed). */
readonly "seed"?: ((number) | (null));
/** The terrain whose plots the buildings fill. */
readonly "terrain": (InputDefinitions["ContentRef"]);
});
export interface InputDefinitions {
/** A rule: which plots it takes and the building it puts on one. */
readonly "BuildingsRule": ({
/** The plot areas it takes, least and most. */
readonly "area"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
/** The building: og.procgen.building's BuildingDesc. Its
footprint, plot and ground are the plot's (left out here) and
its seed is drawn per plot. */
readonly "building": (InputDefinitions["og.BuildingDesc"]);
/** The road frontages it takes (the plot's first edge), least and most. */
readonly "frontage"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
/** Metres the footprint stands in from the plot's front, sides and back. */
readonly "setback"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
/** The steepest plot it takes, in degrees. */
readonly "slope"?: ((number) | (null));
/** Its share among the rules that accept a plot (default 1). */
readonly "weight"?: ((number) | (null));
});
/** A content identity, never a runtime handle or an instruction to evaluate
another entry. The project graph validates names, existence, subresources,
module access and target kinds. A field declares its allowed kinds with
`x-og-ref-kinds` schema metadata, not a second kind inside this token.
`x-og-ref-factories` instead requires an original declaration (no suffix),
for source consumers such as parameterized model programs or theme recipes. */
readonly "ContentRef": ({
readonly "$ogRef": (string);
});
/** A primitive at each copy, scaled with it (og.Collider's fields). */
readonly "ScatterCollider": ({
readonly "height"?: ((number) | (null));
readonly "offset"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "radius"?: ((number) | (null));
readonly "shape": (InputDefinitions["ScatterShape"]);
readonly "size"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
});
/** One kind of copy: what it is and what it is at run time. */
readonly "ScatterKind": ({
/** Whether drawn copies cast shadows (default true). */
readonly "castShadows"?: ((boolean) | (null));
/** The shape a collide kind's copies stand, in the model's space. */
readonly "collider"?: (((InputDefinitions["ScatterCollider"])) | ((null)));
/** How much each drawn copy's brightness varies, as
og.TerrainScatter.colorVariation (default 0). */
readonly "colorVariation"?: ((number) | (null));
/** How far from the camera drawn copies show (default 200). */
readonly "distance"?: ((number) | (null));
/** How far each drawn copy's colour turns warmer or cooler, as
og.TerrainScatter.hueVariation (default 0). */
readonly "hueVariation"?: ((number) | (null));
/** draw (the default; a model): drawn only, by og.TerrainScatter.
collide (a model): drawn, and `collider` stands at each copy.
entity: each copy a scene entity of the target. */
readonly "role"?: (((InputDefinitions["ScatterRole"])) | ((null)));
/** How much og.Wind sways drawn copies, as og.TerrainScatter.sway:
0 still (the default: rocks, lamps, furniture), 1 as it blows
(grass, leaves). */
readonly "sway"?: ((number) | (null));
readonly "target": (InputDefinitions["ScatterTarget"]);
});
readonly "ScatterRole": ("draw" | "collide" | "entity") & (string);
readonly "ScatterShape": ("box" | "sphere" | "capsule" | "cylinder" | "cone") & (string);
readonly "ScatterTarget": ((({
readonly "asset": (InputDefinitions["ContentRef"]);
readonly "kind": ("model") & (string);
})) | (({
readonly "asset": (InputDefinitions["ContentRef"]);
readonly "kind": ("prefab") & (string);
})));
/** A band round a storey's outer walls, cut where an opening crosses it: a plinth, a string course, a cornice. */
readonly "og.BuildingCourse": ({
/** Its bottom above the storey's floor (below 0: down the plinth). */
readonly "bottom": (number);
/** The first storey, from 0. */
readonly "from": (number);
/** Its height. */
readonly "height": (number);
/** Its part's label. */
readonly "label": (string);
/** Metres it stands out of the walls. */
readonly "projection": (number);
/** The last storey. */
readonly "to": (number);
});
/** A building from a footprint (a plot): foundation on the ground, storeys, facades split into parts with openings, a roof, rooms, doors and stairs. The engine lays out what the game states; every number and every piece is the game's. */
readonly "og.BuildingDesc": ({
/** A piece's kind placed at every outer corner of every storey (pilasters, drainpipes). */
readonly "corner"?: (((number)) | ((null)));
/** Bands round the outer walls. */
readonly "courses"?: (ReadonlyArray<(InputDefinitions["og.BuildingCourse"])> | (number extends ((InputDefinitions["og.BuildingCourse"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The facades its walls may take. */
readonly "facades"?: (ReadonlyArray<(InputDefinitions["og.BuildingFacade"])> | (number extends ((InputDefinitions["og.BuildingFacade"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Corners in world x and z (a Vector2's y is z), either way round; the first edge is the front. */
readonly "footprint"?: (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** What it stands on. */
readonly "foundation"?: (InputDefinitions["og.BuildingFoundation"]);
/** The ground under it; absent, it stands at foundation.height. */
readonly "ground"?: (((InputDefinitions["og.SplineGround"])) | ((null)));
/** Its rooms, doors and stairs; absent, its storeys are open. */
readonly "interior"?: (((InputDefinitions["og.BuildingInterior"])) | ((null)));
/** The openings its facades and doors cut. */
readonly "openings"?: (ReadonlyArray<(InputDefinitions["og.BuildingOpening"])> | (number extends ((InputDefinitions["og.BuildingOpening"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The plot it stands on, corners in world x and z, either way round: its outdoor steps stay inside it (straight out, else from a landing along the facade); empty: no bound. */
readonly "plot"?: (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Blocks up the corners; absent, none. */
readonly "quoins"?: (((InputDefinitions["og.BuildingQuoins"])) | ((null)));
/** Its roof. */
readonly "roof"?: (InputDefinitions["og.BuildingRoof"]);
/** Seeds the extra doors' draws. */
readonly "seed"?: (number);
/** Steps down from its ground-floor doors. */
readonly "steps"?: (InputDefinitions["og.BuildingSteps"]);
/** Its storeys, from the ground up. */
readonly "storeys"?: (ReadonlyArray<(InputDefinitions["og.BuildingStorey"])> | (number extends ((InputDefinitions["og.BuildingStorey"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Which facade each wall takes. */
readonly "uses"?: (ReadonlyArray<(InputDefinitions["og.BuildingFacadeUse"])> | (number extends ((InputDefinitions["og.BuildingFacadeUse"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The outer walls' thickness. */
readonly "wall"?: (number);
});
/** An opening's dressing, built as parts: `frame` (its frame and glazing bars), `glass` or `leaf`, `sill`, `lintel`, `canopy`. */
readonly "og.BuildingDressing": ({
/** A glazing bar's width. */
readonly "bar": (number);
/** A canopy over the lintel (or the head); absent, none. */
readonly "canopy": (((InputDefinitions["og.BuildingTrim"])) | ((null)));
/** What fills it. */
readonly "fill": (InputDefinitions["og.BuildingFill"]);
/** The frame's width across its face (0: none). */
readonly "frame": (number);
/** The frame's depth into the wall. */
readonly "frameDepth": (number);
/** Metres the frame sits in from the wall's outer face (the reveal showing in front of it). */
readonly "inset": (number);
/** A lintel over it; absent, none. */
readonly "lintel": (((InputDefinitions["og.BuildingTrim"])) | ((null)));
/** Vertical glazing bars. */
readonly "mullions": (number);
/** A sill under a window; absent, none (a door never has one). */
readonly "sill": (((InputDefinitions["og.BuildingTrim"])) | ((null)));
/** Horizontal glazing bars. */
readonly "transoms": (number);
});
/** A facade: its parts along a wall, left to right seen from outside. */
readonly "og.BuildingFacade": ({
/** Its parts. */
readonly "parts": (ReadonlyArray<(InputDefinitions["og.BuildingFacadePart"])> | (number extends ((InputDefinitions["og.BuildingFacadePart"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
/** One part of a facade's split along a wall. */
readonly "og.BuildingFacadePart": ({
/** Its length. */
readonly "length": (number);
/** The opening at its middle, its index in BuildingDesc.openings. */
readonly "opening": (((number)) | ((null)));
/** How it takes its length. */
readonly "size": (InputDefinitions["og.BuildingSize"]);
});
/** Where a facade goes. Each wall takes the last use naming its storey and side. */
readonly "og.BuildingFacadeUse": ({
/** The facade, its index in BuildingDesc.facades. */
readonly "facade": (number);
/** The first storey, from 0. */
readonly "from": (number);
/** Which walls. */
readonly "sides": (InputDefinitions["og.BuildingSides"]);
/** The last storey. */
readonly "to": (number);
});
/** What fills an opening inside its frame. */
readonly "og.BuildingFill": ("none" | "glass" | "leaf") & (string);
/** The ground under a building and what it stands on. */
readonly "og.BuildingFoundation": ({
/** Metres the foundation reaches below the lowest ground under the footprint. */
readonly "depth": (number);
/** The height for `fixed`, and the height without a ground. */
readonly "height": (number);
/** Which height of the ground the floor stands at. */
readonly "level": (InputDefinitions["og.BuildingLevel"]);
/** Metres the ground floor stands above its level. */
readonly "plinth": (number);
});
/** A group of pieces a room takes, placed whole or not at all: a main piece standing `at` a wall, a corner or the middle, and its satellites round it (a table and its chairs, a bed and its side tables, a sofa facing a low table, a run of counters along a wall). Every piece keeps clear of every passage (each door's swing, as deep as the door is wide, and 0.85 m before it on both sides; a 0.8 m way between each two of the room's doors and stair landings; the stairs and their landings) and `clear` metres from doorways, the stairs and the groups placed before it, and stands under a window only below its sill. Candidates are tried in a seeded order (in the open, nearest the middle first) and the first that fits is taken, up to `count` per room. */
readonly "og.BuildingFurnish": ({
/** Where the main piece stands. */
readonly "at": (InputDefinitions["og.BuildingFurnishAt"]);
/** Metres every piece keeps from doorways (either side), the stairs and the other groups; in the open, from the walls too. */
readonly "clear": (number);
/** The most groups it places in one room. */
readonly "count": (number);
/** The first storey, from 0. */
readonly "from": (number);
/** The main piece. */
readonly "main": (InputDefinitions["og.BuildingFurniture"]);
/** The roles of the rooms it furnishes; empty: every room. */
readonly "roles": (ReadonlyArray<(InputDefinitions["og.BuildingRole"])> | (number extends ((InputDefinitions["og.BuildingRole"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The pieces round it. */
readonly "satellites": (ReadonlyArray<(InputDefinitions["og.BuildingSatellite"])> | (number extends ((InputDefinitions["og.BuildingSatellite"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The last storey. */
readonly "to": (number);
});
/** Where a furnishing group's main piece stands in a room. */
readonly "og.BuildingFurnishAt": ("wall" | "corner" | "middle") & (string);
/** One piece of a furnishing group: its kinds by weight and its `width` × `depth` footprint on the floor (`depth` along the way it faces). */
readonly "og.BuildingFurniture": ({
/** Its footprint along the way it faces. */
readonly "depth": (number);
/** Its height: it stands under a window only if no taller than the sill. */
readonly "height": (number);
/** The pieces, each drawn by weight; empty: nothing stands here (a group with no main piece places nothing). */
readonly "pieces": (ReadonlyArray<(InputDefinitions["og.ModularPick"])> | (number extends ((InputDefinitions["og.ModularPick"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Its footprint across the way it faces. */
readonly "width": (number);
});
/** Which way a satellite faces. */
readonly "og.BuildingGroupFacing": ("toward" | "along") & (string);
/** Which side of a group's main piece a satellite stands at. */
readonly "og.BuildingGroupSide": ("front" | "back" | "left" | "right") & (string);
/** Each storey's floor planned into rooms by recursive cuts square to the front, each cut a partition wall with a door, so every room is reached. The facades are solved first: a cut meets the outer walls between their openings (on a pier), never across the 1.1 m hall behind an outer door, never through the stair well below. */
readonly "og.BuildingInterior": ({
/** The opening of every inner door, its index in BuildingDesc.openings. */
readonly "door": (number);
/** The groups of pieces its rooms take by role, rule by rule in order: each places among what the rules before it placed. */
readonly "furnish": (ReadonlyArray<(InputDefinitions["og.BuildingFurnish"])> | (number extends ((InputDefinitions["og.BuildingFurnish"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The chance two rooms beside one cut, other than the pair it already joins, get a door too. */
readonly "loops": (number);
/** A partition wall's thickness. */
readonly "partition": (number);
/** Each room's share of a storey's floor, in the order they are laid out. */
readonly "rooms": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Stairs up to each next storey; absent, none. */
readonly "stairs": (((InputDefinitions["og.BuildingStairs"])) | ((null)));
});
/** Which height of the ground under a building its ground floor stands at. */
readonly "og.BuildingLevel": ("lowest" | "highest" | "mean" | "fixed") & (string);
/** An opening cut through a wall, with its reveals, and the piece placed in it. */
readonly "og.BuildingOpening": ({
/** Metres the piece sits in from the wall's outer face. */
readonly "depth": (number);
/** Its frame, fill, sill, lintel and canopy, built as parts; absent, a bare hole for the piece. */
readonly "dressing": (((InputDefinitions["og.BuildingDressing"])) | ((null)));
/** Its height. */
readonly "height": (number);
/** The piece's kind (the game's window or door model), placed at the opening's bottom middle facing out. */
readonly "kind": (number);
/** Its bottom above the storey's floor; 0 makes it a door (a walkable threshold, steps down outside the ground floor). */
readonly "sill": (number);
/** Its width. */
readonly "width": (number);
});
/** Blocks (`quoin`) stacked up every storey's convex corners, alternately long and short along each side. */
readonly "og.BuildingQuoins": ({
/** Metres between two blocks, up the corner. */
readonly "gap": (number);
/** A block's height. */
readonly "height": (number);
/** A long block's length along a wall. */
readonly "long": (number);
/** Metres they stand out of the walls. */
readonly "projection": (number);
/** A short block's. */
readonly "short": (number);
});
/** What a room is for, read from its storey's plan: the room the ground floor's first outer door opens into is the `hall` (even when the stair well is in it); the room holding a storey's stair well is `stair`. Of the rest, the smallest room on an upper storey of three rooms or more and any room under 4 m² is a `store`; on the ground floor the largest left is `living`, the next largest sharing 0.5 m of wall with it or the hall `kitchen`, others `bedroom`; above, every other room is a `bedroom`. Ties go to the earlier room. */
readonly "og.BuildingRole": ("hall" | "living" | "kitchen" | "bedroom" | "store" | "stair") & (string);
/** A building's roof over its top storey. */
readonly "og.BuildingRoof": ({
/** Degrees from level. */
readonly "angle": (number);
/** Flat with a parapet: metres its coping (`coping`) stands out past both faces (0: the wall's own cap). */
readonly "coping": (number);
/** Its kind. */
readonly "kind": (InputDefinitions["og.BuildingRoofKind"]);
/** How far the eaves stand out past the walls. Pitched: the top storey's walls rise as far as its openings and their lintels and canopies need for the soffit to clear them. */
readonly "overhang": (number);
/** Flat: metres the walls go on up past the roof. */
readonly "parapet": (number);
/** Gambrel and mansard: metres from the eaves up to the break. */
readonly "rise": (number);
/** Pitched: the roof's build-up. Soffits (`eave`) hang this far under the slopes, closing them onto the walls; fascia and barge boards (`fascia`) this deep run along every free edge (0: soffits only). */
readonly "thickness": (number);
/** Gambrel and mansard: degrees from level above the break. */
readonly "upper": (number);
});
/** A roof kind. Every one but flat and shed is built over the footprint's straight skeleton, so any simple footprint (an L, T or U) takes it. */
readonly "og.BuildingRoofKind": ("flat" | "gable" | "hip" | "gambrel" | "mansard" | "shed") & (string);
/** A piece standing at a side of a group's main piece, its footprint `gap` metres off the main piece's. */
readonly "og.BuildingSatellite": ({
/** The way it faces. */
readonly "facing": (InputDefinitions["og.BuildingGroupFacing"]);
/** Metres between the main piece's footprint and its own. */
readonly "gap": (number);
/** Metres from the middle of that side: toward the main piece's front at its left or right (a bed's side tables at its head: minus half the bed's depth less half the table's), toward its left at its front or back. */
readonly "offset": (number);
/** The piece. */
readonly "piece": (InputDefinitions["og.BuildingFurniture"]);
/** The side it stands at. */
readonly "side": (InputDefinitions["og.BuildingGroupSide"]);
});
/** Which walls of a storey a facade goes on. */
readonly "og.BuildingSides": ("all" | "front" | "back" | "sides") & (string);
/** How a facade part takes its length along a wall. */
readonly "og.BuildingSize": ("abs" | "fill" | "repeat") & (string);
/** A straight flight of stairs from each storey up to the next, with a landing 1.1 m deep before its first step and past its last, clear of 0.85 m before every door and of the flight below and its landing (so three storeys and more stack); the floor's hole above it has its slab edge closed and a rail (`rail`, 0.95 m) along each open side. */
readonly "og.BuildingStairs": ({
/** The most one step rises. */
readonly "riser": (number);
/** The room they climb in, its index in BuildingInterior.rooms. */
readonly "room": (number);
/** Its tread. */
readonly "tread": (number);
/** Its width. */
readonly "width": (number);
});
/** Steps down from each ground-floor door to the ground where they end (riser 0: none), inside BuildingDesc.plot: straight out, else from a 1.1 m landing along the facade; every open side standing over 0.6 m above the ground takes a cheek wall of the steps (0.95 m high, 0.2 m thick). */
readonly "og.BuildingSteps": ({
/** Metres they reach past the door on each side. */
readonly "margin": (number);
/** Its riser. */
readonly "riser": (number);
/** Its tread. */
readonly "tread": (number);
});
/** One storey of a building's massing. */
readonly "og.BuildingStorey": ({
/** Floor to floor. */
readonly "height": (number);
/** Metres its footprint is set in from the storey below's (the ring left is a walkable terrace). */
readonly "inset": (number);
/** Its floor slab's thickness: the storey below's ceiling is this far under its floor. */
readonly "slab": (number);
});
/** A block standing out of a wall over or under an opening: a sill, a lintel, a canopy. */
readonly "og.BuildingTrim": ({
/** Its thickness, up the wall. */
readonly "height": (number);
/** Metres it reaches past the opening on each side. */
readonly "overhang": (number);
/** Metres it stands out of the wall's outer face. */
readonly "projection": (number);
});
/** One piece a modular rule may draw. */
readonly "og.ModularPick": ({
/** The piece's kind (the game's model index). */
readonly "kind": (number);
/** Its share among the rule's pieces. */
readonly "weight": (number);
});
/** The ground a spline lies on: heights over a rectangle of the world's sample lattice, as og.procgen.place's (sample [i, j] at (i · spacingX, j · spacingZ) metres; rows from -z, each from -x). */
readonly "og.SplineGround": ({
/** Samples along x. */
readonly "columns": (number);
/** columns × rows metres. */
readonly "heights": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Samples along z. */
readonly "rows": (number);
/** Metres between samples along x. */
readonly "spacingX": (number);
/** Metres between samples along z. */
readonly "spacingZ": (number);
/** The lattice column of the first sample. */
readonly "startX": (number);
/** The lattice row of the first sample. */
readonly "startZ": (number);
});
/** A 2D vector, as three.js Vector2. */
readonly "og.Vector2": ({
/** The x component. */
readonly "x": (number);
/** The y component. */
readonly "y": (number);
});
}
```
