//! Voxels: ground made of cells, each empty or of a material, to dig in and build on: a block world, a mine, 2D terrain. og.voxels.create makes a grid in game code; a collider with the shape voxels names it as its `mesh`. Digging a cell rebuilds only the part of the ground around it.
//! For collisions and queries alone: a grid draws nothing. Its cells and every edit are world state, in a save and in the world's hash.
#![og::module(voxels, core(VoxelsDesc, create, set, fill))]

/// A cell of a grid: x to the right, y up, z towards the viewer, from the grid's low corner.
pub struct VoxelPoint {
    /// The column.
    pub x: i32,
    /// The row, from the bottom.
    pub y: i32,
    /// The layer; 0 in 2D.
    #[og::default(0)]
    pub z: i32,
}

/// How many cells a grid has.
pub struct VoxelSize {
    /// Cells across.
    #[og::min(1)]
    pub x: u32,
    /// Cells up.
    #[og::min(1)]
    pub y: u32,
    /// Cells deep; 1 in 2D.
    #[og::default(1)]
    #[og::min(1)]
    pub z: u32,
}

/// A grid to make.
#[og::desc]
pub struct VoxelsDesc {
    /// Its cells across, up and deep.
    pub size: VoxelSize,
    /// The edge of a cell, times the entity's scale.
    #[og::default(1)]
    #[og::unit(m)]
    pub cell: f32,
    /// What each cell is made of: 0 is empty, 1 to 255 are the game's materials. x runs fastest, then y, then z: a cell's index is x + size.x * (y + size.y * z). Without it every cell is empty.
    pub cells: Option<Uint8Array>,
}

/// One cell to change.
#[og::desc]
pub struct SetVoxelDesc {
    /// The column.
    pub x: i32,
    /// The row, from the bottom.
    pub y: i32,
    /// The layer; 0 in 2D.
    #[og::default(0)]
    pub z: i32,
    /// Its material, 1 to 255; 0 digs it out.
    #[og::min(0)]
    #[og::max(255)]
    pub value: u32,
}

/// A box of cells to change.
#[og::desc]
pub struct FillVoxelsDesc {
    /// Its first cell.
    pub min: VoxelPoint,
    /// Its last cell, which is filled too.
    pub max: VoxelPoint,
    /// The material of them all, 1 to 255; 0 digs them out.
    #[og::min(0)]
    #[og::max(255)]
    pub value: u32,
}

/// The cell under a point.
pub struct VoxelCell {
    /// The column.
    pub x: i32,
    /// The row, from the bottom.
    pub y: i32,
    /// The layer.
    pub z: i32,
    /// Whether it is a cell of the grid.
    pub inside: bool,
    /// What it is made of; 0 when empty or off the grid.
    pub value: u32,
}

/// Make a grid of cells to collide with. Spawn an entity without an og.RigidBody with an og.Collider of the shape voxels and this as its `mesh`: the grid's low corner lies at the entity. Its friction, layers and the rest are that collider's; RaycastHit.surfaceTag and the other surface tags answer the material of the cell met. The handle comes from the world's own counter, so equal calls in equal order give equal handles, in a replay and after a restore. A world that makes none saves and hashes as before. Free it with og.voxels.destroy.
#[og::aliases("voxel terrain, block world, minecraft, destructible terrain, mining, sandbox blocks")]
#[og::returns(
    "Refused for a size of 0 or past 16,777,216 cells, an edge that is not above 0, or cells that are not as many as the size says."
)]
pub fn create(
    /// The world.
    world: World,
    /// Its size, the edge of a cell and what the cells are made of.
    desc: VoxelsDesc,
) -> Result<Geometry> {
}

/// Change one cell; one off the grid is passed over. og.voxels.get answers it at once; collisions and every query see it from the next physics step, navigation over it (og.nav.fromVoxels) at once.
#[og::aliases("dig, mine, place a block, break a block, set block")]
#[og::returns("Refused for a grid og.voxels.create did not make, or one destroyed.")]
pub fn set(
    /// The world.
    world: World,
    /// The grid.
    grid: Geometry,
    /// The cell and its material.
    desc: SetVoxelDesc,
) -> Result<Void> {
}

/// Change a box of cells at once, as set on each: cheaper than one by one. Cells off the grid are passed over.
#[og::aliases("dig a tunnel, crater, build a wall, clear blocks")]
#[og::returns("Refused for a grid og.voxels.create did not make, or one destroyed.")]
pub fn fill(
    /// The world.
    world: World,
    /// The grid.
    grid: Geometry,
    /// The box and its material.
    desc: FillVoxelsDesc,
) -> Result<Void> {
}

/// What a cell is made of; 0 when it is empty, off the grid, or the grid was destroyed.
pub fn get(
    /// The world.
    world: World,
    /// The grid.
    grid: Geometry,
    /// The column.
    x: i32,
    /// The row, from the bottom.
    y: i32,
    /// The layer; 0 in 2D.
    z: i32,
) -> u32 {
}

/// The cell a world point lies in, by where the entity with the collider stands. A ray's hit lies on the face between two cells: take the point half a cell against the hit's normal for the cell hit, half a cell along it for the empty one before it, where a block is placed.
#[og::aliases("world to cell, block at position, which block did I hit")]
#[og::returns(
    "Refused for an entity without an og.Collider of voxels, or inside a system that does not declare reading og.Collider and og.Transform."
)]
pub fn cellAt(
    /// The world.
    world: World,
    /// The entity whose og.Collider names the grid.
    entity: Entity,
    /// A world point.
    point: Vector3,
) -> Result<VoxelCell> {
}

/// Free a grid og.voxels.create made. Its handle then names nothing and is never given to another grid. World state like the grid: restoring a snapshot taken before makes it again. Call it between ticks, after despawning what collides as it and destroying the navigation over it.
#[og::aliases("free voxels, delete voxel terrain")]
#[og::returns(
    "Refused for a grid og.voxels.create did not make or one destroyed, inside a system, or while a record still names it or navigation is over it (the refusal names which)."
)]
pub fn destroy(
    /// The world.
    world: World,
    /// The grid.
    grid: Geometry,
) -> Result<Void> {
}
