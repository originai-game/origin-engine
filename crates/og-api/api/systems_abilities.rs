//! The records og.systems.abilities carries out: an og.Ability is used on a press of its action or by og.abilities.use when it has a charge, its lock has run out and its pool holds its cost; its charges return one by one. An og.Status on a target merges with one of the same kind by its stacking rule and runs out after its ticks; an og.Stat's value is its base with the og.Modifier entities naming it applied in a fixed order. Every number is the game's: an ability of 0 charges is never used.
#![og::module(abilities, core(Ability, Stat, Modifier, Status))]

/// What a second og.Status of the same kind on the same target does to the first.
pub enum StatusStacking {
    /// The first stays and takes the second's ticks; the second goes.
    refresh,
    /// The first stays, adds the second's stacks up to maxStacks and takes its ticks; the second goes.
    stack,
    /// The stronger stays (a tie keeps the first, with the second's ticks); the other goes.
    strongest,
}

/// A StatusStacking field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = StatusStacking)]
pub struct StatusStacking;

/// How an og.Modifier changes its og.Stat: all adds, then the percents summed, then each multiply.
pub enum ModifierOp {
    /// Adds its amount to the base.
    add,
    /// Its amount joins one sum: the value is times 1 + the sum (0.1 and 0.2 make 1.3).
    percent,
    /// Times 1 + its amount, one by one (0.1 and 0.2 make 1.32).
    multiply,
}

/// A ModifierOp field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ModifierOp)]
pub struct ModifierOp;

/// Something its owner uses: on a press of `action` (og.input.consume, taken only when it can be used, so an early press waits in the buffer) or by og.abilities.use, it spends a charge and its cost and starts its lock, and og.AbilityUsed is sent. Below maxCharges a charge returns every rechargeTicks. Charges and locks count the ticks time moves (none in a hit stop).
#[og::aliases(
    "skill, spell, cooldown, charges, ability slot, mana cost, Unreal GAS ability, special move"
)]
#[og::component]
pub struct Ability {
    /// Who uses it, as og.AbilityUsed reports; 0 uses its og.Parent entity, else the ability itself.
    pub owner: Entity,
    /// The input action that uses it; empty: only og.abilities.use.
    pub action: str<32>,
    /// The charges it holds at most; 0 is never used.
    #[og::min(0)]
    #[og::tunable]
    pub maxCharges: u32,
    /// The charges it has: give its first ones when it is inserted; written as it is used and recharged.
    pub charges: u32,
    /// Ticks for one charge to return while below maxCharges; 0 returns none.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub rechargeTicks: u32,
    /// Written: ticks the next charge has recharged so far (0 when full).
    #[og::unit(ticks)]
    #[og::readonly]
    pub rechargedTicks: u32,
    /// Ticks after a use before it can be used again, whatever its charges; 0 locks nothing.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub lockTicks: u32,
    /// Written: ticks of its lock left.
    #[og::unit(ticks)]
    #[og::readonly]
    pub lockLeftTicks: u32,
    /// The og.Stat a use takes `cost` from (its base: mana, stamina, ammo); 0 costs nothing.
    pub pool: Entity,
    /// What a use takes from the pool's base; a pool whose value is under it refuses the use.
    #[og::min(0)]
    #[og::tunable]
    pub cost: f32,
    /// Optional cast/wind-up ticks before og.AbilityUsed fires (0 = instant). An owner casts one ability at a time: while one of its abilities casts or channels, another with a cast time cannot be used, and its press waits in the action's buffer.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub castTicks: u32,
    /// Written: ticks remaining in the active cast wind-up (0 = not casting).
    #[og::unit(ticks)]
    #[og::readonly]
    pub castingTicks: u32,
    /// Optional channel ticks after cast completes (0 = no channel).
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub channelTicks: u32,
    /// Written: ticks remaining in an active channel (0 = not channeling).
    #[og::unit(ticks)]
    #[og::readonly]
    pub channelingTicks: u32,
    /// Whether cast/channel is cancelled if `blockTag` appears on the owner.
    pub interruptible: bool,
    /// Optional gameplay tag prefix required on owner (via og.play.tagHas) to use this ability.
    pub requireTag: str<32>,
    /// Optional gameplay tag prefix on owner (via og.play.tagHas) that blocks or interrupts this ability.
    pub blockTag: str<32>,
}

/// An og.Ability was used: sent the tick it was.
#[og::aliases("on cast, ability cast, skill used, spell cast")]
#[og::event]
pub struct AbilityUsed {
    /// The og.Ability.
    pub ability: Entity,
    /// Its owner.
    pub owner: Entity,
}

/// A number something has, on an entity of its own: `value` is `base` with every og.Modifier whose stat it is applied: adds, then percents, then multiplies, each kind in ascending order of what it adds, so the order modifiers came in never changes it. Written by og.systems.abilities each tick.
#[og::aliases(
    "attribute, stat, character stats, speed stat, strength, armor value, mana pool, stamina, Unreal attribute set"
)]
#[og::component]
pub struct Stat {
    /// Its own number: a pool's amount (og.Ability.cost takes from it), a level's strength.
    pub base: f32,
    /// Written: the base with its modifiers applied, each tick.
    #[og::readonly]
    pub value: f32,
    /// Written: true once og.systems.abilities has computed `value`.
    #[og::readonly]
    pub computed: bool,
}

/// A change to an og.Stat, on an entity of its own: a child of an og.Status counts its amount once per stack and goes with it; one without counts once until it is despawned.
#[og::aliases(
    "stat modifier, buff value, debuff value, bonus, multiplier, flat bonus, percent bonus"
)]
#[og::component]
pub struct Modifier {
    /// The og.Stat it changes.
    pub stat: Entity,
    /// How it changes it.
    pub op: ModifierOp,
    /// What it adds (add), joins to the percent sum (percent) or multiplies by 1 + (multiply); 0 changes nothing.
    pub amount: f32,
}

/// An effect on a target, its parent (og.Parent): spawned there to apply it. og.systems.abilities merges same-kind statuses by `stacking`, emits og.StatusTicked every `periodTicks` moving ticks when set, and despawns it (and its modifiers) when `ticks` runs out.
#[og::aliases(
    "status effect, buff, debuff, poison, burn, slow, haste, stun, shield, damage over time, aura"
)]
#[og::component]
pub struct Status {
    /// Which statuses on one target are one effect; empty never merges.
    pub kind: str<32>,
    /// What one of the same kind applied after it does.
    pub stacking: StatusStacking,
    /// Ticks left; 0 lasts until it is despawned.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub ticks: u32,
    /// How many stacks it holds: each of its modifiers counts this many times; 0 changes nothing.
    pub stacks: u32,
    /// The most stacks `stack` adds up to; 0 adds none.
    #[og::min(0)]
    #[og::tunable]
    pub maxStacks: u32,
    /// What `strongest` compares.
    pub strength: f32,
    /// Moving ticks between og.StatusTicked events; 0 emits none.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub periodTicks: u32,
    /// Written: moving ticks elapsed towards the next og.StatusTicked.
    #[og::unit(ticks)]
    #[og::readonly]
    pub periodElapsedTicks: u32,
    /// Written: it has been merged (or found alone) on its target.
    #[og::readonly]
    pub applied: bool,
}

/// A periodic og.Status ticked (`periodTicks > 0`): sent by og.systems.abilities each time `periodTicks` moving ticks elapse.
#[og::aliases("status tick, DoT tick, HoT tick, poison tick, burn tick, regen tick")]
#[og::event]
pub struct StatusTicked {
    /// The og.Status entity.
    pub status: Entity,
    /// Its target (og.Parent entity, or 0).
    pub target: Entity,
    /// The status's kind.
    pub kind: String,
    /// Current stacks on the status.
    pub stacks: u32,
    /// The status's strength.
    pub strength: f32,
}

/// Whether an ability can be used now: a charge, no lock, and its pool's value at least its cost.
#[og::reads(Ability, Stat, Parent)]
#[og::host(false)]
pub fn ready(
    /// The world.
    world: World,
    /// The og.Ability.
    ability: Entity,
) -> bool {
}

/// Use an ability now: a charge, its lock and its cost, then og.AbilityUsed.
#[og::aliases("cast, activate ability, trigger skill")]
#[og::host(false)]
#[og::reads(Parent)]
#[og::writes(Ability, Stat, AbilityUsed)]
#[og::returns(
    "Refused, changing nothing, without a charge, while locked or when its pool holds less than its cost, naming which."
)]
pub fn r#use(
    /// The world.
    world: World,
    /// The og.Ability.
    ability: Entity,
) -> Result<Void> {
}

/// An og.Ability as a slot shows it (og.abilities.view): its waits in seconds and whether it can be used, under the names AbilitySlot's props take.
pub struct AbilityView {
    /// The input action that uses it; empty for none.
    pub action: String,
    /// Seconds until it can be used again: its recharge while it has no charge, else what is left of its lock; 0 when neither holds it.
    pub cooldown: f32,
    /// The whole length of that wait in seconds: `cooldown` over it is the share left. 0 when it waits for nothing.
    pub cooldownMax: f32,
    /// The charges it has.
    pub charges: u32,
    /// The charges it holds at most.
    pub maxCharges: u32,
    /// What a use takes from its pool.
    pub cost: f32,
    /// Its pool holds less than its cost.
    pub unaffordable: bool,
    /// It can be used now (og.abilities.ready).
    pub ready: bool,
}

/// An og.Status on a target as a HUD shows it (og.abilities.statuses), under the names a StatusGrid effect takes.
pub struct StatusView {
    /// A stable key for it: its entity, as text.
    pub id: String,
    /// The og.Status entity.
    pub status: Entity,
    /// Its kind: what the game names and draws it by.
    pub kind: String,
    /// The stacks it holds.
    pub stacks: u32,
    /// Seconds left; 0 lasts until it is despawned.
    pub remaining: f32,
    /// Its strength.
    pub strength: f32,
}

/// What a slot shows of an ability: its cooldown in seconds (the recharge of an empty one, else its lock), its charges, its cost and whether it can be used. The fields are AbilitySlot's props, so a component spreads it: `<AbilitySlot {...slot()} icon="fire" name="Fireball" … />` with `const slot = useRead((world) => og.abilities.view(world, fireball))`.
#[og::aliases(
    "ability cooldown, cooldown seconds, skill slot data, hotbar data, cooldown remaining, ability ui"
)]
#[og::reads(Ability, Stat, Parent)]
#[og::host(false)]
#[og::returns("Null for an entity without og.Ability.")]
pub fn view(
    /// The world.
    world: World,
    /// The og.Ability.
    ability: Entity,
) -> Option<AbilityView> {
}

/// The statuses on a target, in entity order: each og.Status among `target`'s children that og.systems.abilities has applied, with its time left in seconds. The fields are a StatusGrid effect's, so a component adds only what the game owns, its icon and name: `statuses().map((s) => ({ ...s, icon: ICON[s.kind], name: t(s.kind) }))`.
#[og::aliases("buffs, debuffs, status effects on, active effects, buff bar data, effect list")]
#[og::reads(Status)]
#[og::host(false)]
pub fn statuses(
    /// The world.
    world: World,
    /// Whose statuses.
    target: Entity,
) -> List<StatusView> {
}

/// A stat's number now: its og.Stat.value once og.systems.abilities has computed it, its base while the value is still 0 (the tick it was spawned, before the systems ran), and `fallback` for no entity or one without og.Stat.
#[og::aliases("stat value, read stat, attribute value, current stat")]
#[og::reads(Stat)]
#[og::host(false)]
pub fn statValue(
    /// The world.
    world: World,
    /// The og.Stat entity, or null.
    stat: Option<Entity>,
    /// What a missing stat reads as.
    fallback: f32,
) -> f32 {
}
