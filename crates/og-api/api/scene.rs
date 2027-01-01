//! Change scenes with assets fetched first: og.scene.preload requests a scene's streaming groups, og.scene.progress reports their arrival, and og.scene.change replaces the current scene as the next tick starts. A scene is a GameDesc.scenes name (`level2`) or canonical file.scene content id (`base/scenes/level2`).
//! What is resident is presentation: until a group arrives its models draw proxies and its sounds silence, so a change happens at the same tick on every host and in a replay. The loading screen (og.loading) covers a change to a scene that is not prepared, by itself.
#![og::module(scene, core(preload, progress, change))]

/// The scene og.scene.change put in place and the one it waits to put in place: world state, saved, restored and hashed. Registered at the first og.scene.change; a world that never changes scene keeps its type table, saves and hash.
#[og::resource]
pub struct SceneState {
    /// The asset id of the scene in place (empty: the boot scene, GameDesc.scene, which spawned at the top level).
    #[og::readonly]
    pub current: str<256>,
    /// The asset id of the scene og.scene.change asked for, put in place as the next tick starts (empty: none waits).
    #[og::readonly]
    pub pending: str<256>,
    /// The root the current scene's entities are under (0: the boot scene's, at the top level).
    #[og::readonly]
    pub root: Entity,
    /// How many changes have been put in place.
    #[og::readonly]
    pub changes: u32,
}

/// A scene change was put in place: sent as the tick starts, before any system runs, with the previous scene's entities despawned and the new one's spawned.
#[og::event]
pub struct SceneChanged {
    /// The scene now in place.
    pub scene: Asset,
    /// The scene it replaced (0: the boot scene).
    pub previous: Asset,
    /// The root the new scene's entities are under.
    pub root: Entity,
    /// How many entities it spawned.
    pub entities: u32,
}

/// How far a scene's streaming groups have arrived and whether it is prepared (og.scene.progress). Presentation, for a loading screen: never decide a tick's outcome on it in a networked game.
pub struct ScenePreload {
    /// The scene's asset id.
    pub scene: String,
    /// Every group it declares is resident (true for a scene without groups).
    pub ready: bool,
    /// Placed now, the scene is drawn whole: every group is resident and, after og.scene.preload, everything it spawns with is loaded (its models and their textures in the renderer, its sub-scenes and prefabs) with no pipeline of it still compiling. False for a scene og.scene.preload was not asked for.
    pub prepared: bool,
    /// The bytes received over the bytes of its groups' packs, 0 to 1 (1 without groups).
    #[og::min(0)]
    #[og::max(1)]
    pub fraction: f32,
    /// Bytes of its packs received so far.
    #[og::unit(bytes)]
    pub received: f64,
    /// Bytes of its packs in all.
    #[og::unit(bytes)]
    pub bytes: f64,
    /// The streaming groups it declares, by name.
    pub groups: List<String>,
    /// Those not resident yet.
    pub waiting: List<String>,
    /// Why a group failed (its og.stream.status reason, naming the group); empty otherwise.
    pub failed: String,
}

/// Load a scene and what it spawns with (its models, their textures and pipelines, its sub-scenes and prefabs) without placing it, and ask for every streaming group it declares (og.stream.request) until og.scene.release, so it is fetched and prepared while the current scene plays and is drawn whole the frame it is placed. Calling it again does nothing more. The group requests are world state, as og.stream.request's: a restore puts them back as the snapshot had them. Systems may call it: the requests are made, and what it spawns with loads, as the system returns.
#[og::aliases(
    "preload level, load the next scene in the background, async scene load, Unity LoadSceneAsync, Godot ResourceLoader.load_threaded_request"
)]
#[og::returns(
    "The scene's handle, or why not: no such scene (the reason lists GameDesc.scenes), or not cooked."
)]
pub fn preload(
    /// The world.
    world: World,
    /// A GameDesc.scenes name or the scene's asset id.
    scene: String,
) -> Result<Asset> {
}

/// How far the scene's streaming groups have arrived and whether it is prepared: answered at once from what the host has received, for a loading screen's bar. Natively a group is read at the tick boundary it is admitted, so it goes from 0 to 1.
#[og::returns("Refused for a scene that is not a GameDesc.scenes name or a cooked scene.")]
pub fn progress(
    /// The world.
    world: World,
    /// A GameDesc.scenes name or the scene's asset id.
    scene: String,
) -> Result<ScenePreload> {
}

/// Stop asking for the streaming groups og.scene.preload asked for (each unloads unless its trigger or og.stream.request still wants it). The current scene's groups are kept while it is in place.
#[og::returns("Refused for an unknown scene.")]
pub fn release(
    /// The world.
    world: World,
    /// A GameDesc.scenes name or the scene's asset id.
    scene: String,
) -> Result<Void> {
}

/// Replace the current scene with this one as the next tick starts: the current scene's root and every entity under it are despawned (the boot scene's own entities, with their descendants, for the first change), then the new scene spawns under a new root and og.SceneChanged is sent. Entities the game spawned outside a scene stay. It preloads the scene, and the previous scene's preload is released. Systems may call it.
#[og::aliases(
    "change scene, switch level, load level, Unity SceneManager.LoadScene, Godot change_scene_to_file"
)]
#[og::returns(
    "The scene's handle, or why not: an unknown scene. A scene whose entity names clash with entities that stay is not put in place: the current one stays, with a warning in the engine log."
)]
pub fn change(
    /// The world.
    world: World,
    /// A GameDesc.scenes name or the scene's asset id.
    scene: String,
) -> Result<Asset> {
}

/// The asset id of the scene in place: the last og.scene.change's, else GameDesc.scene's; null when the world started without a scene.
pub fn current(
    /// The world.
    world: World,
) -> Option<String> {
}
