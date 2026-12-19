//! The records og.systems.inventory carries out, and the moves a game makes with them: an og.Container holds `slots` slot entities (its children, each an og.ItemStack of a table row and a count), a stack holds at most its row's stack limit, read from the item table, and every move, split, merge and craft is all or nothing. An og.Pickup lying in the world is taken by the og.Collector that enters its sensor. Every number is the game's: a container of 0 slots holds nothing.
#![og::module(inventory, core(Container, ItemStack, ItemInstance, Equipment, Pickup, Collector, PickedUp))]

/// Holds items in `slots` slot entities: og.systems.inventory places them as its children (og.Parent), each an og.ItemStack numbered by its slot, on the tick it appears; a move outside a system (GameDesc.start, a command) places them itself. Its stacks are og.inventory.slots in slot order.
#[og::aliases(
    "inventory, backpack, bag, chest, stash, item container, slots, Unity inventory, storage box"
)]
#[og::component]
pub struct Container {
    /// How many stacks it holds; 0 holds nothing. Lowering it keeps the slots past it: they hold and give what they hold but take nothing new.
    #[og::min(0)]
    #[og::max(1024)]
    #[og::tunable]
    pub slots: u32,
    /// The field of the item table's component that holds a row's stack limit here (a u32 field, as `maxStack`), read with og.table.get; empty, or a row whose field is 0, fits none.
    pub stack: str<32>,
}

/// Some of one table row: a slot of an og.Container (a child of it) or, with og.Pickup, a pickup lying in the world. An empty slot has a count of 0 and no row.
#[og::aliases("item stack, slot, item count, stack size, held item, item instance")]
#[og::component]
pub struct ItemStack {
    /// The row of the item table (og.table) it holds; 0 with a count of 0.
    pub item: TableRow,
    /// How many it holds; 0 is an empty slot.
    pub count: u32,
    /// Written: its slot in its container, from 0.
    #[og::readonly]
    pub slot: u32,
    /// Written: the og.Container it is a slot of (its parent); 0 for a pickup.
    #[og::readonly]
    pub container: Entity,
}

/// An og.ItemStack lying in the world, with a sensor og.Collider on its entity: og.systems.inventory moves it into the og.Container of an og.Collector inside the sensor, in entity order, and despawns it once it is empty.
#[og::aliases("pickup, loot drop, collectible, coin, item on the ground, auto pickup")]
#[og::component]
pub struct Pickup {
    /// Take what fits and leave the rest lying; otherwise it is taken whole or not at all.
    pub partial: bool,
}

/// What takes an og.Pickup whose sensor it is inside (its entity's collider): into `container`.
#[og::aliases("picker, auto loot, magnet, player pickup, vacuum items")]
#[og::component]
pub struct Collector {
    /// The og.Container what it picks up goes into; 0 uses the collector's own entity if it carries og.Container.
    pub container: Entity,
}

/// An og.Collector took some of an og.Pickup: sent by og.systems.inventory the tick it was moved, so world.events reads it the next tick, when the og.ItemStack already holds it.
#[og::aliases("on pickup, item collected, loot taken")]
#[og::event]
pub struct PickedUp {
    /// The og.Collector.
    pub collector: Entity,
    /// The og.Pickup; despawned when og.inventory returns once it is empty.
    pub pickup: Entity,
    /// The row taken.
    pub item: TableRow,
    /// How many were moved.
    pub count: u32,
}

/// Unique per-item metadata beside an og.ItemStack (durability, affix tag, roll seed).
#[og::component]
pub struct ItemInstance {
    /// Current durability.
    #[og::min(0)]
    pub durability: f32,
    /// Maximum durability (0 = indestructible).
    #[og::min(0)]
    pub maxDurability: f32,
    /// Optional affix/enchantment tag (e.g. `"Affix.Flaming"`).
    pub affix: str<32>,
    /// Deterministic instance roll seed.
    pub seed: u32,
}

/// Equipable item slot metadata: `og.inventory.equip` attaches the item to `owner` (applying an optional `og.play` attribute modifier and optional `og.BoneAttachment` socket) and `og.inventory.unequip` removes them cleanly.
#[og::component]
pub struct Equipment {
    /// Equipment slot name (e.g. `"mainHand"`, `"chest"`).
    pub slot: str<32>,
    /// Optional og.play attribute name modified while equipped (empty = none).
    pub attr: str<32>,
    /// Flat attribute bonus applied while equipped.
    pub bonus: f32,
    /// Optional skeleton bone name for visual `og.BoneAttachment` when equipped.
    pub bone: str<32>,
    /// Written: entity currently equipping this item (0 = unequipped).
    #[og::readonly]
    pub equippedBy: Entity,
}

/// Some of one row.
pub struct ItemCount {
    /// The row.
    pub item: TableRow,
    /// How many.
    pub count: u32,
}

/// One line of a loot table.
pub struct LootEntry {
    /// The row it gives.
    pub item: TableRow,
    /// Its share of the draws; 0 is never drawn.
    pub weight: f64,
    /// The fewest it gives when drawn.
    pub min: u32,
    /// The most it gives when drawn; under min gives min.
    pub max: u32,
}

/// What og.inventory.roll draws.
pub struct RollDesc {
    /// The loot table's lines.
    pub entries: List<LootEntry>,
    /// How many draws; 0 draws nothing.
    pub rolls: u32,
}

/// What og.inventory.craft takes and gives.
pub struct CraftDesc {
    /// What it takes from the container.
    pub inputs: List<ItemCount>,
    /// What it puts in the container once the inputs are taken.
    pub outputs: List<ItemCount>,
}

/// A container's slots in slot order (og.ItemStack entities, empty ones too): what a backpack screen lists.
#[og::host(false)]
#[og::returns("Empty for an entity without og.Container, or before its slots are placed.")]
#[og::reads(Container, ItemStack)]
pub fn slots(
    /// The world.
    world: World,
    /// The og.Container.
    container: Entity,
) -> List<Entity> {
}

/// How many of a row a container holds, over all its stacks.
#[og::host(false)]
#[og::reads(Container, ItemStack)]
pub fn count(
    /// The world.
    world: World,
    /// The og.Container.
    container: Entity,
    /// The row.
    item: TableRow,
) -> u32 {
}

/// Whether `count` of a row fit in a container now: onto its stacks of that row up to the row's stack limit, then into its empty slots.
#[og::host(false)]
#[og::reads(Container, ItemStack)]
pub fn canFit(
    /// The world.
    world: World,
    /// The og.Container.
    container: Entity,
    /// The row.
    item: TableRow,
    /// How many.
    count: u32,
) -> bool {
}

/// Put `count` of a row in a container: onto its stacks of that row in slot order up to the stack limit, then into its empty slots in order. All or nothing.
#[og::aliases("give item, add to inventory, grant item")]
#[og::host(false)]
#[og::returns(
    "Refused, changing nothing, when they do not fit, for a row no loaded table has, or inside a system for a container whose slots are not placed yet (the tick it appeared), naming why."
)]
#[og::reads(Container)]
#[og::writes(ItemStack)]
pub fn add(
    /// The world.
    world: World,
    /// The og.Container.
    container: Entity,
    /// The row.
    item: TableRow,
    /// How many; 0 adds nothing.
    count: u32,
) -> Result<Void> {
}

/// Take `count` of a row from a container: from its stacks of that row from the last slot back, so the first slots stay full. All or nothing.
#[og::aliases("consume item, take item, spend item")]
#[og::host(false)]
#[og::returns("Refused, changing nothing, when the container holds fewer.")]
#[og::reads(Container)]
#[og::writes(ItemStack)]
pub fn remove(
    /// The world.
    world: World,
    /// The og.Container.
    container: Entity,
    /// The row.
    item: TableRow,
    /// How many; 0 takes nothing.
    count: u32,
) -> Result<Void> {
}

/// Move `count` from a slot into another container (or its own): onto that container's stacks of the row, then into its empty slots. All or nothing: both containers stay as they were when they do not fit.
#[og::aliases("transfer item, move to chest, drag item, deposit, withdraw")]
#[og::host(false)]
#[og::returns("Refused, changing nothing, for more than the slot holds or when they do not fit.")]
#[og::reads(Container)]
#[og::writes(ItemStack, ItemInstance)]
pub fn r#move(
    /// The world.
    world: World,
    /// The og.ItemStack slot taken from.
    slot: Entity,
    /// The og.Container put into.
    to: Entity,
    /// How many; 0 moves nothing.
    count: u32,
) -> Result<Void> {
}

/// Move `count` of a slot's stack into the first empty slot of its container.
#[og::aliases("split stack, divide stack")]
#[og::host(false)]
#[og::returns(
    "The slot they went to; refused, changing nothing, with no empty slot or a count out of range."
)]
#[og::reads(Container)]
#[og::writes(ItemStack)]
pub fn split(
    /// The world.
    world: World,
    /// The og.ItemStack slot.
    slot: Entity,
    /// How many leave it: at least 1, fewer than it holds.
    count: u32,
) -> Result<Entity> {
}

/// Move as much of one slot into another as fits: into an empty slot, or onto a stack of the same row up to its limit; the rest stays. The two may be in different containers.
#[og::aliases("stack items, combine stacks, drop onto slot")]
#[og::host(false)]
#[og::returns(
    "How many moved (0 when the other slot is full or holds another row); refused for an entity that is not a slot."
)]
#[og::reads(Container)]
#[og::writes(ItemStack, ItemInstance)]
pub fn merge(
    /// The world.
    world: World,
    /// The og.ItemStack slot taken from.
    from: Entity,
    /// The og.ItemStack slot put into.
    into: Entity,
) -> Result<u32> {
}

/// Take the inputs from a container and put the outputs in it, as one move: refused, changing nothing, when an input is short or the outputs do not fit once the inputs are taken.
#[og::aliases("craft item, recipe, combine items, cook, smelt, forge")]
#[og::host(false)]
#[og::returns("Refused, naming the first input short or the output that does not fit.")]
#[og::reads(Container)]
#[og::writes(ItemStack)]
pub fn craft(
    /// The world.
    world: World,
    /// The og.Container.
    container: Entity,
    /// The inputs and outputs.
    desc: CraftDesc,
) -> Result<Void> {
}

/// Draw from a loot table on og.Rng: each draw picks an entry in proportion to its weight (og.Rng.weighted) and a count from min to max (og.Rng.integer). The same seed draws the same loot; nothing is added anywhere.
#[og::aliases("loot table, drop table, random loot, gacha, chest loot, weighted drop")]
#[og::host(false)]
#[og::returns("One per draw that picked an entry, in draw order.")]
#[og::writes(Rng)]
pub fn roll(
    /// The world.
    world: World,
    /// The entries and how many draws.
    desc: RollDesc,
) -> List<ItemCount> {
}

/// Equip `item` (carrying og.Equipment) onto `owner`: applies its og.play attribute bonus (using `item` as modifier source) and optionally parents/attaches it to `bone`.
#[og::host(false)]
#[og::writes(Equipment, Parent, BoneAttachment)]
pub fn equip(
    /// The world.
    world: World,
    /// Entity equipping the item.
    owner: Entity,
    /// Item entity carrying og.Equipment.
    item: Entity,
) -> Result<Void> {
}

/// Unequip `item` (carrying og.Equipment): removes its og.play attribute modifier from its owner and clears `equippedBy`.
#[og::host(false)]
#[og::writes(Equipment, Parent, BoneAttachment)]
pub fn unequip(
    /// The world.
    world: World,
    /// Equipped item entity carrying og.Equipment.
    item: Entity,
) -> Result<Void> {
}
