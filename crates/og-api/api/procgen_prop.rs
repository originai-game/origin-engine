#![og::part(procgen)]

/// What a prop is. It faces +z, stands on y = 0 about its footprint's middle, and what hangs (pendant, chandelier) hangs down from y = 0. What is fixed to a wall has its back to it at -z and a `mount` spot named `wall` on the wall's face, its +z out of the wall: put that spot on the wall, turned as the wall faces. A `clothesline` has one at either end. The usual width × height × depth of each is given; PropDesc.size sets another.
#[og::aliases(
    "furniture, props, tavern furniture, shop fittings, household objects, street furniture, warehouse goods, vehicles, car body, weapons, boats, ships, shop front, awning, window box, shutters, gutter, downpipe, letter box, porch light, clothesline"
)]
pub enum PropKind {
    /// 1.6 × 0.75 × 0.85 m: dining, trestle, round, a side table by its size.
    table,
    /// 1.35 × 0.75 × 0.65 m, drawers under one end or both.
    desk,
    /// 0.46 × 0.92 × 0.5 m.
    chair,
    /// 0.74 × 0.95 × 0.78 m: open-armed, or padded all over.
    armchair,
    /// 0.36 × 0.46 × 0.36 m; 0.75 high is a bar stool.
    stool,
    /// 1.5 × 0.46 × 0.36 m; with a `back.shape` and 0.85 high, a park bench.
    bench,
    /// 1.9 × 0.84 × 0.88 m.
    sofa,
    /// 1.1 × 1.05 × 2.05 m, its head at -z; 1.6 wide is a double bed.
    bed,
    /// 1.1 × 1 × 0.45 m, of doors and drawers; `bays` lays out its front.
    cabinet,
    /// 1.2 × 2 × 0.58 m.
    wardrobe,
    /// 0.95 × 0.9 × 0.48 m: a chest of drawers.
    drawers,
    /// 1 × 1.9 × 0.32 m: a bookcase, a shop's shelves, a warehouse rack.
    shelf,
    /// 2.4 × 1.05 × 0.62 m: a bar or a shop's counter; who serves stands at -z.
    counter,
    /// 0.95 × 0.52 × 0.5 m, its lid hinged behind.
    chest,
    /// 0.7 × 0.5 × 0.5 m, open where it is `filled` or `open`.
    #[og::name("crate")]
    crateBox,
    /// 0.62 × 0.88 × 0.62 m.
    barrel,
    /// 0.3 × 0.29 × 0.3 m.
    bucket,
    /// 0.42 × 0.27 × 0.42 m, woven.
    basket,
    /// 0.42 × 0.62 × 0.34 m, tied at the neck.
    sack,
    /// 0.17 × 0.24 × 0.17 m, with a lid.
    jar,
    /// 0.078 × 0.29 × 0.078 m, corked.
    bottle,
    /// 0.25 m across.
    plate,
    /// 0.17 m across.
    bowl,
    /// 0.115 m high.
    mug,
    /// 0.25 m high.
    jug,
    /// 0.32 m across: a kettle on three feet, or a pan with a lid.
    pot,
    /// 0.28 m across.
    pan,
    /// 0.16 × 0.035 × 0.23 m, lying.
    book,
    /// 0.3 m high, its candle lit.
    candlestick,
    /// 0.5 m high: an oil lamp, or one with a shade.
    lamp,
    /// 1.6 m high.
    floorLamp,
    /// 0.9 m from the ceiling to its foot.
    pendant,
    /// 0.95 m across, 1 m from the ceiling; `count` candles or bulbs.
    chandelier,
    /// 0.34 m high, to carry or hang.
    lantern,
    /// 0.34 m high, its back on a wall at -z.
    sconce,
    /// 0.8 × 0.85 × 0.62 m: a range with its flue, or a cooker.
    stove,
    /// 1.7 × 1.35 × 0.65 m: a fireplace against a wall at -z; `filled` lights it.
    hearth,
    /// 2.2 × 1.4 m.
    rug,
    /// 0.6 × 0.9 m, its back on a wall at -z.
    mirror,
    /// 3.8 m high.
    streetLamp,
    /// 0.9 × 0.75 m, hung from a bracket on a wall at -x; its slot `face` takes the game's picture.
    sign,
    /// 2.3 m high, `count` boards pointing about.
    signpost,
    /// 1.5 × 2 m.
    noticeBoard,
    /// 2.4 × 2.4 × 1.5 m: a market stall under an awning, its street at +z.
    stall,
    /// 2.4 × 1.05 m: a length, its posts from the left end on, so that lengths join.
    fence,
    /// 1.1 × 1.1 m between two posts.
    gate,
    /// 0.9 m high.
    bollard,
    /// 1.5 × 2.4 × 1.5 m, with a roof, a windlass and a bucket.
    well,
    /// 1.3 × 1.1 × 2.7 m, two-wheeled, its shafts at +z.
    cart,
    /// 0.48 × 0.95 × 0.48 m.
    bin,
    /// 1.45 m high: a box on a post, or a pillar.
    mailbox,
    /// 0.9 × 0.45 × 0.4 m, filled with earth.
    planter,
    /// 0.78 m high.
    hydrant,
    /// 1.5 × 0.5 × 0.5 m.
    trough,
    /// 2.6 m high, standing upright.
    ladder,
    /// 1.8 × 1.45 × 4.6 m: a car with four doors and a boot, its bonnet at +z.
    sedan,
    /// 1.75 × 1.49 × 4 m: a car with a tailgate, of two or four doors.
    hatchback,
    /// 1.95 × 2.1 × 5.1 m: a delivery van, or a bus with windows all along.
    van,
    /// 2.1 × 2.6 × 6.4 m: a cab before a box or an open bed.
    truck,
    /// 0.96 m high, standing on its pommel, its flat to +z and its edge to +x; longer than 1.12 it is held in both hands.
    sword,
    /// 0.34 m high, standing as a sword.
    dagger,
    /// 0.75 m high, its bit to +x; `weapon.head` single, double, bearded.
    axe,
    /// 0.7 m high: a mace or a hammer; `weapon.head` flanged, spiked, ball, hammer.
    mace,
    /// 2.1 m high: a spear, a trident, a halberd.
    spear,
    /// 1.65 m high: a stick, a crook, or a stone in claws that shines where it is `filled`.
    staff,
    /// 1.5 m high, shooting to +z; `open` draws it.
    bow,
    /// 0.8 m long, shooting to +z; `open` spans it and `filled` lays a bolt in it.
    crossbow,
    /// 0.76 m long, its point to +z; `count` of them in a sheaf.
    arrow,
    /// 0.6 × 0.76 m, its face to +z; `top.outline` round, oval, rect, pointed.
    shield,
    /// 0.21 m long, its muzzle to +z; `weapon.action` flintlock, breakOpen, revolver, selfLoading.
    pistol,
    /// 0.98 m long, its muzzle to +z; `weapon.action` any but revolver.
    rifle,
    /// 1.35 × 1.1 × 2.4 m on a field carriage; under 0.95 high, or with a `count` of 4 wheels, on a ship's.
    cannon,
    /// 1.45 × 0.75 × 4 m, its bow at +z; `count` thwarts, `arms: false` without oars.
    rowboat,
    /// 2.4 × 2.1 × 6.8 m: a wheelhouse, or with `arms: true` an open cockpit.
    motorboat,
    /// 2.8 × 11 × 9 m to the masthead: a yacht, or a smack with a gaff.
    sailboat,
    /// 7.6 × 26 × 32 m to the masthead: square-rigged on `count` masts, with decks raised fore and aft; rustic, a longship.
    ship,
    /// 14 × 22 × 88 m: a steel ship with its house aft, holds and cranes, or stacked with containers as it is `filled`.
    freighter,
    /// 3 × 0.6 × 0.16 m: the board over a shop's front, its picture the slot `face`; lamps over it by its make.
    fascia,
    /// 2.6 × 0.85 × 1.2 m: cloth on a frame over a shop front or a door, or ribbed iron.
    awning,
    /// 1 × 0.2 × 0.22 m: a box of flowers under a window, in bloom as it is `filled`; deeper, its brackets reach out over a sill.
    windowBox,
    /// 1 × 1.25 × 0.05 m, the window's own width and height: two leaves that cover it; at `open` 1 they lie against the wall beside it.
    shutters,
    /// 4 × 0.15 × 0.13 m: a gutter along the eaves, its back to their board; its spot `outlet`, near its +x end, is where a downpipe's `inlet` goes.
    gutter,
    /// 0.2 × 5.2 × 0.16 m, from the ground to its spot `inlet`, under a gutter's `outlet`; as deep as the eaves stand out, its head reaches under them.
    downpipe,
    /// 0.34 × 0.32 × 0.12 m: a letter box on a wall.
    letterbox,
    /// 0.24 × 0.5 × 0.36 m: a lamp beside a door.
    wallLamp,
    /// 4.2 m between two walls at its ends, with washing on it as it is `filled`.
    clothesline,
}

/// The way a prop is put together: what its members, joints, fittings and stuffs are unless they are given.
#[og::aliases("furniture style, rustic, medieval, farmhouse, Victorian, industrial loft, mid-century modern")]
pub enum PropMake {
    /// Thick, rough and hand cut: nailed boards, pegs, black iron.
    rustic,
    /// A joiner's plain work: turned legs, panelled doors.
    country,
    /// A cabinet maker's: mouldings, dark woods, brass.
    classic,
    /// Boards on steel.
    industrial,
    /// Thin, smooth and unadorned.
    modern,
}

/// What a slot of a prop is made of.
pub enum PropStuff {
    /// Pale softwood.
    pine,
    /// Mid-brown hardwood.
    oak,
    /// Dark brown.
    walnut,
    /// Dark red.
    mahogany,
    /// Wood left outdoors, grey.
    weathered,
    /// Wood under paint; takes a colour.
    painted,
    /// Black forged or cast.
    iron,
    /// Bright.
    steel,
    /// Yellow.
    brass,
    /// Reddish.
    copper,
    /// Metal under enamel; takes a colour.
    enamel,
    /// Wood under gloss; takes a colour.
    lacquer,
    /// Dressed grey stone.
    stone,
    /// Polished.
    marble,
    /// Cast.
    concrete,
    /// In mortar.
    brick,
    /// Glazed; takes a colour.
    ceramic,
    /// Bare and red.
    clay,
    /// Seen through; takes a colour.
    glass,
    /// Silvered glass.
    mirror,
    /// Takes a colour.
    leather,
    /// Takes a colour.
    cloth,
    /// Coarse; takes a colour.
    canvas,
    /// Woven willow.
    wicker,
    /// Hemp.
    rope,
    /// Black.
    rubber,
    /// Takes a colour.
    plastic,
    /// Takes a colour.
    paper,
    /// What shines: a flame, a bulb; takes a colour.
    light,
    /// Sprayed and lacquered metal, as StandardMaterialDesc.carPaint; takes a colour.
    coachwork,
    /// Dark glass; takes a colour.
    tinted,
    /// What grows in a box: leaves and flowers; takes a colour.
    foliage,
}

/// One slot's stuff and colour.
#[og::desc]
pub struct PropFinish {
    /// Which: main (what it is mostly of), trim (a top, a frame, mouldings, a hilt, a deck), metal (hinges, handles, hoops, a blade, a barrel), soft (cushions, shades, awnings, a grip's binding, sails), glass, glow (what shines), goods (what it holds), face (a sign's or notice's picture), inside (a firebox), rubber, wheel (a vehicle's). A vehicle is main (its body: the colour is the paint's, lamps and trim keep theirs), glass and wheel.
    pub slot: String,
    /// What it is of; null: as the make has it.
    pub stuff: Option<PropStuff>,
    /// Its linear colour: of a stuff that takes one the colour itself, of one with its own (oak, iron) what that is multiplied with. Null: drawn by the seed.
    pub color: Option<Color>,
}

/// What holds a table, a seat or a case up.
pub enum PropLegShape {
    /// As the make and the seed have it.
    auto,
    /// Four square posts.
    square,
    /// Square, narrowing to the foot.
    taper,
    /// Turned on a lathe.
    turned,
    /// Plain round.
    round,
    /// Leaning outward.
    splayed,
    /// Two frames and a rail between.
    trestle,
    /// Two boards on edge.
    slab,
    /// A column on feet.
    pedestal,
    /// Two crosses.
    cross,
    /// Two loops of bent bar.
    sled,
}

/// A prop's legs.
#[og::desc]
pub struct PropLegs {
    /// Their shape.
    pub shape: PropLegShape,
    /// Across one; 0: the make's.
    #[og::min(0)]
    #[og::unit(m)]
    pub thickness: f64,
    /// Rails that tie them near the floor; null: as the make has them.
    pub rails: Option<bool>,
}

/// What a back, a bed's head or a fence's length is filled with.
pub enum PropBackShape {
    /// As the make and the seed have it.
    auto,
    /// No back.
    none,
    /// Slats across.
    ladder,
    /// Rods upright.
    spindles,
    /// One shaped board; of a fence, pales.
    splat,
    /// Closed boards.
    panel,
    /// Covered and stuffed.
    padded,
    /// A saltire.
    cross,
}

/// A seat's back.
#[og::desc]
pub struct PropBack {
    /// Its filling.
    pub shape: PropBackShape,
    /// How far it leans back; null: the make's.
    #[og::unit(deg)]
    pub lean: Option<f64>,
    /// Slats or rods; 0: as many as there is room for.
    #[og::max(64)]
    pub count: u32,
}

/// The outline of a top, a seat, a basket or a planter from above.
pub enum PropOutline {
    /// As the make and the seed have it.
    auto,
    /// Corners.
    rect,
    /// A circle.
    round,
    /// An ellipse.
    oval,
    /// Eight sides.
    octagon,
    /// Flat behind and drawn to a point before, as a shield.
    pointed,
}

/// How a blade runs.
pub enum PropBlade {
    /// As the make and the seed have it.
    auto,
    /// Two edges, narrowing to a point.
    straight,
    /// Two edges, widest beyond its middle.
    leaf,
    /// One edge, bent back: a sabre, a katana.
    curved,
    /// One edge, widening to the point: a cleaver, a machete.
    broad,
    /// Narrow, to thrust: a rapier.
    needle,
}

/// What keeps a hand from the blade.
pub enum PropGuard {
    /// As the make and the seed have it.
    auto,
    /// Nothing.
    none,
    /// A bar across.
    cross,
    /// A round plate.
    disc,
    /// A cup and bars round the hand.
    basket,
}

/// What a haft carries: an axe takes the first three, a mace the next four, a spear the four after, a staff the last three.
pub enum PropHead {
    /// As the make and the seed have it.
    auto,
    /// One bit.
    single,
    /// A bit on either side.
    double,
    /// One drawn down along the haft.
    bearded,
    /// Ribs round a core.
    flanged,
    /// A ball with spikes.
    spiked,
    /// A plain ball.
    ball,
    /// A face and a beak.
    hammer,
    /// A blade in line.
    leaf,
    /// One with hooks that hold.
    barbed,
    /// Three prongs.
    trident,
    /// An axe under a point.
    halberd,
    /// Bent round.
    crook,
    /// A stone in claws.
    orb,
    /// A knob.
    knob,
}

/// How a gun is loaded and fired.
pub enum PropAction {
    /// As the make and the seed have it.
    auto,
    /// A flint's lock, one shot from the muzzle.
    flintlock,
    /// Two barrels that tip down.
    breakOpen,
    /// A lever under the hand.
    lever,
    /// A bolt drawn back by hand.
    bolt,
    /// A grip that slides under the barrel.
    pump,
    /// A cylinder of `count` chambers.
    revolver,
    /// It loads itself from a magazine; a rifle's is as long as `count` rounds.
    selfLoading,
}

/// What a gun is aimed by.
pub enum PropSight {
    /// As the make and the seed have it.
    auto,
    /// Nothing.
    none,
    /// A bead and a notch.
    iron,
    /// A window with a dot.
    dot,
    /// A telescope.
    scope,
}

/// What shapes a weapon, over its make.
#[og::desc]
pub struct PropWeapon {
    /// The blade of a sword, a dagger, a spear or an arrow.
    pub blade: PropBlade,
    /// How far a blade bends back from hilt to point, below 0 forward; null: its shape's.
    #[og::unit(deg)]
    pub curve: Option<f64>,
    /// Its guard.
    pub guard: PropGuard,
    /// What its haft carries.
    pub head: PropHead,
    /// Its action.
    pub action: PropAction,
    /// Its sight.
    pub sight: PropSight,
    /// How long its hilt or grip is; 0: for one hand or two by its length.
    #[og::min(0)]
    #[og::max(3)]
    #[og::unit(m)]
    pub grip: f64,
    /// How long its barrel is; 0: its action's, or what `size` leaves for it.
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub barrel: f64,
}

/// How a hull ends behind.
pub enum PropStern {
    /// As the kind and the make have it.
    auto,
    /// Drawn in as the bow is.
    pointed,
    /// Cut off flat.
    transom,
    /// Flat, under decks raised fore and aft.
    castle,
}

/// What shapes a boat, over its make.
#[og::desc]
pub struct PropHull {
    /// Its stern.
    pub stern: PropStern,
    /// How far its bow leans out over the water, as a share of the hull's depth; below 0 it leans in. Null: the make's.
    #[og::min(-0.5)]
    #[og::max(2)]
    #[og::unit(ratio)]
    pub rake: Option<f64>,
    /// How much of the hull's depth is under water; null: the kind's.
    #[og::min(0.1)]
    #[og::max(0.9)]
    #[og::unit(ratio)]
    pub draught: Option<f64>,
    /// How far its sails are set: 0 furled, null or 1 full.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sails: Option<f64>,
}

/// A table's top or a seat.
#[og::desc]
pub struct PropTop {
    /// Its outline.
    pub outline: PropOutline,
    /// How thick; 0: the make's.
    #[og::min(0)]
    #[og::unit(m)]
    pub thickness: f64,
    /// How far it stands out past the legs; null: the make's.
    #[og::unit(m)]
    pub overhang: Option<f64>,
    /// Boards across it; 0: as many as its depth asks for.
    #[og::max(64)]
    pub boards: u32,
}

/// What closes a cell of a case.
pub enum PropFill {
    /// Nothing: open shelves.
    open,
    /// One door, hinged at the left.
    door,
    /// Two doors.
    doors,
    /// A door with panes.
    glass,
    /// A drawer.
    drawer,
    /// A fixed panel.
    panel,
}

/// One cell of a PropBay.
#[og::desc]
pub struct PropCell {
    /// What closes it.
    pub fill: PropFill,
    /// Its share of the bay's height.
    #[og::default(1)]
    pub share: f64,
    /// Boards inside it.
    #[og::max(32)]
    pub shelves: u32,
}

/// Cells one over the other between two uprights.
#[og::desc]
pub struct PropBay {
    /// Its share of the case's width.
    #[og::default(1)]
    pub share: f64,
    /// From the top down.
    pub cells: List<PropCell>,
}

/// What a filled prop holds.
pub enum PropGoods {
    /// Of all kinds.
    mixed,
    /// Standing and lying.
    books,
    /// Of clay and glaze.
    jars,
    /// Dark and clear.
    bottles,
    /// Plates, bowls and mugs.
    crockery,
    /// Of several sizes.
    boxes,
    /// Fruit and roots.
    produce,
}

/// A piece of furniture, street furniture, a road vehicle, a weapon or a boat by a few numbers. Only `kind` is needed: what is left out follows the make and the seed.
#[og::desc]
pub struct PropDesc {
    /// What it is.
    pub kind: PropKind,
    /// How it is made.
    #[og::default(country)]
    pub make: PropMake,
    /// Another seed is another one of its kind: its proportions, legs, back, doors and colours.
    #[og::default(1)]
    pub seed: u32,
    /// How far what is left out strays by the seed: 0 gives every seed the make's plainest.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub variation: f64,
    /// Width (x), height and depth (z); 0 in one leaves it to the kind and the seed.
    #[og::min(0)]
    #[og::max(200)]
    #[og::unit(m)]
    pub size: Vector3,
    /// 0 new, 1 old: worn edges, gaps between boards, members out of true, dirt.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub wear: f64,
    /// Triangles over the usual: 0.3 for far off, 2 for close by. The cook makes levels of detail of its own.
    #[og::default(1)]
    #[og::min(0.1)]
    #[og::max(4)]
    #[og::unit(ratio)]
    pub detail: f64,
    /// How far its doors, drawers and lid stand open, a bow is drawn or a gun's action is back.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub open: f64,
    /// How full it is of `goods`: a shelf of books, a crate of fruit, a hearth of burning logs, a freighter's containers.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub filled: f64,
    /// What it holds.
    pub goods: PropGoods,
    /// What the kind counts: a shelf's boards, a chandelier's lights, a signpost's boards, a fence's rails, a ship's masts, a sheaf's arrows. 0: its own.
    #[og::max(64)]
    pub count: u32,
    /// Its legs.
    pub legs: PropLegs,
    /// Its back; a bed's head; a fence's filling.
    pub back: PropBack,
    /// Its top or seat.
    pub top: PropTop,
    /// Arms on a seat, ears on a jar, a basket's handle, a rowboat's oars, a motorboat's open cockpit; null: as the kind has them.
    pub arms: Option<bool>,
    /// How thick a seat is padded; null: the make's.
    #[og::unit(m)]
    pub padding: Option<f64>,
    /// The front of a cabinet, wardrobe, shelf, chest of drawers, counter or desk, from its left as one faces it; empty: laid out by the seed.
    pub bays: List<PropBay>,
    /// A weapon's blade, guard, head, action and sight.
    pub weapon: PropWeapon,
    /// A boat's stern, bow, draught and sails.
    pub hull: PropHull,
    /// Stuffs and colours by slot, over the make's.
    pub finishes: List<PropFinish>,
}

/// The surface of one slot that stands still, or goes with one move.
pub struct PropPart {
    /// Its slot, whose PropResult.finishes entry says what it is of.
    pub slot: String,
    /// The index in PropResult.moves of what it goes with; -1: it stands still.
    pub on: i32,
    /// xyz per vertex in metres, in the prop's frame.
    pub positions: Float32Array,
    /// Unit normals.
    pub normals: Float32Array,
    /// u v per vertex in metres, the grain along v; of slot face 0 to 1 over the picture.
    pub uvs: Float32Array,
    /// Linear rgba per vertex, to multiply the slot's colour with: tone from board to board, pale worn edges.
    pub colors: Float32Array,
    /// Counter-clockwise triangles.
    pub indices: Uint32Array,
}

/// What a slot is of, as numbers for og.render.standardMaterial. A file.model prop wears textures of the stuff besides.
pub struct PropSurface {
    /// The slot.
    pub slot: String,
    /// Its stuff.
    pub stuff: PropStuff,
    /// Linear colour.
    pub color: Color,
    /// Its roughness.
    pub roughness: f32,
    /// Its metalness.
    pub metalness: f32,
    /// Below 1 it is seen through.
    pub opacity: f32,
    /// Its lacquer, as StandardMaterialDesc.carPaint.
    pub carPaint: f32,
    /// Linear light it gives off, in color's units.
    pub emissive: Color,
}

/// Something of a prop that opens or turns: a door, a drawer, a lid, a wheel. The game moves it: an og.Interactable at its handle, an og.Door or og.Toggle for its state, and a tween of the entity that carries its parts.
pub struct PropMove {
    /// door, door-2, drawer, lid, gate, wheel, crank and so on.
    pub name: String,
    /// It slides along `axis` by `reach` metres; else it turns about it by `reach` radians.
    pub slide: bool,
    /// A point of its hinge, at rest.
    #[og::unit(m)]
    pub pivot: Vector3,
    /// The unit axis.
    pub axis: Vector3,
    /// How far, wide open.
    pub reach: f64,
    /// -1, or the index of the move whose parts are its own too, about its own pivot: three wheels of a car are its first one again.
    pub like: i32,
}

/// What a vehicle stands on, for og.Vehicle: four wheels evenly about its middle.
pub struct PropWheels {
    /// From axle to axle: Vehicle.wheelBase.
    #[og::unit(m)]
    pub wheelBase: f64,
    /// Between the wheels of a pair: Vehicle.track.
    #[og::unit(m)]
    pub track: f64,
    /// Vehicle.wheelRadius.
    #[og::unit(m)]
    pub radius: f64,
}

/// How a boat lies in the water, for og.Buoyancy on its body with its colliders.
pub struct PropAfloat {
    /// The water's surface over the model's y = 0, its keel.
    #[og::unit(m)]
    pub waterline: f64,
    /// The Buoyancy.waterDensity in which its colliders, each of its own `density`, float it at `waterline` with Buoyancy.samples 8.
    #[og::unit(kgPerM3)]
    pub waterDensity: f64,
}

/// What a PropSpot is for.
pub enum PropUse {
    /// One sits there.
    sit,
    /// One lies there.
    lie,
    /// Things are put down or kept there.
    put,
    /// A hand takes it there.
    hold,
    /// One stands there to use it: at a counter, a chair's place at a table.
    stand,
    /// It gives something out: a flue its smoke, a fire its flames, a tap.
    emit,
    /// Something is fixed there: to a wall, a hook, a plant in its soil, an arrow on its string, a gun at its port.
    mount,
    /// It strikes there: a blade from its foot along the spot's +y, `size` its extents. An og.HitVolume box of that `size` and `quaternion`, its middle half `size.y` up from `position`.
    strike,
}

/// A place on or at a prop where something is done.
pub struct PropSpot {
    /// seat, top, shelf, inside, handle, place and so on, numbered from the second: seat, seat-2.
    pub name: String,
    /// What it is for.
    pub purpose: PropUse,
    /// The middle of its foot: a seat's height under who sits there, a shelf's board.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its +z is the way who uses it faces; at a weapon's grip the way it strikes or shoots, +y up the grip.
    pub quaternion: Quaternion,
    /// The room there: width, height, depth.
    #[og::unit(m)]
    pub size: Vector3,
    /// The index in PropResult.moves of what it goes with; -1: it stands still.
    pub on: i32,
}

/// One solid of a prop, as og.Collider takes it: its fields have the same names and meanings. Several make the prop: insert each on a child entity.
pub struct PropCollider {
    /// box or cylinder.
    pub shape: ColliderShape,
    /// A box's extents.
    #[og::unit(m)]
    pub size: Vector3,
    /// A cylinder's radius.
    #[og::unit(m)]
    pub radius: f32,
    /// A cylinder's height, along its y.
    #[og::unit(m)]
    pub height: f32,
    /// Its middle, in the prop's frame.
    #[og::unit(m)]
    pub offset: Vector3,
    /// Its turn.
    pub quaternion: Quaternion,
    /// Its density: 1, but a boat's is heavy on its keel and light on deck, so that it floats level and rights itself.
    pub density: f32,
    /// The index in PropResult.moves of what it goes with; -1: it stands still.
    pub on: i32,
}

/// A light a prop gives, for og.PointLight, or og.SpotLight where it has an aim.
pub struct PropLamp {
    /// Where.
    #[og::unit(m)]
    pub position: Vector3,
    /// The way it shines; null: all round.
    pub aim: Option<Vector3>,
    /// Linear colour.
    pub color: Color,
    /// How strong, as og.PointLight.intensity: 1 is 28 571 cd, a candle 0.00005.
    pub intensity: f32,
    /// The size of what shines.
    #[og::unit(m)]
    pub radius: f32,
}

/// What og.procgen.prop made. width, depth, height, up and front are a BuildingFurniture's.
pub struct PropResult {
    /// Its surfaces, what stands still first.
    pub parts: List<PropPart>,
    /// What each slot is of.
    pub finishes: List<PropSurface>,
    /// What opens or turns.
    pub moves: List<PropMove>,
    /// Where one sits, lies, stands, takes hold and puts things.
    pub spots: List<PropSpot>,
    /// What it collides as.
    pub colliders: List<PropCollider>,
    /// The lights it gives.
    pub lamps: List<PropLamp>,
    /// Its footprint across the way it faces.
    #[og::unit(m)]
    pub width: f64,
    /// Along it.
    #[og::unit(m)]
    pub depth: f64,
    /// Its height.
    #[og::unit(m)]
    pub height: f64,
    /// How far over the floor it usually hangs.
    #[og::unit(m)]
    pub up: f64,
    /// Metres before it that its doors, drawers and who uses it need.
    #[og::unit(m)]
    pub front: f64,
    /// A vehicle's; null of all else.
    pub wheels: Option<PropWheels>,
    /// A boat's; null of all else.
    pub afloat: Option<PropAfloat>,
}

/// Make a piece of furniture, street furniture, a road vehicle, a weapon or a boat from a few numbers: its surfaces by material, what opens, where one sits, holds and puts things, its colliders and lights. `file.model`'s item `prop` cooks the same PropDesc to a textured model with levels of detail; call this with that desc, at authoring time or in the game, for the rest: `const bed = og.procgen.prop({ kind: "bed" })`, then `{ pieces: [{ kind: 0 }], width: bed.width, depth: bed.depth, height: bed.height, front: bed.front, up: bed.up }` in a BuildingDesc's furnishing. The same desc gives the same prop on every host.
/// A weapon goes in a hand by its spot `grip`, as `take` in og.BoneAttachment's example puts it there. Its spots `edge`, `head` or `point` strike and `muzzle` fires; a gun's slide, bolt, cylinder and magazine are its moves. A boat is a dynamic body with its colliders, their `density` too, and og.Buoyancy `{ waterDensity: made.afloat.waterDensity, samples: 8 }`, spawned `afloat.waterline` under the water's level.
/// A vehicle to drive is two models of one desc, its body (`piece: "still"`) and one wheel (`piece: "wheel-front-left"`) four times; `file.model` without `piece` is the whole car, for one that is parked. Its front is +z and its place is on the road under its middle, so its `depth` and `width` are og.Driver's `length` and `width`:
#[doc = r#"```ts
import { defineSystem, og, type Entity, type Quaternion, type Vector3, type World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

// The desc of the models content/models/sedan-body.ts and sedan-wheel.ts, which add their `piece`.
const sedan = { kind: "sedan", make: "modern", seed: 4 } as const;

export function spawnSedan(world: World, name: string, position: Vector3, quaternion: Quaternion): Entity {
  const made = must(og.procgen.prop(sedan)), wheels = made.wheels!;
  const car = must(world.spawn({ name, position, quaternion }));
  must(world.insert(car, og.RigidBody, { mass: 1400 }));
  for (const c of made.colliders) {
    must(world.insert(must(world.spawn({ parent: car })), og.Collider, { shape: c.shape, size: c.size, offset: c.offset, quaternion: c.quaternion }));
  }
  // Four springs under its own weight give by 9.81 / (4 * stiffness): it then stands with its place on the road.
  const suspensionRest = 0.35, suspensionStiffness = 30;
  const mountHeight = -(wheels.radius + suspensionRest - 9.81 / (4 * suspensionStiffness));
  must(world.insert(car, og.Vehicle, { wheelBase: wheels.wheelBase, track: wheels.track, wheelRadius: wheels.radius, suspensionRest, suspensionStiffness, mountHeight }));
  must(world.instantiate(must(og.load.gltf(world, "base/models/sedan-body")), { parent: car }));
  for (let i = 0; i < 4; i++) must(world.instantiate(must(og.load.gltf(world, "base/models/sedan-wheel")), { name: `${name}/wheel/${i}` }));
  return car;
}

export const Wheels = defineSystem("Wheels", { reads: [og.Vehicle], writes: [og.Transform], phase: "late" }, (_q, _time, world) => {
  const wheels = og.physics.vehicleWheels(world, world.find("car")!);
  if (!wheels.ok) return; // before the car's first step
  wheels.value.forEach((w, i) => must(world.set(world.find(`car/wheel/${i}`)!, og.Transform, { position: w.position, quaternion: w.quaternion })));
});
```"#]
#[og::aliases(
    "procedural furniture, furniture generator, prop generator, parametric furniture, table, chair, bed, cabinet, shelf, barrel, crate, chest, lamp, stove, street lamp, park bench, market stall, fence, well, cart, mailbox, trash can, car body, sedan, van, truck, pickup, lorry, bus, vehicle generator, sword, dagger, axe, mace, war hammer, spear, halberd, staff, bow, crossbow, arrow, shield, pistol, revolver, rifle, shotgun, musket, cannon, weapon generator, boat, rowboat, speedboat, yacht, sailing ship, galleon, longship, pirate ship, cargo ship, hull, seat position, socket, interaction point, open drawer"
)]
#[og::returns(
    "Refused for a number out of its range, a finish of a slot the prop has not (the slots it has are named), or a bay without cells."
)]
pub fn prop(
    /// Its kind, make, size and seed.
    desc: PropDesc,
) -> Result<PropResult> {
}
