//! The loading screen: who draws it (project.ts `publish.loading`: engine, game or page), the stages the game reports while it loads, and when it is done. Every host answers the same calls; the web page also tells whatever page frames or hosts it (window events and, when framed, postMessage), so any site can draw its own loader.
#![og::module(loading, core(stage, done, idle))]

/// Who draws the loading screen (project.ts `publish.loading`).
pub enum LoadingScreen {
    /// The engine's splash: the brand mark with the boot's progress and the stage labels, until the first frame.
    engine,
    /// The game: the splash covers only the engine's own boot, then the game's first frames are its loading screen, the clock running, until og.loading.done.
    game,
    /// The page hosting the game: no splash, the canvas hidden with the clock running until og.loading.done, and the page draws its loader from the window events.
    page,
}

/// A stage of the game's own loading (og.loading.stage).
#[og::desc]
pub struct LoadingStageDesc {
    /// The stage's id, such as `assets` or `level`; `done` is og.loading.done.
    pub id: String,
    /// How far the stage is, 0 to 1.
    #[og::min(0)]
    #[og::max(1)]
    pub fraction: f32,
    /// Text for a loader to show, in the player's language (empty: the page's own words).
    pub label: String,
}

/// Where loading is.
pub struct LoadingStatus {
    /// Who draws the loading screen on this host (natively: checked project startup's choice, as the web page would).
    pub screen: LoadingScreen,
    /// The last stage the game reported (empty: none).
    pub stage: String,
    /// Its fraction.
    pub fraction: f32,
    /// Its label.
    pub label: String,
    /// Whether the game called og.loading.done.
    pub done: bool,
    /// As og.loading.idle answers.
    pub idle: bool,
    /// Pipelines requested for off-frame compilation: asynchronously from the browser on the web, from compile workers natively. With pipelinesReady, a loading screen's count (41/96). Only goes up; 0 without a renderer or when pipelines compile in-frame.
    pub pipelinesRequested: u32,
    /// How many of them are compiled. Only goes up; equal to pipelinesRequested when none compiles.
    pub pipelinesReady: u32,
}

/// Report a stage of the game's loading: the web page sends it to the page as `og:stage` (and to the framing page), and the engine's splash shows its label and fraction. Presentation only: nothing a tick reads changes. Systems may call it.
#[og::returns("Refused for a fraction outside 0 to 1.")]
pub fn stage(
    /// The world.
    world: World,
    /// The stage, its fraction and its label.
    desc: LoadingStageDesc,
) -> Result<Void> {
}

/// The game's loading is done: a `page` screen uncovers the canvas, the page hears `og:loaded`, and with `game` the play gate (if any) shows. Call it once og.loading.idle is true, so the first frame shown draws the whole scene. On the web og.render.compile then goes on, one pipeline at a time. Calling it again does nothing.
pub fn done(
    /// The world.
    world: World,
) -> Result<Void> {
}

/// Whether the renderer has nothing left that would make a frame draw less than the scene: no pipelines compiling, no textures waiting to upload, no font faces fetched for the locale, no streamed model still fading in (og.render.reveal). False natively too while og.render.compile's pipelines compile on the compile workers. True on the web while og.render.compile makes, after og.loading.done, the variants for lit features not in use: no frame draws less without them. Always true without a renderer. Presentation only: a tick that waits for it differs between hosts, so gate play on og.load.progress.
pub fn idle(
    /// The world.
    world: World,
) -> bool {
}

/// The screen, the last stage reported and whether loading is done.
pub fn status(
    /// The world.
    world: World,
) -> LoadingStatus {
}
