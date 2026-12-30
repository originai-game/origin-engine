//! Platform services as host capabilities: the cloud store and save slots, leaderboards, telemetry, purchases, ads, achievements, the player, friends, invites, share, rooms, and host-defined extensions. Game code names a method and its arguments, never a credential, a URL or a cookie: the host owns them; every id it hands back is opaque and scoped to this game. Calls are asynchronous: each returns a request number at once and its answer arrives at the start of a later tick (og.PlatformAnswered, og.platform.result), host input like key presses. A host that lacks a method answers it `unavailable`.
#![og::module(
    platform,
    core(storeGet, result, quickPlay, callExtension, extensions, PlatformResult, QuickPlayDesc)
)]

/// The core methods that are not service methods: the store and its save slots, the leaderboards, telemetry and the catalog's head — what any host answers from its own storage. The provider's CORE_METHODS is these plus SERVICE_METHODS; capabilities is these, the services and any host-declared extensions.
pub const CORE_ONLY_METHODS: List<String> = "store.get store.set store.list leaderboard.submit leaderboard.top leaderboard.around telemetry catalog.head";

/// The service methods: purchases, ads, achievements, the player, friends, invites and share (Platform services). They need the platform's services, so a host without one answers it `unavailable`.
pub const SERVICE_METHODS: List<String> = "purchase.products purchase.buy purchase.entitlements purchase.consume ad.ready ad.show achievement.unlock achievement.progress achievement.list player.get friends.list invite.send invite.list share";

/// Every error code an answer may carry (PlatformError.code); a call may be retried later for RETRYABLE_CODES.
pub const ERROR_CODES: List<String> = "offline timeout invalid unauthorized not_found conflict too_large rate_limited unavailable failed cancelled no_fill";

/// The error codes whose call may succeed later (`retryable: true`).
pub const RETRYABLE_CODES: List<String> = "offline timeout unavailable rate_limited no_fill";

/// How a leaderboard sorts; the first submission to a board fixes it.
pub enum PlatformOrder {
    /// Higher is better (scores).
    desc,
    /// Lower is better (times).
    asc,
}

/// An answer arrived: sent by og.platform at the start of the tick it was applied, read by systems the tick after (og.platform.result has it at once).
#[og::event]
pub struct PlatformAnswered {
    /// The call's request number.
    pub request: u32,
    /// Whether it succeeded; og.platform.result has the data or the error.
    pub ok: bool,
}

/// A streaming chunk arrived for an in-flight platform call (e.g. `mind.complete` token streaming). Read its payload with `og.platform.chunkData(world, request, seq)`.
#[og::event]
pub struct PlatformChunk {
    /// The call's request number.
    pub request: u32,
    /// Zero-based sequence number of this chunk.
    pub seq: u32,
    /// True on the final chunk of the stream.
    pub done: bool,
}

/// A write to the store.
#[og::desc]
pub struct StoreSetDesc {
    /// The key: 1 to 64 of letters, digits, `.`, `_` and `-`.
    pub key: String,
    /// Any JSON value, at most 64 KiB encoded.
    pub value: WireValue,
    /// Write only if the key is at this revision (a conflict otherwise, whose error carries the revision the key is at now); 0 writes whatever is there (the last write wins).
    pub revision: u32,
    /// Write only if the key has never been written (a conflict otherwise); revision is then ignored.
    pub create: bool,
}

/// A score.
#[og::desc]
pub struct LeaderboardSubmitDesc {
    /// The board (default `main`).
    #[og::default("main")]
    pub board: String,
    /// The score, or a time in seconds for an ascending board. Required: a desc without one is refused, never submitted as 0.
    pub score: Option<f64>,
    /// How the board sorts, fixed by its first submission.
    pub order: PlatformOrder,
}

/// Which entries.
#[og::desc]
pub struct LeaderboardQueryDesc {
    /// The board (default `main`).
    #[og::default("main")]
    pub board: String,
    /// How many entries: the top `count`, or `count` around the player.
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(100)]
    pub count: u32,
}

/// A save slot: a long text (a world.snapshot()) kept across as many store keys as it needs.
#[og::desc]
pub struct SaveSlotDesc {
    /// The slot's name: 1 to 60 of letters, digits, `.`, `_` and `-` (`slot1`). Its keys are the name itself (the manifest) and `<slot>.a0`, `<slot>.a1`, ... or `<slot>.b0`, ... (the parts).
    pub slot: String,
    /// Up to 64 parts of 64 KiB each, including JSON quoting and escapes. A part never splits a UTF-8 character.
    pub text: String,
    /// What a title screen shows of the slot (`{ place, hour }`), kept in the manifest so loadSlot with metaOnly reads it without the parts: any JSON, at most 4 KiB encoded.
    pub meta: WireValue,
}

/// Which slot to read, and how much of it.
#[og::desc]
pub struct LoadSlotDesc {
    /// The slot's name, as saveSlot wrote it.
    pub slot: String,
    /// Read the manifest alone: the answer's text stays null (a title's Continue label, before the player asks for the world).
    pub metaOnly: bool,
}

/// Why a call failed.
/// Errors carry the Player's stable codes: offline, timeout, invalid, unauthorized, not_found, conflict, too_large, rate_limited, unavailable, failed, cancelled (the player backed out of a purchase, an ad or a share sheet) and no_fill (no ad to show now); retryable is true for offline, timeout, unavailable, rate_limited and no_fill.
pub struct PlatformError {
    /// offline, timeout, invalid, unauthorized, not_found, conflict, too_large, rate_limited, unavailable, failed, cancelled or no_fill.
    pub code: String,
    /// What happened, in words.
    pub message: String,
    /// Whether the same call may succeed later.
    pub retryable: bool,
    /// For a conflict of a conditional write: the revision the key is at now (read it again, merge, write at it); 0 otherwise.
    pub revision: u32,
}

/// Host attachment carried by og_platform_set_host as OGWire.
pub struct PlatformHostInfo {
    /// The provider's name, or none without a provider.
    #[og::default("none")]
    pub host: String,
    /// The methods this provider answers.
    pub capabilities: List<String>,
    /// The provider's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
    /// Whose clock time reads.
    #[og::optional]
    pub clock: String,
}

/// One queued host call carried by og_platform_take as OGWire.
pub struct PlatformHostCall {
    /// Its request number.
    pub request: u32,
    /// The provider method.
    pub method: String,
    /// The method's arguments, including provider-defined values.
    pub args: WireValue,
    /// The tick that made the request.
    pub tick: f64,
}

/// A provider's refusal; omitted retryability follows the error code.
pub struct PlatformHostError {
    /// The provider's error code.
    #[og::default("failed")]
    pub code: String,
    /// What happened, in words.
    pub message: String,
    /// Whether the same call may succeed later; absent follows the code.
    #[og::optional]
    pub retryable: bool,
    /// The current revision for a conditional-write conflict.
    #[og::optional]
    pub revision: u32,
}

/// A provider's answer carried by og_platform_answer as OGWire.
pub struct PlatformHostAnswer {
    /// Whether it succeeded; an absent discriminator is refused.
    #[og::optional]
    pub ok: bool,
    /// The provider-defined answer on success.
    pub data: WireValue,
    /// The refusal on failure.
    #[og::optional]
    pub error: PlatformHostError,
    /// The provider's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
    /// Whose clock time reads.
    #[og::optional]
    pub clock: String,
}

/// Unasked provider input carried by og_platform_notify as OGWire.
pub struct PlatformHostNotice {
    /// Its kind; an absent kind is refused.
    #[og::optional]
    pub kind: PlatformNoticeKind,
    /// The provider-defined notice data.
    pub data: WireValue,
    /// The provider's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
    /// Whose clock time reads.
    #[og::optional]
    pub clock: String,
}

/// The answer to one call.
pub struct PlatformResult {
    /// The call's request number.
    pub request: u32,
    /// Its method, such as `store.get`; a saveSlot's is `slot.save`, a loadSlot's `slot.load`.
    pub method: String,
    /// Whether it succeeded.
    pub ok: bool,
    /// The answer (see each function); null on failure.
    pub data: WireValue,
    /// Why it failed.
    #[og::optional]
    pub error: PlatformError,
    /// The tick it was answered at.
    pub tick: u32,
    /// The host's clock when it answered, UTC milliseconds since 1970 (PlatformInfo.clock says whose); 0 when the host gave none. A slot call (saveSlot, loadSlot) answers the time of the store answer that ended it.
    #[og::unit(ms)]
    pub time: f64,
}

/// What answers platform calls here.
pub struct PlatformInfo {
    /// `player` (a Player frames the game), `local` (the native host's JSON store or the browser's own storage) or `none`.
    pub host: String,
    /// The methods it answers, by name (`purchase.buy`, `ad.show`): og.platform.supports asks for one.
    pub capabilities: List<String>,
    /// Calls not answered yet.
    pub pending: u32,
    /// Whose clock og.platform.now and the answers' `time` read: `player` (the Player's answers carry its time), `browser` (the web host's own clock), `system` (the native host's), `fixed` (`og run --clock` and playtests: it starts where told and moves with the ticks) or `none`.
    pub clock: String,
}

/// Read one key of the player's store for this game.
#[og::aliases("cloud load, read save data, key value read")]
#[og::returns(
    "Refused for a malformed key. The answer's data is `{ key, value, revision }` (value null and revision 0 for a key never written)."
)]
pub fn storeGet(
    /// The world.
    world: World,
    /// The key.
    key: String,
) -> Result<u32> {
}

/// Write one key of the player's store for this game; with a revision, only if nobody wrote it since (another device, another tab).
#[og::aliases("cloud save, save data, persist key value, Steam Cloud write")]
#[og::returns(
    "Refused for a malformed key or a value over 64 KiB. The answer's data is `{ key, revision }` (the new revision); `conflict` when the key moved past desc.revision."
)]
pub fn storeSet(
    /// The world.
    world: World,
    /// The key, the value and the revision it must be at.
    desc: StoreSetDesc,
) -> Result<u32> {
}

/// How og.platform.best and og.platform.submitBest compare scores.
#[og::desc]
pub struct BestScoreDesc {
    /// Lower is better (a time): a score of 0 or less is no record, and the best is the lowest above it.
    pub lowerIsBetter: bool,
}

/// A best score as og.platform.best knows it.
pub struct BestScore {
    /// The best so far: the stored one merged with this session's og.platform.submitBest; 0 for none.
    pub best: f64,
    /// The stored one has arrived (or cannot: a host without a store, a refused read); before, `best` holds only this session's.
    pub ready: bool,
}

/// What og.platform.submitBest did.
pub struct BestSubmit {
    /// The best now.
    pub best: f64,
    /// The best before the score.
    pub previous: f64,
    /// The score beat it: it is the best now, and is written to the store unless the stored one, still to arrive, is better.
    pub isNewBest: bool,
}

/// The player's best score under a store key: the first call starts reading it (og.platform.storeGet; a call from a callback that may make no platform call, such as GameDesc.facts, starts nothing and answers what is known), later calls look for the answer and merge it with what og.platform.submitBest recorded meanwhile: the better of the two is kept, and written if it is this session's. Call it every tick a HUD shows the best. A stored number, or an object with a numeric `best`, is read; anything else counts as none. Kept with the UI's presentation stores (og.ui.scope `og.platform.best`, one store per key), outside the world's hash: a game shows it, never simulates with it. Until the answer arrives (and on a host that refuses the read) `best` is what this session submitted.
#[og::aliases("high score, best score, personal best, record, best time, load high score")]
#[og::host(false)]
pub fn best(
    /// The world.
    world: World,
    /// The store key: 1 to 64 of letters, digits, `.`, `_` and `-`.
    key: String,
    /// Whether lower is better.
    #[og::optional]
    desc: BestScoreDesc,
) -> BestScore {
}

/// Offer a score for the player's best under a store key: when it beats og.platform.best's (higher, or with lowerIsBetter lower and above 0), it becomes the best and is written to the store (og.platform.storeSet, the last write wins). It starts og.platform.best's read when nothing has; a score offered before the stored best arrives is held, and written by the next og.platform.best or og.platform.submitBest call that finds the answer, only if it beats the stored one. Call it once a run ends.
#[og::aliases("save high score, submit best, new record, record best time")]
#[og::host(false)]
pub fn submitBest(
    /// The world.
    world: World,
    /// The store key og.platform.best reads.
    key: String,
    /// The score; one that is not finite changes nothing.
    score: f64,
    /// Whether lower is better.
    #[og::optional]
    desc: BestScoreDesc,
) -> BestSubmit {
}

/// Which version of a content catalog is current: the one mutable thing about a catalog, whose versions never change once published (og.load.data reads a version's files). Poll it, every 30 to 60 seconds while the game cares: a catalog notice (og.PlatformNotice) is a hint a host may never send.
#[og::aliases("content version, world index version, published level version, catalog pointer")]
#[og::returns(
    "Refused for a malformed name. The answer's data is `{ catalog, version, manifest, published }`: the version, its manifest's integrity (`sha384-<base64>`) and when it was published (UTC ms); `not_found` for a catalog never published."
)]
pub fn catalogHead(
    /// The world.
    world: World,
    /// The catalog's name, as og.load.data's CatalogEntry.catalog.
    catalog: String,
) -> Result<u32> {
}

/// The keys of the player's store and their revisions.
#[og::returns("The answer's data is `{ keys: [{ key, revision }] }`.")]
pub fn storeList(
    /// The world.
    world: World,
) -> u32 {
}

/// Submit a score; the board keeps the player's best.
#[og::returns(
    "Refused for a score that is not finite. The answer's data is `{ board, rank, best }`, or `{ board, rank: null, queued: true }` while offline."
)]
pub fn leaderboardSubmit(
    /// The world.
    world: World,
    /// The board, the score and its order.
    desc: LeaderboardSubmitDesc,
) -> Result<u32> {
}

/// The best entries of a board, and the player's own.
#[og::aliases("high scores, leaderboard, ranking, top players")]
#[og::returns("The answer's data is `{ board, order, entries: [{ rank, name, score, me }], me }`.")]
pub fn leaderboardTop(
    /// The world.
    world: World,
    /// The board and how many.
    desc: LeaderboardQueryDesc,
) -> u32 {
}

/// The entries around the player's rank.
#[og::returns(
    "The answer's data is the leaderboardTop shape with the entries around the player's rank."
)]
pub fn leaderboardAround(
    /// The world.
    world: World,
    /// The board and how many around the player.
    desc: LeaderboardQueryDesc,
) -> u32 {
}

/// Record a game event for the game's analytics.
#[og::returns("Refused for a malformed name or attributes. Fire and forget: nothing answers.")]
pub fn telemetry(
    /// The world.
    world: World,
    /// The event: `level.started`, `level.completed`, `boss.defeated` (letters, digits, `.`, `_`; the Player files it as `game.custom.<name>`).
    name: String,
    /// Its attributes: an object of at most 16 strings (up to 512 characters), numbers, booleans or null, keys a lowercase letter then letters, digits and `_`.
    #[og::optional]
    attrs: WireValue,
) -> Result<Void> {
}

/// Call a host-defined platform extension by name with a structured payload. Check `og.platform.extensions(world)` or `og.platform.supports(world, name)` to discover extensions offered by the active host; unsupported names answer `unavailable`.
#[og::returns("Refused for an invalid extension name or an oversized payload. Otherwise returns the request number.")]
pub fn callExtension(
    /// The world.
    world: World,
    /// Extension method name (1 to 64 of letters, digits, `.`, `_` and `-`).
    name: String,
    /// Extension arguments (an object or null).
    #[og::optional]
    payload: WireValue,
) -> Result<u32> {
}

/// The host-defined platform extensions advertised by the active provider (capabilities outside the core vocabulary).
pub fn extensions(
    /// The world.
    world: World,
) -> List<String> {
}

/// Ask for the game's saved settings (volume, controls, language): store.get of the key `og.settings`. Where the Player has no store, or is offline, the shell answers from the browser's own storage; natively, from the local store.
#[og::returns(
    "The request; its answer's data is `{ key, value, revision }` (value null before the first save)."
)]
pub fn loadSettings(
    /// The world.
    world: World,
) -> u32 {
}

/// Save the game's settings under `og.settings` (the last save wins), with the same local fallback as loadSettings.
#[og::aliases("preferences, PlayerPrefs, settings persistence, options, config file")]
#[og::returns("Refused for a value that is not an object or is too large.")]
pub fn saveSettings(
    /// The world.
    world: World,
    /// The settings: an object, at most 64 KiB encoded.
    value: WireValue,
) -> Result<u32> {
}

/// Save a long text under a slot, in as many store keys as it needs, with one request: the store calls it makes take no request number of the game's. The parts go in the bank of keys the slot's last save did not use (`<slot>.a*` or `<slot>.b*`), then the manifest (`<slot>`: the bank, the part count, the length, a checksum and `meta`) is written last, at the revision read before: a save cut short leaves the last one whole, and another device's save landing meanwhile is a conflict, never a mix. A slot takes at most 129 keys (two banks of 64 parts and the manifest).
#[og::returns(
    "Refused for a malformed slot name, a text over 64 parts of 64 KiB (4 MiB) or a meta over 4 KiB. Answered once the manifest is written: data `{ slot, parts, bytes, revision }`; an error is the first refused part's or the manifest's (`conflict`: another save of the slot landed; the slot holds that one)."
)]
pub fn saveSlot(
    /// The world.
    world: World,
    /// The slot, the text and what a title shows of it.
    desc: SaveSlotDesc,
) -> Result<u32> {
}

/// Read a slot saveSlot wrote: its manifest, then its parts, joined and checked against the manifest's length and checksum. One request for all of it.
#[og::returns(
    "Refused for a malformed slot name. The answer's data is `{ slot, text, meta, parts, bytes, revision }`: text and meta null for a slot never saved, text null with metaOnly; `invalid` for a key that holds no slot manifest or parts that do not match it."
)]
pub fn loadSlot(
    /// The world.
    world: World,
    /// The slot, and whether to read its meta alone.
    desc: LoadSlotDesc,
) -> Result<u32> {
}

/// Which kind of ad.
pub enum AdKind {
    /// The player chose to watch it for a reward: the answer says whether they watched it to the end.
    rewarded,
    /// Shown at a break the game picks (between levels): the player may close it.
    interstitial,
}

/// What a notice is about.
pub enum PlatformNoticeKind {
    /// A purchase settled: a pending one completed or failed, or one was refunded. Data `{ purchase, product, quantity, state }`, state `completed`, `failed` or `refunded`.
    purchase,
    /// The player's entitlements changed without a call (bought on another device, a subscription expired): data `{ entitlements }`, the entitlements answer's shape.
    entitlements,
    /// An invite to this game arrived: data `{ invite, from: { player, name }, payload, time }`.
    invite,
    /// A content catalog may have a new version: data `{ catalog, version, manifest }`, og.platform.catalogHead's answer without `published`. Best effort: a host may send it late, twice or never, so a game polls catalogHead and treats this as a reason to poll now.
    catalog,
    /// A message from the page that frames the game, outside any platform service (a site steering a game, a launcher handing over a choice): data `{ name, ... }`, its meaning agreed between game and page. The engine gives it none; a game ignores a name it does not know.
    host,
}

/// Unasked host input arrived: sent by og.platform at the start of the tick it was applied, read by systems the tick after; read it with og.platform.notice. Registered when a game first names it (a system's reads); without it notices are still logged and readable.
#[og::event]
pub struct PlatformNotice {
    /// The notice's number, for og.platform.notice: 1 for the first, counting up.
    pub notice: u32,
    /// What it is about.
    pub kind: PlatformNoticeKind,
}

/// The purchases this world granted (og.platform.grant), so a consumable is granted once however its answer or notice comes back: a replay, a relaunch, a restored save. World state: saved, restored and hashed. Registered when a game first names it or calls og.platform.grant. Write it only through og.platform.grant.
#[og::resource]
pub struct PlatformGrants {
    /// The 64-bit hashes of the granted purchase ids, each as two u32 (low, high), oldest first: the last 256 grants.
    pub ids: List<u32, 512>,
}

/// A notice og.PlatformNotice announced.
pub struct PlatformNoticeData {
    /// Its number.
    pub notice: u32,
    /// `purchase`, `entitlements`, `invite`, `catalog` or `host`.
    pub kind: String,
    /// What it carries (see og.PlatformNoticeKind).
    pub data: WireValue,
    /// The tick it was applied at.
    pub tick: u32,
    /// The host's clock when it sent it, UTC milliseconds; 0 when it gave none.
    #[og::unit(ms)]
    pub time: f64,
}

/// Which products to describe.
#[og::desc]
pub struct ProductsDesc {
    /// Product ids as the game's store lists them (1 to 64 of letters, digits, `.`, `_` and `-`), at most 100; empty: every product the game sells.
    pub ids: List<String>,
}

/// A purchase to ask the player for.
#[og::desc]
pub struct PurchaseDesc {
    /// The product's id.
    pub product: String,
    /// How many, for a consumable.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(99)]
    pub quantity: u32,
}

/// An ad to show.
#[og::desc]
pub struct AdDesc {
    /// Rewarded or interstitial (default rewarded).
    pub kind: AdKind,
    /// Where in the game, as the game names it (`level.end`, `continue`): 1 to 64 of letters, digits, `.`, `_` and `-` (default `default`).
    #[og::default("default")]
    pub placement: String,
}

/// Progress towards an achievement.
#[og::desc]
pub struct AchievementProgressDesc {
    /// The achievement's id (1 to 64 of letters, digits, `.`, `_` and `-`).
    pub id: String,
    /// How far, 0 to 100: 100 unlocks it. Progress never goes back (a lower value keeps the higher one).
    #[og::min(0)]
    #[og::max(100)]
    pub percent: f64,
}

/// How many friends.
#[og::desc]
pub struct FriendsDesc {
    /// At most this many, those playing this game first.
    #[og::default(50)]
    #[og::min(1)]
    #[og::max(200)]
    pub count: u32,
}

/// An invite to this game.
#[og::desc]
pub struct InviteDesc {
    /// The friend's player id (og.platform.friends); empty: the host offers an invite link through the share sheet.
    pub to: String,
    /// What the invite says, at most 120 characters; empty: the host's own words.
    pub message: String,
    /// What the game hands the invited player (a room id, a level): any JSON, at most 1 KiB encoded; their og.platform.invites carries it back.
    pub payload: WireValue,
}

/// What to share through the device's share sheet.
#[og::desc]
pub struct ShareDesc {
    /// The text, 1 to 280 characters.
    pub text: String,
    /// A title, at most 80 characters; empty: the game's name.
    pub title: String,
    /// A short query the game's own Play link carries back (`?share=<path>`), at most 256 of letters, digits, `.`, `_`, `-`, `/` and `=`; empty: the plain Play link. The host builds the link: a game names no URL.
    pub path: String,
    /// Attach the frame drawn last (a score screen).
    pub image: bool,
}

/// Describe the products the game sells: titles and prices as the player's store shows them. The catalogue and the prices are the platform's.
#[og::returns(
    "Refused for a malformed id or more than 100. The answer's data is `{ products: [{ id, kind, title, description, price: { amount, currency, display } }] }`: kind `consumable`, `durable` or `subscription`, amount in the currency's units, display as the player's store writes it."
)]
pub fn products(
    /// The world.
    world: World,
    /// Which products.
    #[og::optional]
    desc: ProductsDesc,
) -> Result<u32> {
}

/// Ask the player to buy a product: the host shows its own purchase sheet and takes the money. The answer is the host's word on it; deliver a consumable with og.platform.grant and then og.platform.consume.
#[og::returns(
    "Refused for a malformed product id. Data `{ purchase, product, quantity, state }`: state `completed` or `pending` (a parent's approval or a payment; a `purchase` notice settles it). Errors: `cancelled` (the player backed out), `not_found`, `conflict` (a durable already owned), `unavailable`."
)]
pub fn purchase(
    /// The world.
    world: World,
    /// The product and how many.
    desc: PurchaseDesc,
) -> Result<u32> {
}

/// What the player owns in this game, as the host knows it: durables, active subscriptions and consumables not yet consumed.
#[og::returns(
    "The answer's data is `{ entitlements: [{ purchase, product, kind, quantity, expires }] }`, expires UTC milliseconds for a subscription, null otherwise."
)]
pub fn entitlements(
    /// The world.
    world: World,
) -> u32 {
}

/// A completed purchase reported by the host.
pub struct PurchaseReceipt {
    /// Opaque purchase id for grant and consume.
    pub purchase: String,
    /// Number of units purchased.
    pub quantity: u32,
}

/// Completed purchases of one consumable product in this tick's buy answers, settlement notices and unconsumed entitlements. Read og.PlatformAnswered and og.PlatformNotice. Ask for entitlements after loading the save. Deduplicated within the tick only: call grant before delivery and consume after saving delivery. Does not grant, consume or start a request.
#[og::host(false)]
pub fn consumables(
    /// The world receiving the host's answers.
    world: World,
    /// A consumable id from the game's store.
    product: String,
) -> List<PurchaseReceipt> {
}

/// Tell the host a consumable purchase was delivered: it leaves the entitlements. Grant it first (og.platform.grant).
#[og::returns(
    "Refused for a malformed id (1 to 128 of letters, digits, `.`, `_`, `-` and `:`). The answer's data is `{ purchase, product, consumed: true }`; `not_found` for a purchase not owned or already consumed."
)]
pub fn consume(
    /// The world.
    world: World,
    /// The purchase id an answer, an entitlement or a notice carried.
    purchase: String,
) -> Result<u32> {
}

/// Record that this world granted purchase `purchase` (in og.PlatformGrants): true the first time, false for one already granted, so a purchase's answer, notice or entitlement seen again (a replay, a relaunch, a save restored from before og.platform.consume) grants once. It records; it is not proof of payment (the host's answer is). Inside a system, declare og.PlatformGrants among its writes.
#[og::returns(
    "Whether it was new. Refused for a malformed id, or inside a system that did not declare og.PlatformGrants."
)]
pub fn grant(
    /// The world.
    world: World,
    /// The purchase id.
    purchase: String,
) -> Result<bool> {
}

/// Whether this world granted purchase `purchase` (og.platform.grant). Inside a system, declare og.PlatformGrants among its reads.
pub fn granted(
    /// The world.
    world: World,
    /// The purchase id.
    purchase: String,
) -> bool {
}

/// Ask whether an ad can be shown now, to offer a rewarded one only when there is one.
#[og::returns(
    "Refused for a malformed placement. The answer's data is `{ kind, placement, ready }`."
)]
pub fn adReady(
    /// The world.
    world: World,
    /// The kind and placement.
    desc: AdDesc,
) -> Result<u32> {
}

/// Show an ad. While it shows, the host pauses the game through its lifecycle (no ticks, no audio: on the web the Player's pause and resume) and the answer arrives after it resumed, at a tick's start. Grant a reward only on `completed`.
#[og::aliases("rewarded ad, rewarded video, interstitial, advertisement, commercial, monetisation")]
#[og::returns(
    "Refused for a malformed placement. The answer's data is `{ kind, placement, outcome }`: outcome `completed` or `skipped` for a rewarded ad, `shown` for an interstitial. Errors: `no_fill` (no ad now; retryable), `rate_limited` (the platform's frequency cap), `unavailable`."
)]
pub fn showAd(
    /// The world.
    world: World,
    /// The kind and placement.
    desc: AdDesc,
) -> Result<u32> {
}

/// Unlock an achievement. The achievements and their titles are the platform's, by id.
#[og::aliases("unlock trophy, grant achievement, Steam SetAchievement")]
#[og::returns(
    "Refused for a malformed id. The answer's data is `{ id, percent: 100, unlocked: true, new }`, new false when it was unlocked before."
)]
pub fn achievementUnlock(
    /// The world.
    world: World,
    /// The achievement's id.
    id: String,
) -> Result<u32> {
}

/// Report progress towards an achievement; 100 unlocks it.
#[og::returns(
    "Refused for a malformed id or a percent outside 0 to 100. The answer's data is `{ id, percent, unlocked, new }`."
)]
pub fn achievementProgress(
    /// The world.
    world: World,
    /// The id and how far.
    desc: AchievementProgressDesc,
) -> Result<u32> {
}

/// The player's achievements in this game.
#[og::returns(
    "The answer's data is `{ achievements: [{ id, percent, unlocked, time }] }`, time the unlock's UTC milliseconds or null."
)]
pub fn achievements(
    /// The world.
    world: World,
) -> u32 {
}

/// Who is playing: an id scoped to this game (the same player has another id in another game) and the name to show.
#[og::returns(
    "The answer's data is `{ player, name, guest }`, guest true for a player without an account."
)]
pub fn player(
    /// The world.
    world: World,
) -> u32 {
}

/// The player's friends, those playing this game first.
#[og::returns(
    "The answer's data is `{ friends: [{ player, name, online, playing }] }`, ids scoped to this game; `unauthorized` for a guest."
)]
pub fn friends(
    /// The world.
    world: World,
    /// How many.
    #[og::optional]
    desc: FriendsDesc,
) -> u32 {
}

/// Invite a friend to this game, or offer an invite link through the share sheet. The invited player opens the game with the invite in og.platform.invites.
#[og::returns(
    "Refused for a malformed friend id, a message over 120 characters or a payload over 1 KiB. The answer's data is `{ invite, to }` (to null for a link); `cancelled` when the player closed the share sheet."
)]
pub fn inviteSend(
    /// The world.
    world: World,
    /// Whom, the words and what the game hands them.
    #[og::optional]
    desc: InviteDesc,
) -> Result<u32> {
}

/// The invites to this game the player has not acted on, the one the game was opened with marked `opened`.
#[og::returns(
    "The answer's data is `{ invites: [{ invite, from: { player, name }, payload, time, opened }] }`."
)]
pub fn invites(
    /// The world.
    world: World,
) -> u32 {
}

/// Share through the device's share sheet: the text, the game's own Play link and, with image, the frame drawn last.
#[og::returns(
    "Refused for an empty text, one over 280 characters, a title over 80 or a malformed path. The answer's data is `{ shared: true, target }` (target the app the player picked, when the host knows it, else null); `cancelled` when the player closed the sheet."
)]
pub fn share(
    /// The world.
    world: World,
    /// What to share.
    desc: ShareDesc,
) -> Result<u32> {
}

/// Whether the host answers platform method `method` (`purchase.buy`, `ad.show`, `share`: og.platform.info's capabilities): what to offer the player before asking. A method it lacks is answered `unavailable`.
pub fn supports(
    /// The world.
    world: World,
    /// The method.
    method: String,
) -> bool {
}

/// A notice og.PlatformNotice announced. The engine keeps the last 256.
#[og::returns(
    "Null for a number never given, one older than the last 256, or inside a system that writes shared state in a running lockstep session."
)]
pub fn notice(
    /// The world.
    world: World,
    /// og.PlatformNotice.notice.
    notice: u32,
) -> Option<PlatformNoticeData> {
}

/// The answer to a call, once it arrived.
#[og::returns(
    "Null while it is in flight, for an unknown request, or inside a system that writes shared state in a running lockstep session."
)]
pub fn result(
    /// The world.
    world: World,
    /// The call.
    request: u32,
) -> Option<PlatformResult> {
}

/// What answers platform calls here, and what it answers.
pub fn info(
    /// The world.
    world: World,
) -> PlatformInfo {
}

/// One thing the host handed the engine, as the engine took it: an entry of og.platform.journal.
pub struct PlatformHanded {
    /// The world's tick (world.tick) when it was handed; it applies at the next tick's start.
    #[og::unit(ticks)]
    pub tick: f64,
    /// `host`, `answer`, `notice`, `shared` (a shared-world event, og_shared_deliver's, without its token), `server_host`, `server_answer`, or `server_notice`.
    pub kind: String,
    /// The call an `answer` or `server_answer` answers; 0 for the others.
    pub request: u32,
    /// What was handed, with the time the host gave it: the host's info, the answer or the notice.
    pub value: WireValue,
}

/// Everything the host handed this engine, oldest first, with the tick it was handed at: platform answers are host input, and `og replay record --platform-journal` hands these back at the same ticks, so a web session, whose answers come when the page delivers them, replays natively. A publish build keeps none until og.platform.setJournalEnabled asks.
pub fn journal(
    /// The world.
    world: World,
) -> List<PlatformHanded> {
}

/// The host's wall-clock time, UTC milliseconds since 1970, as of this tick: what the host last told the engine (when it attached, and with every answer, applied at a tick's start like the answers) moved on by the ticks since. The one wall-clock read game code may make: it is host input, so a replay with the same answers gives the same values.
#[og::aliases("real time, wall clock, date, server time, calendar day, daily reward clock")]
#[og::returns("UTC milliseconds; 0 until a host has told the time (`none`).")]
pub fn now(
    /// The world.
    world: World,
) -> f64 {
}

/// A room to create.
#[og::desc]
pub struct RoomDesc {
    /// What the room is called (at most 64 of letters, digits, `.`, `_` and `-`); empty for none. The host gives the room its id.
    pub name: String,
    /// The most peers it takes.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(16)]
    pub capacity: u32,
}

/// Quick play: what this engine waits to be matched for (og.platform.quickPlay).
#[og::desc]
pub struct QuickPlayDesc {
    /// The mode to play (at most 32 of letters, digits, `.`, `_` and `-`): only engines asking for the same mode and players are matched. Empty is `default`.
    pub mode: String,
    /// How many play together: the room is made once this many wait (set og.Lockstep.players to the same).
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(16)]
    pub players: u32,
    /// How long to wait for the others, in milliseconds; then og.RoomJoined says `timeout`. 0 waits until roomLeave.
    #[og::default(30000)]
    #[og::min(0)]
    #[og::max(600000)]
    #[og::unit(ms)]
    pub timeoutMs: u32,
    /// This player's name, as the other peers see it (og.platform.roomPeers); empty for none.
    pub name: String,
}

/// One peer in the room.
pub struct RoomPeer {
    /// Its number: the room numbers peers in join order from 0 and never gives one twice.
    pub peer: u32,
    /// Its name, as its host gave it; empty for none.
    pub name: String,
    /// Whether it is this engine.
    pub local: bool,
}

/// The room this engine is in.
pub struct RoomInfo {
    /// `none` (in no room), `joining` (roomCreate, roomJoin or quickPlay asked, not answered yet: quick play waiting for its match) or `in`.
    pub state: String,
    /// The room's id; empty in none.
    pub room: String,
    /// What carries rooms here: `relay` (natively, `og run --room` through `og relay`), `player` (the platform's rooms through the Player, on the web) or `none` (roomCreate, roomJoin and quickPlay are refused). On the web it is also `none` for the first ticks, until the page knows what carries its rooms: a request made then is taken, waits as `joining`, and og.RoomJoined answers it.
    pub host: String,
    /// This engine's peer number; 0 in none.
    pub peer: u32,
    /// Every peer present, this one included, by number.
    pub peers: List<RoomPeer>,
    /// The room a Play link to a room (`?room=<id>` on the play page) named: the engine joined it at load (og.RoomJoined answers, as for roomJoin), in place of a room the game asked for before the page knew what carries its rooms; empty without one.
    pub link: String,
}

/// A message another peer sent: what og.RoomMessage announced.
pub struct RoomMessageData {
    /// Its number (og.RoomMessage.message): 1 for the first message this engine received, counting up.
    pub message: u32,
    /// The sender's peer number.
    pub from: u32,
    /// The tick it was delivered at.
    pub tick: u32,
    /// What it carries, when it was sent as a JSON value; null when it was sent as bytes.
    pub data: WireValue,
    /// What it carries, when it was sent as bytes.
    pub bytes: Option<Uint8Array>,
}

/// roomCreate, roomJoin or quickPlay finished, or the host put this engine in a room (`og run --room`, a Play link to a room): sent at the start of the tick after the host answered. It arrives again, ok true with a new peer number, when the host took the room back after a lost connection. With ok false the engine is in no room and `reason` says why.
#[og::event]
pub struct RoomJoined {
    /// Whether this engine is in the room now.
    pub ok: bool,
    /// The room's id (at most 63 bytes); empty when not ok.
    pub room: String,
    /// This engine's peer number.
    pub peer: u32,
    /// How many peers are in the room, this one included.
    pub peers: u32,
    /// Why it failed: `unavailable` (no rooms here), `not_found`, `full`, `invalid`, `offline`, `timeout` (quick play matched nobody in time) or `cancelled` (roomLeave while joining), then a colon and the host's words; empty when ok.
    pub reason: String,
}

/// Another peer joined this engine's room.
#[og::event]
pub struct RoomPeerJoined {
    /// Its peer number.
    pub peer: u32,
    /// How many peers are in the room now.
    pub peers: u32,
}

/// A peer left this engine's room (it left, closed, or lost its connection), after every message it sent; or, with peer equal to this engine's own number, this engine is in no room any more (roomLeave, or the host lost the room).
#[og::event]
pub struct RoomPeerLeft {
    /// Its peer number.
    pub peer: u32,
    /// How many peers are in the room now (0 once this engine left).
    pub peers: u32,
}

/// Another peer's message arrived; read it with og.platform.roomMessage. Messages from one peer arrive in the order it sent them. While lockstep runs (og.Lockstep) a message is this peer's host input alone: a system that changes the world from one makes it differ from the other peers' (og.Desync); carry what all must see in og.PlayerInput.
#[og::event]
pub struct RoomMessage {
    /// The sender's peer number.
    pub from: u32,
    /// The message's number, for og.platform.roomMessage.
    pub message: u32,
    /// Whether it was sent as bytes (else as a JSON value).
    pub binary: bool,
}

/// Create a room and join it. The answer is og.RoomJoined, with the room's id to share (natively the relay names it `room-N`; on the web the platform does).
#[og::returns(
    "Refused with no room host (og.platform.roomInfo's host `none`; in the first ticks on the web the request waits for the page to name one, and og.RoomJoined says `unavailable` when there is none), while in or joining a room (roomLeave first), or for a malformed name."
)]
pub fn roomCreate(
    /// The world.
    world: World,
    /// Its name and capacity.
    #[og::optional]
    desc: RoomDesc,
) -> Result<Void> {
}

/// Join a room by its id. The answer is og.RoomJoined (with ok false and `not_found` or `full` when it cannot); then og.RoomPeerJoined and og.RoomPeerLeft as others come and go.
#[og::aliases("join lobby, join match, join session")]
#[og::returns("Refused with no room host (as roomCreate), while in or joining a room, or for a malformed id.")]
pub fn roomJoin(
    /// The world.
    world: World,
    /// The room's id: 1 to 64 of letters, digits, `.`, `_` and `-`.
    room: String,
) -> Result<Void> {
}

/// Quick play: wait to be matched with other players asking for the same mode and number of players, then play in a room of their own. The answer is og.RoomJoined once the room has filled (every matched peer hears it at once, numbered in the order they asked), or ok false with `timeout` after timeoutMs. roomLeave stops waiting (og.RoomJoined with `cancelled`). Natively `og relay` matches the engines connected to it (`og run --room ws://127.0.0.1:<port>/`); on the web the platform's matchmaking does (platform ask 21: until then the Player answers `unavailable`).
#[og::returns(
    "Refused with no room host (as roomCreate), while in or joining a room, or for a malformed mode or name."
)]
pub fn quickPlay(
    /// The world.
    world: World,
    /// The mode, the players, how long to wait and this player's name.
    #[og::optional]
    desc: QuickPlayDesc,
) -> Result<Void> {
}

/// Leave the room: og.RoomPeerLeft with this engine's own peer number answers, and the other peers hear it leave after its last message. While joining (quick play waiting for its match) it stops waiting: og.RoomJoined answers with ok false and `cancelled`.
#[og::returns("Refused when in no room and not joining one.")]
pub fn roomLeave(
    /// The world.
    world: World,
) -> Result<Void> {
}

/// Send a message to every other peer in the room, or to one: a JSON value, or bytes (a Uint8Array). It arrives as og.RoomMessage, after every earlier message of this peer.
#[og::custom]
#[og::returns("Refused when in no room, for a message over 64 KiB, or a peer not in the room.")]
pub fn roomSend(
    /// The world.
    world: World,
    /// What to send: a Uint8Array, or any JSON value; at most 64 KiB encoded.
    data: WireValue,
    /// The one peer to send it to; omitted is every other peer.
    #[og::optional]
    to: u32,
) -> Result<Void> {
}

/// The peers in this engine's room, this one included, by number; empty in none.
pub fn roomPeers(
    /// The world.
    world: World,
) -> List<RoomPeer> {
}

/// The room this engine is in, and what carries rooms here.
pub fn roomInfo(
    /// The world.
    world: World,
) -> RoomInfo {
}

/// A message og.RoomMessage announced: who sent it and what it carries. The engine keeps the last 256.
#[og::custom]
#[og::returns("Null for a number never given, or a message older than the last 256.")]
pub fn roomMessage(
    /// The world.
    world: World,
    /// og.RoomMessage.message.
    message: u32,
) -> Option<RoomMessageData> {
}

/// Read the payload of a streaming chunk announced by `og.PlatformChunk`. Read it in the tick of its event or the next: the engine keeps the 512 chunks that arrived last, and past that only those of these two ticks.
pub fn chunkData(
    /// The world.
    world: World,
    /// The call's request number.
    request: u32,
    /// The chunk's sequence number.
    seq: u32,
) -> Option<WireValue> {
}

/// Keep og.platform.journal or stop keeping it: a development build keeps it from the start, a publish build once this asks. Turning it off drops what it held; while it is on it holds everything the host handed, so a long session that does not mean to be replayed turns it off.
pub fn setJournalEnabled(
    /// The world.
    world: World,
    /// Whether host platform inputs are recorded in `og.platform.journal`.
    enabled: bool,
) {
}

/// Mark a platform request's answer/chunks as committed through lockstep replication so simulation systems may read it in a lockstep session.
pub fn commitLockstep(
    /// The world.
    world: World,
    /// The request number whose answer was committed across all lockstep peers.
    request: u32,
) {
}
