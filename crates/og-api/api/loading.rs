//! The loading screen: one component of the game's, mounted with mountLoading (`@origingame/engine/ui`) in GameDesc.ui, covers the game as it opens, as og.scene.change goes to a scene that is not prepared, as a save restores another scene, and as the game builds a level itself (og.loading.cover). It is handed the progress, the stage, where the game is going, whether it waits for the player's first tap and, when loading failed, why and a `retry`. Without one the engine shows the game's name over project.ts `publish.loading`'s image and color.
//! The engine decides the rest: a scene already prepared (og.scene.preload) is changed to with no cover; otherwise the cover goes up, the world's clock stands still, and it comes off once a frame draws everything, so nothing arrives after it. Its animations and the music go on meanwhile, the game's other sounds stop where they are, and its keys and touches never reach the game. A tick computes the same however long that took.
//! In a shared world (og.shared, og.net) the others play on, so the clock does not stand still: only the player who is loading is covered, and what his character does meanwhile (stands safe, cannot be hit) is the game's to decide.
//! Before any game code runs, a web page and a desktop window show `publish.loading { image, color }`; draw the same image the same way in the component and the two are one screen.
#![og::module(loading, core(cover, stage))]

/// The level og.loading.cover goes to and how far its build is: world state, saved, restored and hashed. Registered at the first og.loading.cover; a world that never covers keeps its type table, saves and hash.
#[og::resource]
pub struct LoadingState {
    /// Where the game is going (empty: no build is asked for or under way).
    #[og::readonly]
    pub to: str<256>,
    /// og.LoadingCovered was sent and the build is under way.
    #[og::readonly]
    pub building: bool,
    /// The last og.loading.stage of this build (1: none was reported, or it is over).
    #[og::readonly]
    pub fraction: f32,
    /// The tick that stage was reported at.
    #[og::readonly]
    pub reported: u32,
}

/// The cover og.loading.cover asked for is up: build the level in the tick that reads this. Sent as the tick starts.
#[og::event]
pub struct LoadingCovered {
    /// Where the game is going, as og.loading.cover was told.
    pub to: String,
}

/// Where og.loading.cover goes.
#[og::desc]
pub struct LoadingCoverDesc {
    /// The level's own id, handed to the component and to og.LoadingCovered: at most 256 bytes.
    pub to: String,
}

/// A stage of a long build (og.loading.stage).
#[og::desc]
pub struct LoadingStageDesc {
    /// How far the build is, 0 to 1. Below 1 ticks go on under the cover, and it stays up; 1 ends the build.
    #[og::min(0)]
    #[og::max(1)]
    pub fraction: f32,
    /// What is being done, in the player's language (empty: the component's own words).
    pub label: String,
}

/// Where loading is, as the component is handed it.
pub struct LoadingStatus {
    /// The loading screen covers the game.
    pub covered: bool,
    /// It went up at once, over nothing to be seen (the opening, a restored save), so the engine does not fade it in.
    pub cut: bool,
    /// How far everything is, 0 to 1: files, the game's own stages, then what the first frame draws with. Counted as each piece is done; between two counts it is an estimate that moves on slowly, so that it does not stand still. It never goes back while covered, and is 1 only once everything is there.
    pub progress: f32,
    /// The last stage's label (empty: none).
    pub stage: String,
    /// The scene or level the game is going to (empty: it is opening).
    pub to: String,
    /// Everything is there and the game waits for the player's first tap, click or key (a web page with project.ts `publish.gate` `tap`: a browser plays no sound before it). Say so in the game's own words where the progress was; any press anywhere starts it, so draw no button that has to be hit. Never true on a desktop window.
    pub waiting: bool,
    /// Why it cannot go on, naming the file or step that did not finish, for a log and the developer (empty: it can). Tell the player in the game's own words, with a way to `retry`.
    pub error: String,
    /// The game's name (project.ts `name`).
    pub name: String,
    /// The texture of project.ts `publish.loading.image` (empty: none).
    pub image: String,
    /// project.ts `publish.loading.color`, as `#rrggbb`.
    pub color: String,
}

/// Cover the game and build a level in code: og.LoadingCovered comes in the next tick with the cover up, and that tick builds it. A build of several ticks reports og.loading.stage, the last one at 1; with none reported it is over as that tick ends. If nothing handles the event the cover comes off on the world as it is. A change of scene needs no call: og.scene.change covers by itself. Systems may call it.
#[og::aliases(
    "loading screen, show loading screen, level loading, fade to black while loading, cover the screen while building a level"
)]
#[og::returns("Refused for an empty `to` or one over 256 bytes.")]
pub fn cover(
    /// The world.
    world: World,
    /// Where the game is going.
    desc: LoadingCoverDesc,
) -> Result<Void> {
}

/// Report how far a build of several ticks is, from GameDesc.start's world or after og.LoadingCovered. The cover stays until a stage of 1, and a build that stops reporting for 600 ticks is taken as over, with a warning that names where it stood. Systems may call it.
#[og::returns("Refused for a fraction outside 0 to 1.")]
pub fn stage(
    /// The world.
    world: World,
    /// How far it is and what it does.
    desc: LoadingStageDesc,
) -> Result<Void> {
}

/// Ask again for what did not load (LoadingStatus.error): LoadingView's `retry()` calls it. Presentation only.
pub fn retry(
    /// The world.
    world: World,
) {
}

/// What mountLoading hands the component. Presentation only, different on each host: never decide a tick on it.
pub fn status(
    /// The world.
    world: World,
) -> LoadingStatus {
}
