//! Assertions: properties of the game checked as it runs, after the Antithesis SDK's (AssertKind: always, sometimes, reachable, unreachable, each). Each is identified by its name and the place it is called from, which the build records. Nothing an assertion does reaches the world, so a run with them hashes and replays as one without. Violations and coverage go through the probe (`assertions`) into `og run --json` and `og test`.
//! Beside them, every tick of a development or test build checks the default invariants from reflection. Not in publish builds: every member does nothing there.
#![og::module(assert, publish = false, core(always, sometimes, reachable))]

/// What an assertion asks.
pub enum AssertKind {
    /// Its condition holds on every call: a false one is a violation.
    always,
    /// Its condition holds on at least one call in the run.
    sometimes,
    /// It runs at least once in the run.
    reachable,
    /// It never runs: a call is a violation.
    unreachable,
    /// Its condition holds once for each distinct key it was called with.
    each,
}

/// One assertion call the runtime reports to the engine (og.assert.record): its first call, a violation, or its first firing in a report.
pub struct AssertRecord {
    /// The assertion's kind.
    pub kind: AssertKind,
    /// Its name.
    pub name: String,
    /// Where it is called (`src/player.ts:42`); empty when the build did not record one.
    pub location: String,
    /// The condition (true for reachable and unreachable, which have none). Required: a record without one is refused (the call answers the epoch and counts nothing).
    pub condition: Option<bool>,
    /// The bucket of an each, as text; empty otherwise.
    pub key: String,
    /// What the call passed as details (null for none).
    pub details: WireValue,
    /// The tick of the call.
    pub tick: u32,
    /// A site the build found, sent before it runs: listed, not counted as a call.
    pub declared: bool,
}

/// Who declared an assertion.
pub enum AssertOrigin {
    /// The game's og.assert calls.
    game,
    /// The engine's default invariants from reflection.
    default,
    /// A playtest's `invariant:` steps (PlaytestDesc.invariants).
    playtest,
}

/// One bucket of an each.
pub struct AssertBucket {
    /// The bucket's key, as text.
    pub key: String,
    /// Whether its condition held once.
    pub fired: bool,
    /// The first tick it held.
    pub firstTick: Option<u32>,
}

/// One assertion in the report: by its kind, name and place.
pub struct AssertSite {
    /// Its kind.
    pub kind: AssertKind,
    /// Who declared it.
    pub origin: AssertOrigin,
    /// Its name.
    pub name: String,
    /// Where it is called; for a default invariant, the record and field (`Health.hp`).
    pub location: String,
    /// Whether it was called in this report (a site the build found may never run).
    pub ran: bool,
    /// Whether a sometimes held, a reachable ran, or an each's bucket held.
    pub fired: bool,
    /// The first tick it fired.
    pub firstTick: Option<u32>,
    /// How many calls violated it.
    pub failures: u32,
    /// An each's buckets, in the order first seen.
    #[og::optional]
    pub buckets: List<AssertBucket>,
    /// An each's buckets past the 1,024 kept.
    #[og::optional]
    pub bucketsDropped: u32,
}

/// A site's first violation.
pub struct AssertViolation {
    /// The site's kind.
    pub kind: AssertKind,
    /// Who declared it.
    pub origin: AssertOrigin,
    /// Its name.
    pub name: String,
    /// Its place.
    pub location: String,
    /// The first tick it failed: the tick whose systems produced the failing state (og.Time.tick inside them), the same number for a game call, a default invariant and a playtest invariant checked after that tick.
    pub tick: u32,
    /// The entity a default invariant found it on (its probe id).
    pub entity: Option<String>,
    /// The record: a component or a resource.
    pub component: Option<String>,
    /// The field.
    pub field: Option<String>,
    /// What was there (a NaN or an infinity as text).
    pub value: WireValue,
    /// What was expected: a range, live, finite, the bounds.
    pub expected: WireValue,
    /// What went wrong, in words.
    pub message: String,
    /// What the call passed as details.
    pub details: WireValue,
    /// How many calls violated the site in this report.
    pub failures: u32,
    /// The last tick it failed.
    pub lastTick: u32,
}

/// A sometimes, reachable or each bucket that never fired.
pub struct AssertUncovered {
    /// The site's kind.
    pub kind: AssertKind,
    /// Its name.
    pub name: String,
    /// Its place.
    pub location: String,
    /// An each's bucket that never held.
    #[og::optional]
    pub key: String,
    /// Whether it was called at all (false: the run never got there).
    #[og::optional]
    pub ran: bool,
}

/// What the default invariants cost, measured outside the tick.
pub struct AssertCost {
    /// The reflected fields they check.
    pub fields: u32,
    /// The ticks they checked in this report.
    pub ticks: u32,
    /// The values they read in this report.
    pub values: f64,
    /// Their time in this report.
    #[og::unit(ms)]
    pub totalMs: f64,
    /// Their mean time a tick, in microseconds.
    pub meanUs: f64,
    /// Their slowest tick, in microseconds.
    pub maxUs: f64,
}

/// One event of the assertions' stream (probe.assertionEvents): a first firing or a first violation.
pub struct AssertEvent {
    /// `fired` (a sometimes held, a reachable ran, an each's bucket held) or `violated` (an always failed, an unreachable ran), each once per site or bucket in a report.
    pub outcome: String,
    /// The tick it happened at, numbered as AssertViolation.tick.
    pub tick: u32,
    /// The site's kind.
    pub kind: AssertKind,
    /// Who declared it.
    pub origin: AssertOrigin,
    /// Its name.
    pub name: String,
    /// Its place.
    pub location: String,
    /// An each's bucket.
    #[og::optional]
    pub key: String,
    /// What the call passed as details.
    pub details: WireValue,
    /// A violation's entity (a default invariant).
    #[og::optional]
    pub entity: Option<String>,
    /// A violation's record.
    #[og::optional]
    pub component: Option<String>,
    /// A violation's field.
    #[og::optional]
    pub field: Option<String>,
    /// A violation's value.
    #[og::optional]
    pub value: WireValue,
    /// A violation in words.
    #[og::optional]
    pub message: String,
}

/// The assertions' stream since the last read.
pub struct AssertEvents {
    /// The report the events belong to now (take moves it on).
    pub epoch: u32,
    /// In the order they happened.
    pub events: List<AssertEvent>,
    /// Events past the 4,096 held between reads.
    pub dropped: u32,
}

/// The run's assertions since the report began (the probe's assertions member).
pub struct AssertReport {
    /// The report's number: take moves it on.
    pub epoch: u32,
    /// Violating calls, summed over the sites.
    pub failures: u32,
    /// Each violated site's first violation, in the order they happened.
    pub violations: List<AssertViolation>,
    /// What never fired: a run whose sometimes never held did not test what it names.
    pub uncovered: List<AssertUncovered>,
    /// Every site seen or declared (default invariants once they fail), each with its buckets: the hints a search of the game's states starts from.
    pub sites: List<AssertSite>,
    /// Sites past the 4,096 kept.
    pub sitesDropped: u32,
    /// The default invariants' cost.
    pub defaults: AssertCost,
}

/// Where the world's entities may be: naming it turns on the default invariant that every entity's place (its og.MatrixWorld translation, else a root's og.Transform.position) lies inside min..max on every tick. A world that never names it has no bounds and keeps its hash.
#[og::aliases(
    "kill zone, kill plane, Unreal KillZ, out of bounds, fell out of the world, level limits"
)]
#[og::resource]
pub struct WorldBounds {
    /// The lowest corner.
    #[og::default(-1000, -1000, -1000)]
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub min: Vector3,
    /// The highest corner.
    #[og::default(1000, 1000, 1000)]
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub max: Vector3,
    /// Leave the bounds unchecked.
    pub off: bool,
}

/// The condition holds on every call: a false one is a violation, reported with its tick, its name, its place and `details`.
#[og::aliases("invariant, assertion, must always hold, Antithesis always")]
#[og::host(false)]
pub fn always(
    /// What must hold.
    condition: bool,
    /// What it means, in a few words: `hp never negative`.
    name: String,
    /// Values worth seeing when it fails, as `{ hp, damage }`.
    #[og::optional]
    details: Option<WireValue>,
) {
}

/// The condition holds on at least one call in the run; one that never held is listed as uncovered when the run ends.
#[og::host(false)]
pub fn sometimes(
    /// What must hold at least once.
    condition: bool,
    /// What it means: `boss reaches phase 2`.
    name: String,
    /// Values worth seeing at the first time it holds.
    #[og::optional]
    details: Option<WireValue>,
) {
}

/// This line runs at least once in the run; one that never ran is listed as uncovered.
#[og::aliases("coverage, reached, milestone, progress check, Antithesis reachable")]
#[og::host(false)]
pub fn reachable(
    /// What reaching it means: `door opened`.
    name: String,
    /// Values worth seeing the first time.
    #[og::optional]
    details: Option<WireValue>,
) {
}

/// This line never runs: running it is a violation.
#[og::host(false)]
pub fn unreachable(
    /// What reaching it would mean: `fell through the floor`.
    name: String,
    /// Values worth seeing when it does.
    #[og::optional]
    details: Option<WireValue>,
) {
}

/// One bucket per distinct key (a level, a weapon, an enemy kind): each bucket the run saw must hold its condition once (Antithesis's SOMETIMES_EACH). Buckets seen that never held are listed as uncovered, and every bucket is in the probe's report, the hints a search of the game's states starts from.
#[og::host(false)]
pub fn each(
    /// The bucket: a string, a number, or a small object of either (`{ level, weapon }`).
    key: WireValue,
    /// What must hold once in the bucket.
    condition: bool,
    /// What it means: `each level cleared`.
    name: String,
) {
}

/// The one call the members above make into the engine: a site's first call, a violation or a first firing. Game code calls those, not this. With null, it only answers the report's epoch.
#[og::returns(
    "The report's epoch: it moves on each time the probe's assertions member starts a new report."
)]
pub fn record(
    /// The world the assertion was called in.
    world: World,
    /// The call, or null.
    record: Option<AssertRecord>,
) -> u32 {
}
