//! Tilemaps: layers from a checked file.tileset TS atlas, loaded from a cooked map (checked file.tilemap TS, Tiled .tmj or LDtk .ldtk) with og.load.tilemap and placed by og.Tilemap; og.tilemap.create and resize make and change maps in game code.
//! Layers draw through the sprite batch; solid tiles become static colliders. Edits and run-time maps are world state (the og.tilemap state block). Cells count from the top-left corner, x right and y down (Tiled's), at the entity's position.
#![og::module(
    tilemap,
    split(tilemap),
    core(Tilemap, setTile, getTile, TilemapInfo, SetTileDesc)
)]

/// A loaded map: its layers, tilesets and objects.
#[og::handle]
pub struct TilemapAsset;

/// A TilemapAsset handle field.
#[og::column(array = Uint32Array, stride = 2, value = TilemapAsset)]
pub struct TilemapAsset;

/// Draws a loaded map with its top-left corner at the entity's position (z included) and gives its collision layers static colliders. The og.tilemap system adopts it in the first tick it exists: from then on og.tilemap.setTile and getTile reach it.
#[og::component]
pub struct Tilemap {
    /// The map (og.load.tilemap's `map`); 0 is none.
    pub map: TilemapAsset,
    /// The sprite layer of the map's layer 0; every layer draws at this plus its z (default: its index).
    #[og::default(-10)]
    pub layer: i32,
    /// A linear tint.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha, times each layer's.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
    /// Give the layers marked collision static colliders (rectangles merged from the solid tiles).
    #[og::default(true)]
    pub collision: bool,
    /// The collision layers of those colliders, as bits (Collider.layers), for every collision layer of the map that names none of its own (a map layer's `colliderLayers`, with its `colliderMask`, puts a layer of grates on a one-way layer while the walls stay here).
    #[og::default(1)]
    pub colliderLayers: u32,
    /// The colliders' friction.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(2)]
    pub friction: f32,
    /// A palette swap of every layer (og.Sprite.palette): the tile sets' index textures (the cook's `<id>#index`) drawn through row paletteRow of this texture of N rows; 0 is none.
    pub palette: Texture,
    /// The row of `palette` drawn (past the last, the last).
    pub paletteRow: u32,
    /// 2D parallax scroll factor relative to camera motion (1,1 = world-locked; 0,0 = screen-locked).
    #[og::default(1, 1)]
    pub parallax: Vector2,
}

/// How a map's cells are laid out (Tiled's orientations).
pub enum TileOrientation {
    /// Rectangles in rows and columns.
    orthogonal,
    /// Diamonds on a turned grid: x runs down to the right, y down to the left, cell 0 0 at the top.
    isometric,
    /// Diamonds in rows half a tile apart, every odd row shifted right half a tile (Tiled's staggered, odd rows).
    staggered,
    /// Pointy-top hexagons with corners at a quarter of the tile, rows 3/4 of a tile apart, every odd row shifted right half a tile (Tiled's hexagonal, stagger axis y, odd, side half the tile's height).
    hex,
    /// Flat-top hexagons, columns 3/4 of a tile apart, every odd column shifted down half a tile (stagger axis x).
    hexFlat,
}

/// One layer of a map.
pub struct TileLayerInfo {
    /// Its name.
    pub name: String,
    /// Its index (what drawing order and z start from).
    pub index: u32,
    /// Its sprite-layer offset from Tilemap.layer.
    pub z: i32,
    /// Its scroll factors: 1 1 moves with the world, 0.5 at half the camera's speed (far away), 0 stays with the camera.
    pub parallax: Vector2,
    /// Its solid tiles collide.
    pub collision: bool,
    /// The collision layers (og.Collider.layers bits) of its colliders, from its `colliderLayers` line or Tiled int property; 0 (unset) takes Tilemap.colliderLayers.
    pub colliderLayers: u32,
    /// The layers its colliders collide with (og.Collider.mask bits), from its `colliderMask` line or Tiled int property; 0 (unset) is every layer.
    pub colliderMask: u32,
    /// Off the orthogonal grid, whether each solid cell collides on its own (a diamond or hexagon per cell, from its `cellColliders` line or Tiled bool property) rather than each connected solid region as one collider, its outline (the default: a static map costs physics per region, not per cell).
    pub cellColliders: bool,
    /// The auto-tiling terrain of a terrain layer (its cells are 1 filled or 0 empty); empty for a tile layer.
    pub terrain: String,
    /// Whether it is drawn.
    pub visible: bool,
    /// Whether og.Lighting2D lights it when its sprite layer is in the lit range (true unless the Tiled layer's bool property `lit` or the `file.tilemap` layer's `lit` field says false).
    pub lit: bool,
}

/// An object of a map (a Tiled object, an LDtk entity, an `object` block): spawn points, doors, triggers.
pub struct TileObject {
    /// Its name.
    pub name: String,
    /// Its type or class.
    pub kind: String,
    /// Its top-left corner, in world units relative to the map's top-left corner (y up, so below the corner is negative).
    #[og::unit(m)]
    pub position: Vector2,
    /// Its width and height (0 0 for a point).
    #[og::unit(m)]
    pub size: Vector2,
    /// Its centre, relative to the map's corner.
    #[og::unit(m)]
    pub center: Vector2,
    /// Its custom properties, as text.
    pub properties: Map<String>,
}

/// What og.load.tilemap loaded.
pub struct TilemapInfo {
    /// What Tilemap.map takes.
    pub map: TilemapAsset,
    /// Cells across.
    pub width: u32,
    /// Cells down.
    pub height: u32,
    /// A cell's width in world units.
    #[og::unit(m)]
    pub tileWidth: f32,
    /// A cell's height in world units.
    #[og::unit(m)]
    pub tileHeight: f32,
    /// Its layers, drawing order.
    pub layers: List<TileLayerInfo>,
    /// Its objects.
    pub objects: List<TileObject>,
    /// How its cells are laid out.
    pub orientation: TileOrientation,
}

/// One layer of a map og.tilemap.create makes (empty).
#[og::desc]
pub struct TileLayerDesc {
    /// Its name (unique in the map).
    pub name: String,
    /// The index of its tileset in TilemapDesc.tilesets.
    pub tileset: u32,
    /// An auto-tiling terrain of that tileset: a terrain layer (cells 1 or 0); empty for a tile layer.
    pub terrain: String,
    /// Its sprite-layer offset from Tilemap.layer.
    pub z: i32,
    /// Its solid tiles collide.
    pub collision: bool,
    /// Its colliders' collision layers (0: Tilemap.colliderLayers).
    pub colliderLayers: u32,
    /// The layers its colliders collide with (0: every layer).
    pub colliderMask: u32,
    /// Off the orthogonal grid, one collider per solid cell (a diamond or hexagon) instead of one per connected solid region (its outline, the default).
    pub cellColliders: bool,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
}

/// A map to make at run time: empty layers on tilesets the bundle cooked.
#[og::desc]
pub struct TilemapDesc {
    /// Cells across.
    #[og::default(16)]
    #[og::min(1)]
    pub width: u32,
    /// Cells down.
    #[og::default(16)]
    #[og::min(1)]
    pub height: u32,
    /// A tile's width in pixels (its cell's).
    #[og::default(16)]
    #[og::min(1)]
    pub tilePixelWidth: u32,
    /// A tile's height in pixels (its cell's; half the width for the usual isometric diamond).
    #[og::default(16)]
    #[og::min(1)]
    pub tilePixelHeight: u32,
    /// World units per tile width.
    #[og::default(1)]
    pub tileSize: f32,
    /// How the cells are laid out.
    pub orientation: TileOrientation,
    /// The tilesets' asset ids (such as `base/tiles/dungeon`).
    pub tilesets: List<String>,
    /// The layers, drawing order.
    pub layers: List<TileLayerDesc>,
}

/// A new size for a map, and where its cells go.
#[og::desc]
pub struct ResizeDesc {
    /// The map: og.load.tilemap's or og.tilemap.create's.
    pub map: TilemapAsset,
    /// Cells across.
    #[og::default(16)]
    #[og::min(1)]
    pub width: u32,
    /// Cells down.
    #[og::default(16)]
    #[og::min(1)]
    pub height: u32,
    /// Where the old cell 0 0 lands: columns added on the left (negative crops them).
    pub x: i32,
    /// Rows added at the top (negative crops them).
    pub y: i32,
}

/// One cell to change.
#[og::desc]
pub struct SetTileDesc {
    /// The entity with the og.Tilemap.
    pub entity: Entity,
    /// The layer's name.
    pub layer: String,
    /// The column (0 is the left).
    pub x: u32,
    /// The row (0 is the top).
    pub y: u32,
    /// A tile layer: the tile id, -1 empty. A terrain layer: 1 fills, 0 clears, and the neighbours re-tile.
    #[og::default(-1)]
    #[og::min(-1)]
    pub tile: i32,
}

/// A cell of a map.
pub struct TileCell {
    /// The column.
    pub x: u32,
    /// The row.
    pub y: u32,
    /// Whether the point was on the map.
    pub inside: bool,
}

/// Change a cell. It applies at once to getTile, and to drawing and colliders at the og.tilemap system (this tick when called before it). Deterministic: equal edits in equal order give equal maps.
#[og::aliases(
    "set cell, erase a tile, place a tile, edit the map, Unity Tilemap.SetTile, Godot set_cell"
)]
#[og::returns(
    "Refused for an entity whose map is not adopted yet, an unknown layer, a cell outside the map or a tile the tileset lacks."
)]
pub fn setTile(
    /// The world.
    world: World,
    /// The map, the layer, the cell and the tile.
    desc: SetTileDesc,
) -> Result<Void> {
}

/// A block of cells to write at once: a generated grid (og.procgen's BSP cells or WFC tiles mapped to tile ids).
#[og::desc]
pub struct FillDesc {
    /// The entity with the og.Tilemap.
    pub entity: Entity,
    /// The layer's name.
    pub layer: String,
    /// The block's left column.
    pub x: u32,
    /// The block's top row.
    pub y: u32,
    /// The block's width in cells: `tiles` is row-major, `width` per row.
    pub width: u32,
    /// The cells, as og.tilemap.setTile's `tile`: an Int32Array (zero-JSON binary transfer) or number array of tile ids or -1 on a tile layer, 1 or 0 on a terrain layer (re-tiled once, after every cell is written).
    pub tiles: Option<OneOf<Int32Array, List<i32>>>,
}

/// Write a block of cells, as setTile on each (row by row) but re-tiling a terrain layer and rebuilding the colliders once. Cells past the map's edge are skipped.
#[og::returns(
    "Refused for an entity whose map is not adopted yet, an unknown layer, a width of 0 or not dividing the cells, or a tile the tileset lacks (nothing is written then)."
)]
pub fn fill(
    /// The world.
    world: World,
    /// The map, the layer, where and the cells.
    desc: FillDesc,
) -> Result<Void> {
}

/// Make an empty map in game code: draw it and edit it as a loaded one (an og.Tilemap with its `map`, then setTile and fill). Its handle comes from the world's own counter, so equal calls in equal order give equal handles, in a replay and after a restore. A world that makes none saves and hashes as before. Free it with og.tilemap.destroy.
#[og::returns(
    "Refused for a size of 0 or past 16,777,216 cells, a tileset the bundle lacks, a layer naming a tileset index or terrain that does not exist, two layers of one name, or a terrain layer on a staggered or hex map."
)]
pub fn create(
    /// The world.
    world: World,
    /// Its size, tiles, orientation, tilesets and layers.
    desc: TilemapDesc,
) -> Result<TilemapInfo> {
}

/// Free a map og.tilemap.create made: its cells and layers. Its handle then names nothing and is never given to another map; the reads and edits refuse it. World state like the map: a snapshot taken before the free holds it, and restoring that snapshot makes it again. Call it between ticks, after despawning what shows it.
#[og::aliases("free tilemap, delete level map, unload map")]
#[og::returns(
    "Refused for a map og.tilemap.create did not make (a loaded one goes with its bundle: og.load.release) or one destroyed, inside a system, or while a record still names it (the refusal names the record)."
)]
pub fn destroy(
    /// The world.
    world: World,
    /// The map og.tilemap.create answered.
    map: TilemapAsset,
) -> Result<Void> {
}

/// Change a map's size (a loaded one too: from then on it is a run-time map, saved whole). Every og.Tilemap showing it keeps its edits, moved with the cells by (x, y); cells past the new edges are dropped, new ones are empty, terrain re-tiles, colliders rebuild at the og.tilemap system and its objects (TilemapInfo.objects) move with the cells.
#[og::returns(
    "Refused for an unknown map, a size of 0 or past 16,777,216 cells, or an odd shift along a staggered or hex map's shifted axis (it would change which rows are shifted)."
)]
pub fn resize(
    /// The world.
    world: World,
    /// The map, its new size and the shift.
    desc: ResizeDesc,
) -> Result<Void> {
}

/// The cells next to a cell, clockwise from the top (or the top right): 4 on an orthogonal or isometric grid (the sides), 4 on a staggered one (the diagonal sides), 6 on a hex one; cells off the map are left out.
pub fn neighbours(
    /// The world.
    world: World,
    /// The map.
    map: TilemapAsset,
    /// The column.
    x: u32,
    /// The row.
    y: u32,
) -> List<TileCell> {
}

/// A cell's tile id, -1 when empty: on a terrain layer the tile auto-tiling resolved from the neighbours (setTile writes 1 or 0 there; the id changes with them). -1 outside the map or before the map is adopted.
pub fn getTile(
    /// The world.
    world: World,
    /// The entity with the og.Tilemap.
    entity: Entity,
    /// The layer's name.
    layer: String,
    /// The column.
    x: u32,
    /// The row.
    y: u32,
) -> i32 {
}

/// The cell under a world point (its xy), for a map at its entity's position.
#[og::aliases(
    "world to cell, tile at position, pick a tile, Unity Tilemap.WorldToCell, Godot local_to_map"
)]
pub fn cellAt(
    /// The world.
    world: World,
    /// The entity with the og.Tilemap.
    entity: Entity,
    /// A world point.
    point: Vector3,
) -> TileCell {
}

/// A cell's centre in world coordinates (z of the map).
pub fn cellCenter(
    /// The world.
    world: World,
    /// The entity with the og.Tilemap.
    entity: Entity,
    /// The column.
    x: u32,
    /// The row.
    y: u32,
) -> Vector3 {
}
