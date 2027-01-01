use super::*;

use og_api::host::{DISPATCH_COMMAND, DISPATCH_UI};

mod assemble;
mod render;

pub(crate) use assemble::*;
pub use render::*;

// ── creation ────────────────────────────────────────────────────────────────

pub(super) fn err(e: Error) -> String {
    e.reason().to_string()
}

/// `og_engine_create`.
pub fn create(game: u32, options: &[u8]) -> Result<u32, String> {
    let options = og_api::wire::decode(Some(options), "options")?;
    create_inner(game, options)
}

fn create_inner(game: u32, options: og_api::wire::EngineCreateOptions) -> Result<u32, String> {
    let engine_id = ENGINES.with(|e| e.borrow().len() as u32);
    let seed = options.seed;
    let project = options.project.clone();
    if let Some(project) = &project {
        validate_project(project)?;
    }
    // The profile is the project's creation form's; an engine without a
    // project is 3D.
    let profile = if project
        .as_ref()
        .is_some_and(|p| p.profile == Some(og_api::wire::ProjectProfile::V2d))
    {
        og_physics::PROFILE_2D
    } else {
        og_physics::PROFILE_3D
    };
    let modules = super::Modules::default();
    modules.net.borrow_mut().host_later = options.rooms_later;
    let mount = super::Mount {
        id: engine_id,
        modules: &modules,
    };
    let mut a = assemble(game, seed, mount, profile, project.as_ref(), None)?;
    let probe = a.probe.take().expect("assemble makes a probe");
    let boot_flow = project
        .as_ref()
        .and_then(|p| p.flow.as_ref())
        .map(|f| f.dialogue.clone());
    let id_by_name = a
        .names_by_id
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), og_ecs::SchemaId::from_index(i as u32)))
        .collect();
    let state = State {
        layouts: a.layouts,
        names_by_id: a.names_by_id,
        id_by_name,
        deferred: a.deferred,
        resources: a.resources,
        systems: a.systems,
        commands: a.commands,
        names: BTreeMap::new(),
        name_of: IdMap::new(),
        name_ops: Vec::new(),
        held_names: BTreeSet::new(),
        rate: a.game.tick,
        max_catch_up_ticks: a.game.max_catch_up_ticks.max(1),
        accumulator_ms: 0.0,
        facts: a.game.facts,
        go: a.game.go.clone(),
        play: a.game.play.clone(),
        scenes: a.game.scenes.clone(),
        boot_scene: None,
        scene_source: None,
        scene_instances: Vec::new(),
        game_spawned: Default::default(),
        start: a.game.start,
        ui_setup: Some(a.game.ui_setup),
        start_failed: None,
        queued_scripts: Vec::new(),
        project,
        boot_look: (!a.game.look.is_empty()).then(|| a.game.look.clone()),
        boot_flow,
        save_version: a.game.save_version,
        ui_desc: Default::default(),
        ui_font_roles: Default::default(),
        step_ms: 0.0,
        render_ms: 0.0,
        render_serial: false,
        pass_ms: Vec::new(),
        gpu_ms: Vec::new(),
        gpu_frame_ms: None,
        frame: Default::default(),
        // A GameDesc mistake is logged at once (the others answer the call that meets them).
        log: a
            .warnings
            .iter()
            .filter(|w| w.starts_with("GameDesc."))
            .map(|w| json!({ "tick": 0, "warning": true, "text": w }))
            .collect(),
        warnings: a.warnings,
        outputs: Vec::new(),
        recorded_intents: Vec::new(),
        reloaded: None,
        profile,
        physics: Some(a.mounted.physics.clone()),
        actions: Some(a.mounted.actions.clone()),
        input_router: Some(a.mounted.input_router.clone()),
        physics_meshes: IdMap::new(),
        physics_baked: IdMap::new(),
        physics_heightfields: IdMap::new(),
        physics_instances: IdMap::new(),
        #[cfg(feature = "audio-device")]
        mic: None,
        ui_warned: BTreeSet::new(),
        ui_answers: Default::default(),
        ui_frame: Default::default(),
        ui_held_ms: 0.0,
        a11y_mirror: options.a11y,
        cursor_sent: None,
        undeclared_logged: BTreeSet::new(),
        anim: Some(a.anim.clone()),
        anim_assets: Default::default(),
        feel: Some(a.feel.clone()),
        feel_assets: Default::default(),
        pending_restore: None,
        restored: None,
    };
    og_audio::publish_link(engine_id, a.mounted.audio.clone());
    let render = Rc::new(RenderCell::new(RenderState::new(a.game.render.clone())));
    render.borrow_mut().engine = engine_id;
    render.borrow_mut().fx.realistic = profile != og_physics::PROFILE_2D;
    let engine = Rc::new(Engine {
        id: engine_id,
        world: RefCell::new(a.world),
        stepping: Cell::new(false),
        lanes: Cell::new(true),
        lane_ctx: og_lanes::LaneContext::new(),
        time_read: Default::default(),
        state: RefCell::new(state),
        assertions: probe.assertions(),
        probe: RefCell::new(probe),
        render,
        assets: RefCell::new(Assets {
            root: crate::world::assets::project_root(&options.root),
            content: options.content.clone(),
            content_later: options.content_later,
            ..Assets::default()
        }),
        modules,
        view_pool: RefCell::new(crate::data_plane::views::ActiveViewTable::new()),
    });
    {
        let (camera, settings, draw) = extract_layouts(&engine);
        let mut rs = engine.render.borrow_mut();
        rs.camera = camera;
        rs.settings = settings;
        rs.draw = draw;
        rs.scene.effects.prepare_trails = engine
            .state
            .borrow()
            .systems
            .iter()
            .any(|s| s.writes.iter().any(|name| name == "og.Trail"));
        rs.fx.anim = Some(a.anim.clone());
        rs.camera_presentation = a.feel.camera_presentation.clone();
        rs.feel.feel = Some((a.feel.clone(), a.feel_records.clone()));
    }
    rprobe::install(&engine, a.game.facts)?;
    {
        let mut probe = engine.probe.borrow_mut();
        for commit in crate::registry::COMMIT {
            commit(&engine, probe.inbox());
        }
        register_module_actions(&mut probe, engine_id);
    }
    for created in crate::registry::CREATED {
        created(&engine, &options);
    }
    ENGINES.with(|e| e.borrow_mut().push(Some(engine.clone())));
    #[cfg(not(feature = "publish"))]
    rprobe::set_reloader(&engine);

    // The game's bundle and its first scene, before the first tick.
    if !engine.assets.borrow().root.is_empty() {
        let i = engine.assets.borrow_mut().open_bundle("cooked");
        engine.assets.borrow_mut().default_bundle = Some(i);
    }
    // With `deferStart` the scene waits for the first tick boundary too: the
    // web host transcodes the bundle's Basis textures only once its renderer
    // is attached, and a scene spawned before that finds none of them.
    let defer = options.defer_start;
    if let Some(path) = a.game.scenes.get(&a.game.scene) {
        engine.state.borrow_mut().boot_scene = Some(path.clone());
        if !defer {
            boot_scene(&engine);
        }
    }
    // GameDesc.look's antialias, before the host attaches its renderer.
    if !a.game.look.is_empty() {
        super::look::boot_antialias(&engine, &a.game.look);
    }
    // `deferStart`: the host attaches its renderer and reports the viewport
    // first; start then runs at the first tick boundary.
    if !defer {
        run_start(&engine)?;
    }
    Ok(engine_id)
}

/// GameDesc.start, once, when the first scene is in (or there is none).
pub(super) fn run_start(eng: &Engine) -> Result<(), String> {
    // Registration is pending even without a GameDesc.ui callback. Once it
    // ran, project defaults must not replace the game's live configuration.
    if eng.state.borrow().ui_setup.is_none() {
        return Ok(());
    }
    if eng.state.borrow().boot_scene.is_some() {
        return Ok(());
    }
    // What the modules hold start for (the registry's HOLD_START), as it
    // waits for the scene.
    if eng.state.borrow().start.is_some() && crate::registry::HOLD_START.iter().any(|h| h(eng)) {
        return Ok(());
    }
    let look = eng.state.borrow_mut().boot_look.take();
    if let Some(path) = look
        && let Err(e) = super::look::load(eng, &path).and_then(|i| super::look::apply(eng, i))
    {
        let text = format!("GameDesc.look: {e}; the world starts without it");
        let mut st = eng.state.borrow_mut();
        st.log
            .push(json!({ "tick": 0, "warning": true, "text": text }));
        st.warnings.push(text);
    }
    // The modules' own starts (project.ts's `flow`), before GameDesc.start.
    for before in crate::registry::BEFORE_START {
        if let Err(text) = before(eng) {
            eng.state.borrow_mut().start_failed = Some(text.clone());
            return Err(text);
        }
    }
    let start = eng.state.borrow_mut().start.take();
    if let Some(start) = start {
        before_structural(eng);
        if let Err(e) = call(eng, DISPATCH_COMMAND, start, json!([])) {
            // The scene or look the world started without is usually why
            // start threw, and its warning never reaches a host once no tick
            // runs: name it with the failure.
            let before: String = eng
                .state
                .borrow()
                .warnings
                .iter()
                .filter(|w| w.starts_with("GameDesc.scene") || w.starts_with("GameDesc.look"))
                .map(|w| format!("\n  before it: {w}"))
                .collect();
            let text = format!(
                "GameDesc.start threw, so the world is half-built and does not run: {e}{before}"
            );
            eng.state.borrow_mut().start_failed = Some(text.clone());
            return Err(text);
        }
    }
    let ui_setup = eng.state.borrow_mut().ui_setup.take();
    if let Some(callback) = ui_setup {
        run_ui_registration(eng, callback)?;
    }
    Ok(())
}

pub(crate) fn run_ui_registration(eng: &Engine, callback: Option<u32>) -> Result<(), String> {
    if callback.is_none() && hooks().is_none() {
        return Ok(());
    }
    // Boot scenes queue their names just like GameDesc.start does. Commit
    // gameplay setup before the UI read-only guard: the host's probe hello
    // flushes those names and must not look like a write by UI registration.
    crate::author::probe::flush_names(eng);
    let before = eng.world_ref()?.world_hash();
    // An absent callback on reload is still a registration pass: it disposes
    // the presentation IDs removed with the old GameDesc.ui.
    let result = call(eng, DISPATCH_UI, callback.unwrap_or(u32::MAX), json!(null));
    let after = eng.world_ref()?.world_hash();
    let result = if before == after {
        result.map(|_| ())
    } else {
        Err("registration changed world_hash; UI setup may only read gameplay state".into())
    };
    result.map_err(|reason| {
        let reason = format!("GameDesc.ui: {reason}");
        eng.state.borrow_mut().start_failed = Some(reason.clone());
        reason
    })
}

/// Spawns GameDesc.scene once its bundle is ready; a failed bundle is a
/// warning and the world starts without it.
pub(super) fn boot_scene(eng: &Engine) {
    let Some(path) = eng.state.borrow().boot_scene.clone() else {
        return;
    };
    let status = {
        let assets = eng.assets.borrow();
        match assets.default_bundle {
            None => Status::Failed(format!(
                "scene '{path}' was not loaded: the host gave no project root, so no cooked bundle is open"
            )),
            Some(i) => assets.entries[i].status.clone(),
        }
    };
    let result = match status {
        Status::Pending => return,
        Status::Failed(e) => Err(e),
        Status::Ready => super::assets::load_scene(eng, &path).and_then(|i| {
            let scene = match &eng.assets.borrow().entries[i].payload {
                super::assets::Payload::Scene(s) => s.clone(),
                _ => return Err(format!("{path} is not a scene")),
            };
            super::assets::spawn_scene(eng, &scene, None).map(|_| {
                eng.state.borrow_mut().scene_source = Some(scene.id.clone());
            })
        }),
    };
    let mut st = eng.state.borrow_mut();
    st.boot_scene = None;
    if let Err(e) = result {
        st.warnings
            .push(format!("GameDesc.scene: {e}; the world starts without it"));
        st.log
            .push(json!({ "tick": 0, "warning": true, "text": format!("GameDesc.scene: {e}") }));
    }
    let warnings = std::mem::take(&mut eng.assets.borrow_mut().warnings);
    for w in warnings {
        st.log
            .push(json!({ "tick": 0, "warning": true, "text": w }));
    }
}

/// `og_engine_destroy`.
pub fn destroy(id: u32) -> bool {
    let Ok(eng) = engine(id) else { return false };
    if eng.stepping.get() {
        return false;
    }
    before_structural(&eng);
    og_audio::retire_link(id);
    #[cfg(not(feature = "publish"))]
    crate::author::seam5::clear_engine(id);
    HANDLES.with(|t| {
        t.borrow_mut().streams.retain(|_, (w, _)| *w != id);
    });
    ENGINES.with(|e| {
        if let Some(slot) = e.borrow_mut().get_mut(id as usize) {
            *slot = None;
        }
    });
    true
}
