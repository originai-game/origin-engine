//! The runtime's modules: every place one takes part in an engine, each
//! a list in the order the engine runs it. The engine's core
//! (`engine/creation.rs`, `engine/lazy.rs`, `engine/module_state.rs`,
//! `lib.rs`) walks these lists and names no module, so a new module is
//! its own files, its `mod` line in `bind.rs` and its lines here.
//!
//! The lists are separate because their orders are: the order lazy
//! records are registered in is a world's type table (so its hash), the
//! mounts' order is the systems' schedule and the before-tick hooks' is
//! what each reads of the others. Each is written out, never sorted.

use crate::engine::lazy::Lazy;
use crate::engine::{Engine, Mount};
use crate::host::codec::Layout;
use crate::{
    bind::agents, bind::contact_response, bind::destruction, bind::destruction2d, bind::flow,
    bind::forces, bind::i18n, bind::mind, bind::modules, bind::net, bind::particles, bind::play,
    bind::shared, bind::sight, bind::story, bind::table, bind::terrain, bind::timeline, bind::vfx,
    bind::video, bind::water, bind::wind, engine::invariants, host::platform, host::server,
    present::loading, world::assets, world::buildings, world::origin, world::scenes, world::stream,
    world::tiles,
};
use og_core::Reflect;
use og_ecs::World;
use og_physics::PhysicsSystem;
use std::collections::BTreeMap;

/// Each module's state on one engine.
#[derive(Default)]
pub(crate) struct Modules {
    /// The engine's presentation-only camera state (shake, punch, kick): the feel systems' and
    /// what every module that shakes the camera pushes to, from the moment it is installed.
    pub camera: crate::present::camera_presentation::SharedCameraPresentation,
    pub water: water::ModuleState,
    pub destruction: destruction::ModuleState,
    pub destruction2d: destruction2d::ModuleState,
    pub particles: particles::ModuleState,
    pub vfx: vfx::ModuleState,
    pub timeline: timeline::ModuleState,
    pub town: crate::bind::town::ModuleState,
    pub traffic: crate::bind::traffic::ModuleState,
    pub terrain: terrain::ModuleState,
    pub video: video::ModuleState,
    pub cells: stream::cells::ModuleState,
    pub stream: stream::ModuleState,
    pub tiles: tiles::ModuleState,
    pub buildings: buildings::ModuleState,
    /// The assets the world's ticks made.
    pub numbers: assets::numbers::Count,
    pub made: std::cell::RefCell<assets::numbers::Made>,
    pub agents: agents::ModuleState,
    pub story: story::ModuleState,
    pub flow: flow::ModuleState,
    pub platform: platform::ModuleState,
    pub server: server::ModuleState,
    pub net: net::ModuleState,
    pub i18n: i18n::ModuleState,
    pub ui: modules::ModuleState,
    pub invariants: invariants::ModuleState,
    pub origin: origin::ModuleState,
    pub air: wind::ModuleState,
    pub forces: forces::ModuleState,
    pub sight: sight::ModuleState,
    pub shared: shared::ModuleState,
    pub scenes: scenes::ModuleState,
    pub loading: loading::ModuleState,
    pub table: table::ModuleState,
    pub play: play::ModuleState,
    pub mind: mind::ModuleState,
}

/// Every lazily registered engine record.
pub(crate) const LAZY: &[Lazy] = &[
    // the runtime itself writes and reads it; no module to grant.
    Lazy {
        name: crate::world::prefab::LINK,
        enable: |_, _| Ok(()),
    },
    // og-ecs indexes og.PersistentId automatically once registered.
    Lazy {
        name: "og.PersistentId",
        enable: |w, _| w.register::<og_ecs::PersistentId>().map(|_| ()),
    },
    // og.nav reads it.
    Lazy {
        name: "og.NavFilter",
        enable: |w, _| crate::bind::nav::enable_filters(w),
    },
    // og.nav reads it (crowd avoidance).
    Lazy {
        name: "og.Crowd",
        enable: |w, _| crate::bind::nav::enable_crowds(w),
    },
    // og.ai sends them once a behaviour with a game action is loaded.
    Lazy {
        name: "og.AiActionStarted",
        enable: |w, _| crate::bind::ai::enable_action_started(w),
    },
    Lazy {
        name: "og.AiActionStopped",
        enable: |w, _| crate::bind::ai::enable_action_stopped(w),
    },
    // og.nav sends them once a navmesh has an off-mesh link (TOGETHER).
    Lazy {
        name: "og.NavLinkReached",
        enable: |w, _| crate::bind::nav::enable_links(w),
    },
    Lazy {
        name: "og.NavLinkCompleted",
        enable: |w, _| crate::bind::nav::enable_links(w),
    },
    Lazy {
        name: "og.NavLinkAborted",
        enable: |w, _| crate::bind::nav::enable_links(w),
    },
    // og.net sends them once a world runs lockstep in a room.
    Lazy {
        name: "og.SeatDropped",
        enable: |w, _| w.grant(crate::bind::net::NET_SYSTEM, &["og.SeatDropped"]),
    },
    Lazy {
        name: "og.SeatRejoined",
        enable: |w, _| w.grant(crate::bind::net::NET_SYSTEM, &["og.SeatRejoined"]),
    },
    Lazy {
        name: "og.PeerStalled",
        enable: |w, _| w.grant(crate::bind::net::NET_SYSTEM, &["og.PeerStalled"]),
    },
    // og.platform sends it once a game names it; the grants are the
    // runtime's own (og.platform.grant writes them).
    Lazy {
        name: crate::host::platform::NOTICE,
        enable: |w, _| {
            w.grant(
                crate::host::platform::PLATFORM_SYSTEM,
                &[crate::host::platform::NOTICE],
            )
        },
    },
    Lazy {
        name: crate::host::platform::GRANTS,
        enable: |w, _| crate::host::platform::enable_grants(w),
    },
    Lazy {
        name: crate::host::server::ANSWERED,
        enable: |w, _| {
            w.grant(
                crate::host::server::SERVER_SYSTEM,
                &[crate::host::server::ANSWERED],
            )
        },
    },
    Lazy {
        name: crate::host::server::NOTICE,
        enable: |w, _| {
            w.grant(
                crate::host::server::SERVER_SYSTEM,
                &[crate::host::server::NOTICE],
            )
        },
    },
    // R9: GPU crowds, read by extraction alone (no system is granted it).
    Lazy {
        name: "og.CrowdAnimation",
        enable: |_, _| Ok(()),
    },
    // og.destruction: its system and state block once a game names any of
    // its records (TOGETHER), the last one registered enabling it.
    Lazy {
        name: crate::bind::destruction::DESTRUCTIBLE,
        enable: crate::bind::destruction::enable,
    },
    Lazy {
        name: crate::bind::destruction::CHUNK,
        enable: crate::bind::destruction::enable,
    },
    Lazy {
        name: crate::bind::destruction::FRACTURED,
        enable: crate::bind::destruction::enable,
    },
    Lazy {
        name: crate::bind::destruction::RESOURCE,
        enable: crate::bind::destruction::enable,
    },
    // og.destruction2d: its system and state block once a game names any
    // of og.PixelTerrain, og.PixelPiece or og.PixelDetached.
    Lazy {
        name: crate::bind::destruction2d::TERRAIN,
        enable: crate::bind::destruction2d::enable,
    },
    Lazy {
        name: crate::bind::destruction2d::PIECE,
        enable: crate::bind::destruction2d::enable,
    },
    Lazy {
        name: crate::bind::destruction2d::DETACHED,
        enable: crate::bind::destruction2d::enable,
    },
    // time groups, read by the modules that scale an entity's dt.
    // Naming either registers both (TOGETHER).
    Lazy {
        name: "og.TimeGroup",
        enable: |w, _| enable_time_groups(w, og_core::TimeGroup::NAME),
    },
    Lazy {
        name: "og.TimeGroups",
        enable: |w, _| enable_time_groups(w, og_core::TimeGroups::NAME),
    },
    // og.story's resource and events, registered at the first
    // og.story.load (together, TOGETHER); og.story sends the events and
    // writes the resource.
    Lazy {
        name: crate::bind::story::STORY,
        enable: |w, _| w.grant(crate::bind::story::SYSTEM, &[crate::bind::story::STORY]),
    },
    Lazy {
        name: crate::bind::story::SHOWN,
        enable: |w, _| w.grant(crate::bind::story::SYSTEM, &[crate::bind::story::SHOWN]),
    },
    Lazy {
        name: crate::bind::story::ENDED,
        enable: |w, _| w.grant(crate::bind::story::SYSTEM, &[crate::bind::story::ENDED]),
    },
    Lazy {
        name: crate::bind::story::CHECK,
        enable: |w, _| w.grant(crate::bind::story::SYSTEM, &[crate::bind::story::CHECK]),
    },
    Lazy {
        name: crate::bind::story::QUEST_UPDATED,
        enable: |w, _| {
            w.grant(
                crate::bind::story::SYSTEM,
                &[crate::bind::story::QUEST_UPDATED],
            )
        },
    },
    Lazy {
        name: crate::bind::story::STORY_EVENT,
        enable: |w, _| {
            w.grant(
                crate::bind::story::SYSTEM,
                &[crate::bind::story::STORY_EVENT],
            )
        },
    },
    Lazy {
        name: crate::bind::story::BARK_SAID,
        enable: |w, _| w.grant(crate::bind::story::SYSTEM, &[crate::bind::story::BARK_SAID]),
    },
    // og.flow: its system once a game loads a flow (og.flow.load registers
    // its records together, TOGETHER).
    Lazy {
        name: crate::bind::flow::RECORDS[0],
        enable: crate::bind::flow::enable,
    },
    Lazy {
        name: crate::bind::flow::RECORDS[1],
        enable: crate::bind::flow::enable,
    },
    Lazy {
        name: crate::bind::flow::RECORDS[2],
        enable: crate::bind::flow::enable,
    },
    Lazy {
        name: crate::bind::flow::RECORDS[3],
        enable: crate::bind::flow::enable,
    },
    Lazy {
        name: crate::bind::flow::RECORDS[4],
        enable: crate::bind::flow::enable,
    },
    Lazy {
        name: crate::bind::flow::RECORDS[5],
        enable: crate::bind::flow::enable,
    },
    Lazy {
        name: crate::bind::flow::RECORDS[6],
        enable: crate::bind::flow::enable,
    },
    Lazy {
        name: crate::bind::flow::RECORDS[7],
        enable: crate::bind::flow::enable,
    },
    // world cells, read and written by the runtime's before-tick
    // hook (stream::cells); no module to grant. Naming any of the cell's
    // records registers them together; an anchor alone is its own.
    Lazy {
        name: crate::world::stream::cells::CELL,
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: crate::world::stream::cells::MEMBER,
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: crate::world::stream::cells::EVENT,
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: crate::world::stream::cells::ANCHOR,
        enable: |_, _| Ok(()),
    },
    // R11: 2D lighting, read by extraction alone (no system is granted
    // them): a world without 2D lights keeps its type table, hash and
    // frames whatever these records become.
    Lazy {
        name: "og.Lighting2D",
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: "og.Light2D",
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: "og.Occluder2D",
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: "og.LightMask2D",
        enable: |_, _| Ok(()),
    },
    // R3: global illumination's settings, read by extraction alone: a world
    // that never names them keeps its type table and hash.
    Lazy {
        name: crate::present::fx::GLOBAL_ILLUMINATION,
        enable: |_, _| Ok(()),
    },
    // The lens flare's settings, read by extraction alone.
    Lazy {
        name: crate::present::fx::LENS_FLARE,
        enable: |_, _| Ok(()),
    },
    // Rain on the lens, read by extraction alone.
    Lazy {
        name: crate::present::fx::LENS_RAIN,
        enable: |_, _| Ok(()),
    },
    // R12: the runtime's before-tick hook reads and writes them
    // (crate::world::origin); og.physics.env reads zero for sea wave coordinates.
    Lazy {
        name: crate::world::origin::RESOURCE,
        enable: |w, _| crate::bind::physics_ext::enable_env(w, crate::world::origin::RESOURCE),
    },
    Lazy {
        name: crate::world::origin::EVENT,
        enable: |_, _| Ok(()),
    },
    // The world's edge: the default invariants read it (crate::engine::invariants),
    // og.edge answers it for the entities with a rule.
    Lazy {
        name: crate::bind::bounds::BOUNDS,
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: crate::bind::bounds::RULE,
        enable: crate::bind::bounds::enable,
    },
    Lazy {
        name: crate::bind::bounds::EVENT,
        enable: crate::bind::bounds::enable,
    },
    // og.video plays it; a world without footage keeps its hash
    // whatever the player's layout becomes.
    Lazy {
        name: crate::bind::video::PLAYER,
        enable: |w, _| {
            w.grant(
                crate::bind::video::VIDEO_SYSTEM,
                &[crate::bind::video::PLAYER],
            )
        },
    },
    // og.MediaIntent asks a player to change at the tick boundary, once a
    // game names it.
    Lazy {
        name: crate::bind::video::MEDIA_INTENT,
        enable: |w, _| {
            w.grant(
                crate::bind::video::VIDEO_SYSTEM,
                &[crate::bind::video::MEDIA_INTENT],
            )?;
            w.grant(
                crate::bind::modules::UI_END,
                &[crate::bind::video::MEDIA_INTENT],
            )
        },
    },
    // 3D VFX: og.vfx plays composed effects, sends og.VfxEvent and
    // og.VfxEnded and plays their parts, once a game names one of them.
    Lazy {
        name: crate::bind::vfx::COMPONENT,
        enable: crate::bind::vfx::enable,
    },
    Lazy {
        name: crate::bind::vfx::EVENT,
        enable: crate::bind::vfx::enable,
    },
    Lazy {
        name: crate::bind::vfx::PART,
        enable: crate::bind::vfx::enable,
    },
    Lazy {
        name: crate::bind::vfx::ENDED,
        enable: crate::bind::vfx::enable,
    },
    // What an effect's contacts keep and send.
    Lazy {
        name: crate::bind::vfx::contact::CONTACT,
        enable: |w, _| enable_contacts(w, crate::bind::vfx::contact::CONTACT),
    },
    Lazy {
        name: crate::bind::vfx::contact::HIT,
        enable: |w, _| enable_contacts(w, crate::bind::vfx::contact::HIT),
    },
    // R7: og.particles simulates the systems whose emitters send events
    // and sends them, once a game names the event.
    Lazy {
        name: crate::bind::particles::EVENT,
        enable: crate::bind::particles::enable,
    },
    // R10: virtual cameras; og.camera's brain writes them (and
    // og.PostEffects, for a shot's focus). Naming one registers all three.
    Lazy {
        name: crate::present::feel::vcam::VCAM,
        enable: |w, _| crate::present::feel::vcam::enable(w, crate::present::feel::vcam::VCAM),
    },
    Lazy {
        name: crate::present::feel::vcam::BRAIN,
        enable: |w, _| crate::present::feel::vcam::enable(w, crate::present::feel::vcam::BRAIN),
    },
    Lazy {
        name: crate::present::feel::vcam::CUT,
        enable: |w, _| crate::present::feel::vcam::enable(w, crate::present::feel::vcam::CUT),
    },
    Lazy {
        name: crate::present::feel::vcam::DROPPED,
        enable: |w, _| crate::present::feel::vcam::enable(w, crate::present::feel::vcam::DROPPED),
    },
    // R4: the clouds, read by extraction alone (no system is granted them):
    // a world without them keeps its type table and hash.
    Lazy {
        name: "og.Clouds",
        enable: |_, _| Ok(()),
    },
    // The aurora: read by extraction alone, as the clouds.
    Lazy {
        name: "og.Aurora",
        enable: |_, _| Ok(()),
    },
    // R5: the 3D water and its forms, read by extraction and the tick's
    // environment system (og.Buoyancy, og.physics.waterHeight): a world
    // without water keeps its type table and hash.
    Lazy {
        name: "og.Water",
        enable: |w, _| crate::bind::physics_ext::enable_env(w, "og.Water"),
    },
    Lazy {
        name: "og.Sea",
        enable: |w, _| crate::bind::physics_ext::enable_env(w, "og.Sea"),
    },
    Lazy {
        name: "og.Lake",
        enable: |w, _| crate::bind::physics_ext::enable_env(w, "og.Lake"),
    },
    Lazy {
        name: "og.River",
        enable: |w, _| crate::bind::physics_ext::enable_env(w, "og.River"),
    },
    Lazy {
        name: "og.TerrainWater",
        enable: |w, _| crate::bind::physics_ext::enable_env(w, "og.TerrainWater"),
    },
    // The ground cover and its forms, read by extraction alone: a world
    // without cover keeps its type table and hash.
    Lazy {
        name: "og.GroundCover",
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: "og.CoverBlades",
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: "og.CoverMesh",
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: "og.CoverModel",
        enable: |_, _| Ok(()),
    },
    // The terrain component, read by extraction (and describe) and og.physics.env (seabed);
    // one placed is solid.
    Lazy {
        name: "og.Terrain",
        enable: |w, m| {
            crate::bind::physics_ext::enable_env(w, "og.Terrain")?;
            terrain::make_solid(w, m.id)
        },
    },
    // T3: terrain stamps, read by extraction alone: a world without one
    // keeps its type table and hash.
    Lazy {
        name: "og.TerrainStamp",
        enable: |_, _| Ok(()),
    },
    // Area 4: the wind.
    Lazy {
        name: "og.Wind",
        enable: |w, _| crate::bind::physics_ext::enable_env(w, "og.Wind"),
    },
    // How far the wind has come: written as each tick starts (bind::wind),
    // once a wind blows.
    Lazy {
        name: crate::bind::wind::STATE,
        enable: |w, _| crate::bind::physics_ext::enable_env(w, crate::bind::wind::STATE),
    },
    // Area 4 (G2, G3): the wind's motors and the cover's pushers.
    Lazy {
        name: "og.WindMotor",
        enable: |w, _| enable_field(w, "og.WindMotor"),
    },
    // What stirs the water, handed to the physics' wakes (og.physics.env).
    Lazy {
        name: "og.WaterStir",
        enable: |w, _| enable_field(w, "og.WaterStir"),
    },
    Lazy {
        name: "og.CoverPusher",
        enable: |_, _| Ok(()),
    },
    // What nothing grows in, read by extraction alone: a world without one
    // keeps its type table and hash.
    Lazy {
        name: "og.CoverClearing",
        enable: |_, _| Ok(()),
    },
    // A region's acceleration, read right before physics (og.physics.env).
    Lazy {
        name: "og.ForceField",
        enable: |w, _| enable_field(w, "og.ForceField"),
    },
    // Fog inside a region, read by extraction alone.
    Lazy {
        name: "og.FogVolume",
        enable: |w, _| {
            crate::bind::physics_ext::grant_mounted(w, crate::bind::vfx::SYSTEM, "og.FogVolume")
        },
    },
    // The shape of a region on its entity: og.audio bounds an
    // og.ReverbZone by it, and og.physics.env reads it for og.ForceField.
    Lazy {
        name: "og.Volume",
        enable: |w, _| {
            og_audio::enable_volumes(w)?;
            enable_field(w, "og.Volume")
        },
    },
    // R4: the weather's simulated state and its strikes; og.weather writes
    // and sends them, and og.physics.env dries the rivers' banks by it. Naming either registers both.
    Lazy {
        name: crate::bind::weather::STATE,
        enable: |w, _| {
            crate::bind::weather::enable(w, crate::bind::weather::STATE)?;
            crate::bind::physics_ext::enable_env(w, crate::bind::weather::STATE)
        },
    },
    Lazy {
        name: crate::bind::weather::STRIKE,
        enable: |w, _| crate::bind::weather::enable(w, crate::bind::weather::STRIKE),
    },
    // The forms of cloud and the weathers a game declares in numbers: the
    // renderer reads the clouds', og.weather the weather's.
    Lazy {
        name: crate::bind::forms::CLOUD,
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: crate::bind::forms::CIRRUS,
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: crate::bind::forms::WEATHER,
        enable: |w, _| {
            crate::bind::weather::enable(w, crate::bind::forms::WEATHER)?;
            crate::bind::weathered::enable(w, crate::bind::forms::WEATHER)
        },
    },
    // What lies on a thing of itself; og.weathered writes it.
    Lazy {
        name: crate::bind::weathered::NAME,
        enable: |w, _| {
            crate::bind::weathered::enable(w, og_physics::SurfaceContact::NAME)?;
            crate::bind::physics_ext::enable_env(w, crate::bind::weathered::NAME)
        },
    },
    // The time of year; og.season writes the date it draws and reads.
    Lazy {
        name: crate::bind::season::STATE,
        enable: |w, _| crate::bind::season::enable(w),
    },
    // The lights in the windows: the renderer reads it.
    Lazy {
        name: crate::present::windows::STATE,
        enable: |_, _| Ok(()),
    },
    // A town's people; og.residents leads them and og.residents.look draws
    // them.
    Lazy {
        name: crate::bind::town::RESIDENT,
        enable: |w, _| crate::bind::town::enable(w, crate::bind::town::RESIDENT),
    },
    Lazy {
        name: crate::bind::town::DANGER,
        enable: |w, _| crate::bind::town::enable(w, crate::bind::town::DANGER),
    },
    Lazy {
        name: crate::bind::town::LOOK,
        enable: |w, _| crate::bind::town::enable_look(w),
    },
    // Cars on their lanes; og.traffic drives them.
    Lazy {
        name: crate::bind::traffic::DRIVER,
        enable: |w, _| crate::bind::traffic::enable(w),
    },
    // og.sight: read by the runtime's before-tick hook (bind::sight); no
    // module to grant. Naming any registers the three and the state block.
    Lazy {
        name: crate::bind::sight::RECORDS[0],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: crate::bind::sight::RECORDS[1],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: crate::bind::sight::RECORDS[2],
        enable: |_, _| Ok(()),
    },
    // og.shared: its system once a game names a record or joins (TOGETHER).
    Lazy {
        name: crate::bind::shared::RECORDS[0],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[1],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[2],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[3],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[4],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[5],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[6],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[7],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[8],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[9],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[10],
        enable: crate::bind::shared::enable,
    },
    Lazy {
        name: crate::bind::shared::RECORDS[11],
        enable: crate::bind::shared::enable,
    },
    // og.scene: written and sent by the runtime's before-tick hook
    // (world::scenes) once a game first changes scene; no module to grant.
    Lazy {
        name: crate::world::scenes::RECORDS[0],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: crate::world::scenes::RECORDS[1],
        enable: |_, _| Ok(()),
    }, // og.play: its system and state block once a game names any of its
    // records (TOGETHER), the last one registered enabling it.
    Lazy {
        name: crate::bind::play::RECORDS[0],
        enable: crate::bind::play::enable,
    },
    Lazy {
        name: crate::bind::play::RECORDS[1],
        enable: crate::bind::play::enable,
    },
    Lazy {
        name: crate::bind::play::RECORDS[2],
        enable: crate::bind::play::enable,
    },
    // og.systems.combat's records: its TypeScript systems read and write
    // them, so no Rust module is granted them. Naming one registers all.
    Lazy {
        name: COMBAT[0],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: COMBAT[1],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: COMBAT[2],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: COMBAT[3],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: COMBAT[4],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: COMBAT[5],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: COMBAT[6],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: COMBAT[7],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: COMBAT[8],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: COMBAT[9],
        enable: |_, _| Ok(()),
    },
    // og.systems.interact's records, the same way.
    Lazy {
        name: INTERACT[0],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: INTERACT[1],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: INTERACT[2],
        enable: |_, _| Ok(()),
    },
    // og.residents opens it for a town's people.
    Lazy {
        name: INTERACT[3],
        enable: |w, _| crate::bind::town::enable_door(w),
    },
    Lazy {
        name: INTERACT[4],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: INTERACT[5],
        enable: |_, _| Ok(()),
    },
    // og.systems.climb's records, the same way.
    Lazy {
        name: CLIMB[0],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: CLIMB[1],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: CLIMB[2],
        enable: |_, _| Ok(()),
    },
    // og.systems.reaction's records, the same way.
    Lazy {
        name: REACTION[0],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: REACTION[1],
        enable: |_, _| Ok(()),
    },
    // og.systems.swim's records, the same way.
    Lazy {
        name: SWIM[0],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: SWIM[1],
        enable: |_, _| Ok(()),
    },
    // og.systems.cast's records, the same way.
    Lazy {
        name: CAST[0],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: CAST[1],
        enable: |_, _| Ok(()),
    },
    // og.systems.exhaust's record, which ships in TypeScript
    // (packages/engine/src/systems/exhaust.ts).
    Lazy {
        name: "og.Exhaust",
        enable: |_, _| Ok(()),
    },
    // og.systems.encounter's records, the same way.
    Lazy {
        name: ENCOUNTER[0],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[1],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[2],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[3],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[4],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[5],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[6],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[7],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[8],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[9],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[10],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[11],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[12],
        enable: |_, _| Ok(()),
    },
    Lazy {
        name: ENCOUNTER[13],
        enable: |_, _| Ok(()),
    },
    // og.physics and og.play send the event and count in the resource (TOGETHER).
    Lazy {
        name: og_physics::SurfaceContact::NAME,
        enable: enable_surface_contacts,
    },
    Lazy {
        name: og_physics::SurfaceContacts::NAME,
        enable: enable_surface_contacts,
    },
    // og.contactResponses answers those (NEEDS).
    Lazy {
        name: contact_response::COMPONENT,
        enable: contact_response::enable,
    },
];

/// The records of og.systems.interact (IDL `interact`), which ships in
/// TypeScript (packages/engine/src/systems/interact.ts).
const INTERACT: [&str; 6] = [
    "og.Interactable",
    "og.Interactor",
    "og.Interacted",
    "og.Door",
    "og.Toggle",
    "og.Grab",
];

/// The records of og.systems.climb (IDL `climb`), which ships in
/// TypeScript (packages/engine/src/systems/climb.ts).
const CLIMB: [&str; 3] = ["og.Climber", "og.Climbing", "og.Ladder"];

/// The records of og.systems.reaction (IDL `reaction`), which ships in
/// TypeScript (packages/engine/src/systems/reaction.ts).
const REACTION: [&str; 2] = ["og.Reacting", "og.Reaction"];

/// The records of og.systems.swim (IDL `swim`), which ships in
/// TypeScript (packages/engine/src/systems/swim.ts).
const SWIM: [&str; 2] = ["og.Swimmer", "og.Swimming"];

/// The records of og.systems.cast (IDL `cast`), which ships in
/// TypeScript (packages/engine/src/systems/cast.ts).
const CAST: [&str; 2] = ["og.Cast", "og.CastHit"];

/// The records of og.systems.encounter (IDL `encounter`), which ships in
/// TypeScript (packages/engine/src/systems/encounter.ts).
const ENCOUNTER: [&str; 14] = [
    "og.Encounter",
    "og.EncounterWave",
    "og.EncounterKind",
    "og.EncounterSpawns",
    "og.EncounterPacing",
    "og.EncounterMember",
    "og.EncounterPlayer",
    "og.Goal",
    "og.Respawn",
    "og.RespawnPoint",
    "og.EncounterEnded",
    "og.EncounterWaveStarted",
    "og.GoalChanged",
    "og.Respawned",
];

/// The records of og.systems.combat (IDL `combat`), which ships in
/// TypeScript (packages/engine/src/systems/combat.ts).
const COMBAT: [&str; 10] = [
    "og.Attack",
    "og.AttackMove",
    "og.AttackLink",
    "og.Health",
    "og.Hurt",
    "og.Guard",
    "og.Damaged",
    "og.Died",
    "og.Parried",
    "og.PoiseBroken",
];

/// Lazy records registered together: naming one registers the rest.
pub(crate) const TOGETHER: &[&[&str]] = &[
    &[
        og_physics::SurfaceContact::NAME,
        og_physics::SurfaceContacts::NAME,
    ],
    &["og.TimeGroup", "og.TimeGroups"],
    &[
        "og.NavLinkReached",
        "og.NavLinkCompleted",
        "og.NavLinkAborted",
    ],
    &[crate::world::origin::RESOURCE, crate::world::origin::EVENT],
    &crate::bind::story::RECORDS,
    &crate::present::feel::vcam::RECORDS,
    &crate::bind::weather::RECORDS,
    &crate::bind::sight::RECORDS,
    &crate::bind::destruction::RECORDS,
    &crate::bind::destruction2d::RECORDS,
    &crate::bind::vfx::RECORDS,
    &crate::bind::flow::RECORDS,
    &crate::bind::shared::RECORDS,
    &crate::world::scenes::RECORDS,
    &crate::bind::play::RECORDS,
    &crate::bind::bounds::RECORDS,
    &COMBAT,
    &INTERACT,
    &CLIMB,
    &REACTION,
    &SWIM,
    &CAST,
    &ENCOUNTER,
    &[
        crate::world::stream::cells::CELL,
        crate::world::stream::cells::MEMBER,
        crate::world::stream::cells::EVENT,
    ],
];

/// Lazy records a module's system declares beside its own, registered
/// before its records enable it: og.flow's system writes its decks'
/// og.VideoPlayer.
pub(crate) const NEEDS: &[(&[&str], &[&str])] = &[
    (&crate::bind::flow::RECORDS, &[crate::bind::video::PLAYER]),
    (&["og.Sea", "og.TerrainWater"], &["og.Terrain"]),
    (
        &[crate::bind::town::LOOK],
        &[crate::bind::town::RESIDENT, "og.CrowdAnimation"],
    ),
    (
        &crate::bind::bounds::RECORDS,
        &[crate::bind::bounds::BOUNDS],
    ),
    (
        &[crate::bind::weathered::NAME],
        &[
            og_physics::SurfaceContact::NAME,
            og_physics::SurfaceContacts::NAME,
        ],
    ),
    (
        &[contact_response::COMPONENT],
        &[
            og_physics::SurfaceContact::NAME,
            og_physics::SurfaceContacts::NAME,
            crate::bind::vfx::COMPONENT,
            crate::bind::vfx::EVENT,
            crate::bind::vfx::PART,
            crate::bind::vfx::ENDED,
        ],
    ),
];

fn enable_surface_contacts(world: &mut World, _: Mount<'_>) -> og_core::Result<()> {
    og_physics::enable_surface_contacts(world, og_physics::SYSTEM_NAME)?;
    play::grant_contacts(world)
}

/// Grants og.vfx a record of its effects' contacts.
fn enable_contacts(world: &mut World, name: &str) -> og_core::Result<()> {
    crate::bind::physics_ext::grant_mounted(world, crate::bind::vfx::SYSTEM, name)
}

/// Grants a region of wind, force or stirred water to what reads it and to og.vfx, whose
/// effects make them.
fn enable_field(world: &mut World, name: &str) -> og_core::Result<()> {
    crate::bind::physics_ext::enable_env(world, name)?;
    crate::bind::physics_ext::grant_mounted(world, crate::bind::vfx::SYSTEM, name)
}

/// Registers og.TimeGroup or og.TimeGroups (the resource at its default,
/// every group at 1). The modules that scale an entity's dt read them as
/// an engine service, as they read og.TimeScale; og.vfx, which puts an
/// effect's parts in its group, is granted og.TimeGroup.
fn enable_time_groups(world: &mut World, name: &str) -> og_core::Result<()> {
    if name == og_core::TimeGroups::NAME {
        world.register::<og_core::TimeGroups>()?;
        if !world.has_resource::<og_core::TimeGroups>() {
            world.insert_resource(og_core::TimeGroups::default())?;
        }
    } else {
        world.register::<og_core::TimeGroup>()?;
        if world.systems().contains(&crate::bind::vfx::SYSTEM) {
            world.grant(crate::bind::vfx::SYSTEM, &[og_core::TimeGroup::NAME])?;
        }
    }
    Ok(())
}

/// The state a module keeps of a lazy record, in a block of its own.
pub(crate) struct Attached {
    /// The record it comes with, or any registered together with it.
    pub record: &'static str,
    /// The state block's name.
    pub block: &'static str,
    /// Adds the block to the record's world, which has not got it.
    pub attach: fn(Mount<'_>, &mut World) -> Result<(), String>,
}

/// The state blocks that come with a lazy record: added once its module is
/// granted it, as the record is registered or at assembly, and when it is
/// named again after a restore to before then (`engine::lazy`).
pub(crate) const ATTACH: &[Attached] = &[
    Attached {
        record: "og.River",
        block: water::RIVER_BLOCK,
        attach: water::attach,
    },
    Attached {
        record: "og.TerrainWater",
        block: water::RIVER_BLOCK,
        attach: water::attach,
    },
    Attached {
        record: crate::bind::story::STORY,
        block: crate::bind::story::SYSTEM,
        attach: story::attach,
    },
    Attached {
        record: crate::bind::flow::FLOW,
        block: crate::bind::flow::SYSTEM,
        attach: flow::attach,
    },
    Attached {
        record: crate::world::stream::cells::CELL,
        block: crate::world::stream::cell_store::BLOCK,
        attach: stream::cells::attach,
    },
    Attached {
        record: crate::bind::sight::MAP,
        block: crate::bind::sight::BLOCK,
        attach: sight::attach,
    },
    Attached {
        record: crate::bind::destruction::DESTRUCTIBLE,
        block: crate::bind::destruction::SYSTEM,
        attach: crate::bind::destruction::attach,
    },
    Attached {
        record: crate::bind::destruction2d::TERRAIN,
        block: crate::bind::destruction2d::SYSTEM,
        attach: crate::bind::destruction2d::attach,
    },
    Attached {
        record: crate::bind::particles::EVENT,
        block: crate::bind::particles::SYSTEM,
        attach: crate::bind::particles::attach,
    },
];

/// What a module mounts on a world being assembled with.
pub(crate) struct Assembly<'a> {
    pub mount: Mount<'a>,
    /// og-physics' profile (2D or 3D).
    pub profile: u32,
    pub physics: &'a PhysicsSystem,
    /// Every component and resource the world has registered.
    pub records: &'a [String],
    pub layouts: &'a BTreeMap<String, Layout>,
}

/// A module's mount: its systems and state blocks on a world.
pub(crate) type MountFn = fn(&mut World, &Assembly<'_>) -> Result<(), String>;

/// Mounted after physics' and the UI's front, before the game's systems.
pub(crate) const FRONT: &[MountFn] = &[
    |w, a| terrain::mount(w, a.mount),
    |w, a| platform::mount(w, a.mount),
    |w, a| server::mount(w, a.mount),
    |w, a| stream::mount(w, a.mount),
    |w, a| net::mount(w, a.mount),
    |w, a| story::mount(w, a.mount),
    |w, a| agents::mount_ai(w, a.mount, a.profile, a.physics, a.records),
];

/// Mounted after the game's systems and tweens, before og-anim.
pub(crate) const MIDDLE: &[MountFn] = &[
    // og.flow (moved before og.timeline) -> og.path -> og.timeline -> og.video -> og.audio:
    // timeline sets each deck's VideoPlayer before og.video advances it and
    // assigns its texture in the same tick.
    |w, a| timeline::install(w, a.mount, a.layouts),
    |w, a| video::install(w, a.mount, a.layouts),
    |w, a| crate::bind::weather::install(w, a.layouts),
    |w, a| crate::bind::season::install(w, a.layouts),
    // Where a town's people want to be, before they are walked there.
    |w, a| crate::bind::town::install(w, a.mount),
    // Solve foot anchors and sockets against the agent's final root, not
    // the position it occupied before this tick's navigation step.
    |w, a| agents::mount_nav(w, a.mount, a.profile, a.physics),
    // How they are drawn, before og-anim poses those who are near.
    |w, a| crate::bind::town::install_look(w, a.mount),
    // After the walkers moved, so a car stops for where they are.
    |w, a| crate::bind::traffic::install(w, a.mount, a.physics),
];

/// Mounted after og-anim and game feel's middle, before physics' back.
pub(crate) const BACK: &[MountFn] = &[|_, a| {
    destruction::set_physics(&a.mount.modules.destruction, a.physics);
    Ok(())
}];

/// Run as each tick starts, after a pending restore and the save's own
/// hook, before the debug geometry and interpolation.
pub(crate) const BEFORE_TICK: &[fn(&Engine, &mut World)] = &[
    // The world's zero follows its focus (R12), before anything reads a
    // place: cells, the raycast record, interpolation.
    origin::before_tick,
    // A scene change asked for puts its scene in place, before the cells
    // it places are seen.
    scenes::before_tick,
    // The scenes timelines' scene tracks cut to and from.
    timeline::before_tick,
    // World cells load and unload as the tick starts.
    stream::cells::before_tick,
    // The tiles of a generated world due by this tick are ready.
    tiles::before_tick,
    // The buildings asked for and due by it too.
    buildings::before_tick,
    // The gusts go on with the wind the last tick left.
    crate::bind::wind::before_tick,
    // Weather that would wet, whiten or strike the ground has its state.
    crate::bind::weather::before_tick,
    // What each team sees this tick (og.sight), from where things stand.
    |e, w| sight::before_tick(e, w),
    // Timed attribute modifiers, smart-object claims, and attack tickets (og.play).
    play::before_tick,
    // Episodic memory cleanup & state block attachment (og.mind).
    mind::before_tick,
];

/// A state block its module adds only once a game uses it, so a world that
/// never does keeps its saves and hash: `add` adds it for a restore of a
/// save that holds a block of `name`, and a restore of one that does not
/// removes it ([`World::assembled`]).
pub(crate) struct LazyBlock {
    pub name: &'static str,
    pub add: fn(&Engine, &mut World),
}

/// The lazily added state blocks, by their names in a save.
pub(crate) const LAZY_BLOCKS: &[LazyBlock] = &[
    LazyBlock {
        name: play::SYSTEM,
        add: play::add_block,
    },
    LazyBlock {
        name: mind::BLOCK_NAME,
        add: mind::add_block,
    },
    LazyBlock {
        name: stream::requests::BLOCK,
        add: stream::requests::add_block,
    },
    LazyBlock {
        name: assets::numbers::BLOCK,
        add: assets::numbers::add_block,
    },
    LazyBlock {
        name: tiles::BLOCK,
        add: tiles::add_block,
    },
    LazyBlock {
        name: buildings::BLOCK,
        add: buildings::add_block,
    },
];

/// A module's probe actions and the names it registers them under, which
/// are reserved for the engine whatever the build or the order (a
/// publish build registers fewer of them, never more).
pub(crate) struct Commands {
    pub register: fn(&mut og_probe::Probe, u32),
    pub actions: &'static [&'static str],
}

/// The engine's own probe actions, registered in this order.
pub(crate) const COMMANDS: &[Commands] = &[
    Commands {
        register: agents::register_commands,
        actions: &[
            // author::pulse, author::lanes, og.net, the debug geometry and
            // author::review, which og.ai's registers first.
            "dump_pulse",
            "dump_lanes",
            "lanes",
            "dump_desync",
            "dump_room",
            "debug",
            "view",
            "turntable",
            "dump_physics",
            "dump_audio",
            "dump_memory",
            "dump_ai",
            "dump_nav",
            "locale",
            "cover",
            "dump_story",
            "dump_stream",
            "dump_platform",
            "mip_stream",
            "terrain_stream",
        ],
    },
    Commands {
        register: timeline::register_commands,
        actions: &["timeline"],
    },
    Commands {
        register: flow::register_commands,
        actions: &["dump_flow", "flow"],
    },
    Commands {
        register: modules::docs::register_commands,
        actions: &["ui"],
    },
    Commands {
        register: crate::author::probe::register_render_dump,
        actions: &["dump_render"],
    },
    Commands {
        register: crate::present::probes::register_bake_dump,
        actions: &["bake_probes"],
    },
    Commands {
        register: |_probe, _| {
            #[cfg(not(feature = "publish"))]
            crate::author::determinism::register(_probe);
        },
        actions: &["dump_determinism"],
    },
    Commands {
        register: |_probe, _engine| {
            #[cfg(not(feature = "publish"))]
            crate::author::go::register(_probe, _engine);
        },
        actions: &["go", "play"],
    },
    Commands {
        register: |_probe, _engine| {
            #[cfg(not(feature = "publish"))]
            crate::author::inspector::register(_probe, _engine);
        },
        actions: &["dump_inspector", "inspect"],
    },
];

/// Run once the probe's world is the engine's (at creation): each takes
/// the probe's inbox for its commands.
pub(crate) const COMMIT: &[fn(&Engine, og_probe::Inbox)] = &[agents::commit, timeline::commit];

/// Run once an engine is made, with the host's options.
pub(crate) const CREATED: &[fn(&Engine, &og_api::wire::EngineCreateOptions)] = &[
    // The host's locale (og run --locale, the browser's language).
    |e, options| i18n::request(e, &options.locale),
];

/// GameDesc.start waits while one of these holds, as it waits for the
/// first scene.
pub(crate) const HOLD_START: &[fn(&Engine) -> bool] = &[
    // The locale's font-pack faces, which the web fetches after the boot:
    // an og.load.font of one in start finds it, and
    // the first frame needs them anyway.
    i18n::faces_pending,
];

/// A module's start: see [`BEFORE_START`].
pub(crate) type StartFn = fn(&Engine) -> Result<(), String>;

/// Run before GameDesc.start, after GameDesc.look: a failure is the
/// engine's start failure, in the words returned.
pub(crate) const BEFORE_START: &[StartFn] = &[
    // project.ts's `flow`, which start may read (og.flow.current) or
    // pause behind a title screen. Taken here, so a game without one never
    // calls into the story module (wasm-modules.json).
    |e| {
        let flow = e.state.borrow_mut().boot_flow.take();
        flow.map_or(Ok(()), |dialogue| flow::start_project_flow(e, dialogue))
    },
];

#[cfg(test)]
mod tests {
    /// The engine's core walks the lists above and names no binding: a
    /// module that adds itself by a call in one of these files fails here.
    #[test]
    fn the_core_names_no_module() {
        let bind = include_str!("bind.rs");
        let modules: Vec<&str> = bind
            .lines()
            .filter_map(|l| l.trim().strip_prefix("pub(crate) mod "))
            .filter_map(|l| l.strip_suffix(';'))
            .collect();
        assert!(modules.contains(&"sight"), "bind.rs lists the bindings");
        let core = [
            ("engine/lazy.rs", include_str!("engine/lazy.rs")),
            (
                "engine/module_state.rs",
                include_str!("engine/module_state.rs"),
            ),
            ("engine/creation.rs", include_str!("engine/creation.rs")),
            ("lib.rs", include_str!("lib.rs")),
        ];
        let mut named = Vec::new();
        for (file, text) in core {
            for (n, line) in text.lines().enumerate() {
                for m in &modules {
                    // `super::` is engine.rs's alias of a binding.
                    for path in [format!("bind::{m}"), format!("super::{m}::")] {
                        let at = line.match_indices(&path).any(|(i, _)| {
                            let rest = &line[i + path.len()..];
                            !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                                || path.ends_with("::")
                        });
                        if at {
                            named.push(format!("{file}:{}: {}", n + 1, line.trim()));
                        }
                    }
                }
            }
        }
        assert!(
            named.is_empty(),
            "the core names a module:\n{}",
            named.join("\n")
        );
    }
}
