//! og.ReflectionProbe into the frame (`og_render::ReflectionProbe`),
//! the baked captures `og bake probes` wrote into
//! the cook cache, and the `bake_probes` dump that command reads the
//! captures back with.
//!
//! A probe's box is the og.Volume on its entity, as the world's axes bound
//! it (`og_env::volume::Volume::bounds`); a probe without one reaches
//! everywhere ([`EVERYWHERE`]). An irradiance region's box is its
//! og.Volume's the same way, and without one it has none.
//!
//! A probe's bake is keyed by what it would capture: its position (to the
//! millimetre), box and face size, and its room's content
//! (`og_render::ProbeContent`: the meshes, materials, textures, terrain,
//! scatter and lights in its box, by value) (`probes/<16 hex digits>`, an
//! `og.EnvironmentMap` output of the manifest). A baked probe whose key is
//! in the bundle samples that map; one whose key is not (never baked,
//! moved, or its room changed since) captures once the room has faded in and
//! refreshes after two stops of live sky change, or once the irradiance
//! field lights a room it did not reach. A realtime probe captures
//! every `intervalTicks` ticks.

use crate::engine::Engine;
use crate::host::wire::{ReflectionProbeMode, RegionUpdate, record};
use crate::present::extract::{Hierarchy, RenderState};
use og_core::IdMap;
use og_core::hash::StableHasher;
use og_ecs::World;
use og_render::{MAX_REFLECTION_PROBES, ProbeMode, ReflectionProbe};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Native cache convention shared with the window's pipeline cache.
pub fn probe_cache_dir() -> Option<PathBuf> {
    match std::env::var("OG_PROBE_CACHE") {
        Ok(v) if v == "off" => None,
        Ok(v) if !v.is_empty() => Some(v.into()),
        _ => std::env::var_os(if cfg!(windows) {
            "LOCALAPPDATA"
        } else {
            "HOME"
        })
        .map(|h| PathBuf::from(h).join(".cache/origin-engine/probes")),
    }
}

/// The box of a probe without an og.Volume (m a side): everywhere a game
/// draws, its reflections as good as at infinity.
const EVERYWHERE: f32 = 1e6;

/// Where `e` puts a region and the og.Volume on it, if any.
fn region(
    world: &World,
    volume: Option<&crate::host::codec::Layout>,
    h: &mut Hierarchy,
    e: u64,
) -> (og_env::volume::Placement, Option<og_env::volume::Volume>) {
    let (scale, quaternion, position) = h.world_of(e).to_scale_rotation_translation();
    (
        og_env::volume::Placement {
            position,
            quaternion,
            scale,
        },
        crate::world::region::volume_of(world, volume, og_ecs::Entity::from_bits(e)),
    )
}

/// The baked captures tried, by key: the map once loaded (`None`: not in
/// the bundle, or not loadable).
#[derive(Default)]
pub(crate) struct ProbeBakes {
    pub pending: bool,
    directory: Option<PathBuf>,
    previous: IdMap<u64, og_render::CaptureView>,
    views: IdMap<u64, (og_render::CaptureView, u32, String)>,
    #[cfg(not(feature = "publish"))]
    pub at_done: Option<(u64, u64)>,
    incident: BTreeMap<String, Option<f32>>,
    /// The rooms first shown while loading that the disk cache lacks, with
    /// their keys: each is written once its capture is one to keep, which may
    /// be long after the loading screen went.
    owed: BTreeMap<u64, String>,
    reading: Vec<Reading>,
    writing: Vec<std::thread::JoinHandle<std::io::Result<()>>>,
    pub tried: BTreeMap<String, Option<og_render::EnvironmentMapHandle>>,
    /// The rooms' content hashes, kept across frames.
    pub content: og_render::ProbeContent,
    /// The last frame's baked probes, by entity: their key and room.
    pub rooms: IdMap<u64, (String, og_render::ProbeRoom)>,
}

/// A room's capture on its way to the disk cache.
struct Reading {
    key: String,
    sky: Option<f32>,
    /// Whether the irradiance field lights rooms on this renderer.
    field: bool,
    read: og_render::ProbeRead,
}

/// The asset id of `p`'s bake, whose room hashes to `room`: by its place in
/// the world, wherever `scene` is drawn from.
pub(crate) fn key(scene: &og_render::RenderScene, p: &ReflectionProbe, room: u64) -> String {
    let mut h = StableHasher::new();
    let mut at = p.position;
    // (At the world's zero, the bits as they are: -0 stays -0.)
    if scene.frame.origin != glam::Vec3::ZERO {
        at += scene.frame.origin;
    }
    for v in at.to_array().into_iter().chain(p.size.to_array()) {
        h.write_u64((v * 1000.0).round() as i64 as u64);
    }
    if p.rotation != glam::Quat::IDENTITY {
        for v in p.rotation.to_array() {
            h.write_u64((v * 1000.0).round() as i64 as u64);
        }
    }
    h.write_u64(p.face_size() as u64);
    h.write_u64(room);
    format!("probes/{:016x}", h.finish())
}

/// og.ReflectionProbe rows into `rs.scene.reflection_probes`: the visible
/// ones nearest the camera first (at most [`MAX_REFLECTION_PROBES`]), each
/// with the box and fade of the og.Volume on its entity and each baked one
/// with its loaded bake.
pub(crate) fn extract(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    rs.scene.lighting.reflection_probes.clear();
    let Some(layout) = rs.draw.probe.clone() else {
        return;
    };
    let volume = rs.draw.volume.clone();
    let mut probes: Vec<ReflectionProbe> = Vec::new();
    for (e, v) in
        crate::present::extract::read_rows::<record::ReflectionProbe>(world, Some(&layout))
    {
        if !v.visible {
            continue;
        }
        let (at, shape) = region(world, volume.as_ref(), h, e);
        let mut p = ReflectionProbe::new(e, at.position, glam::Vec3::splat(EVERYWHERE));
        if let Some(s) = shape {
            // A sphere's box has no turn of its own.
            if s.radius > 0.0 {
                p.size = s.half_extent(&at) * 2.0;
            } else {
                p.size = s.size.abs() * at.scale.abs();
                p.rotation = at.quaternion.normalize();
            }
            p.fade = s.fade.max(0.0);
        }
        p.resolution = v.resolution;
        p.mode = match v.mode {
            ReflectionProbeMode::Baked => ProbeMode::Baked,
            ReflectionProbeMode::Realtime => ProbeMode::Realtime,
        };
        p.interval = v.interval_ticks.max(1);
        p.intensity = v.intensity.max(0.0);
        probes.push(p);
    }
    let eye = rs.scene.frame.camera.position;
    og_core::sort::sort_by(&mut probes, |a, b| {
        a.position
            .distance_squared(eye)
            .total_cmp(&b.position.distance_squared(eye))
            .then(a.id.cmp(&b.id))
    });
    probes.truncate(MAX_REFLECTION_PROBES);
    rs.probe_bakes.content.live_daylight = rs.probe_bakes.directory.is_some()
        && rs.scene.sky_captured()
        && crate::present::extract::read_resource::<record::DayNight>(
            world,
            rs.draw.atmo.day_night(),
        )
        .is_some_and(|d| d.enabled && d.speed != 0.0);
    rs.scene.lighting.reflection_probes = probes;
}

/// og.IrradianceRegion rows that update live, each with the og.Volume of
/// its entity (its box; none: no box, so nothing), into
/// `rs.scene.lighting.live_regions`, the probe GI's regions: the nearest
/// the camera first, at most [`og_render::IRRADIANCE_REGIONS`]. A baked
/// region's probes come with its scene's bake (`present::baked`).
pub(crate) fn extract_irradiance_regions(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    rs.scene.lighting.live_regions.clear();
    let Some(layout) = rs.draw.irradiance_region.clone() else {
        return;
    };
    let rows = crate::present::extract::read_rows::<record::IrradianceRegion>(world, Some(&layout));
    let shape_layout = rs.draw.volume.clone();
    let mut regions = Vec::new();
    for (e, r) in rows {
        if r.update != RegionUpdate::Live {
            continue;
        }
        let (at, Some(shape)) = region(world, shape_layout.as_ref(), h, e) else {
            #[cfg(not(feature = "publish"))]
            rs.notes.push(format!(
                "og.IrradianceRegion on {} has no og.Volume, so it has no box and lights nothing; add og.Volume to the entity (its size times og.Transform.scale is the region)",
                og_ecs::Entity::from_bits(e),
            ));
            continue;
        };
        let (min, max) = shape.bounds(&at);
        regions.push((
            e,
            og_render::IrradianceRegion {
                min,
                max,
                spacing: r.spacing.max(0.1),
                intensity: r.intensity.max(0.0),
            },
        ));
    }
    let eye = rs.scene.frame.camera.position;
    let distance = |v: &og_render::IrradianceRegion| eye.clamp(v.min, v.max).distance_squared(eye);
    og_core::sort::sort_by(&mut regions, |(a, va), (b, vb)| {
        distance(va).total_cmp(&distance(vb)).then(a.cmp(b))
    });
    regions.truncate(og_render::IRRADIANCE_REGIONS);
    rs.scene.lighting.live_regions = regions.into_iter().map(|(_, v)| v).collect();
}

/// After extraction (the room complete): each baked probe's key, from its
/// room's content, and its bake, loaded from the bundle the first time the
/// key is seen (the probe samples it from this frame on; none: it draws its
/// own capture).
pub(crate) fn load_bakes(eng: &Engine, rs: &mut RenderState) {
    let wanted = apply_bakes(rs);
    load(eng, rs, wanted);
    let state = &mut rs.probe_bakes;
    if !state.pending || !rs.interp.display {
        return;
    }
    let Some(renderer) = rs.backend.as_ref().and_then(|b| b.room_renderer()) else {
        return;
    };
    let layers = rs.backend.as_ref().and_then(|b| b.info()).map_or(0, |i| {
        i.reflection_probes
            .min(rs.scene.frame.quality.reflection_layers)
    }) as usize;
    let due = state.loading_rooms(&rs.scene, layers, |p| renderer.room_ready(p, &rs.scene));
    if due.is_empty() {
        return;
    }
    // The atlas can hold fewer rooms than extraction sees. Fill it with
    // the remaining misses while covered, then restore camera order.
    rs.scene
        .lighting
        .reflection_probes
        .sort_by_key(|p| !due.contains(&p.id));
    if state.directory.is_some() {
        let views = &state.views;
        (state.owed).extend(due.into_iter().map(|id| (id, views[&id].2.clone())));
    }
}

/// Each baked probe's key and the bake already tried under it (a capture
/// between frames uses these without loading); answers the probes whose
/// keys were never tried, with their keys.
pub(crate) fn apply_bakes(rs: &mut RenderState) -> Vec<(usize, String)> {
    rs.probe_bakes.rooms.clear();
    let mut wanted = Vec::new();
    // A model can still be hidden or dithered even on a recorded frame.
    // Caching that view would leave the sky reflected through solid walls.
    let revealing = rs.decoded.preparing() || rs.reveal.active(rs.reveal.now());
    for i in 0..rs.scene.lighting.reflection_probes.len() {
        let p = rs.scene.lighting.reflection_probes[i];
        if p.mode != ProbeMode::Baked {
            continue;
        }
        rs.scene.lighting.reflection_probes[i].defer_capture = revealing;
        // Like an atlas slot, a loading-screen capture belongs to its view.
        // Hash the settled room once per view, not every tick of the clock.
        let view = p.capture_view(&rs.scene);
        if revealing && rs.probe_bakes.pending {
            continue;
        }
        let k = if let Some((old, size, k)) = rs.probe_bakes.views.get(&p.id)
            && *old == view
            && *size == p.face_size()
        {
            k.clone()
        } else {
            let room = rs.probe_bakes.content.room(&rs.scene, &p);
            let k = key(&rs.scene, &p, room.hash);
            if rs.probe_bakes.pending && rs.interp.display {
                rs.probe_bakes
                    .views
                    .insert(p.id, (view, p.face_size(), k.clone()));
            }
            rs.probe_bakes.rooms.insert(p.id, (k.clone(), room));
            k
        };
        match rs.probe_bakes.tried.get(&k) {
            Some(&h) => {
                if !rs
                    .probe_bakes
                    .incident
                    .get(&k)
                    .is_some_and(|&old| p.stale(old, ReflectionProbe::sky_light(&rs.scene)))
                {
                    rs.scene.lighting.reflection_probes[i].baked = h;
                }
            }
            None => wanted.push((i, k)),
        }
    }
    wanted
}

fn load(eng: &Engine, rs: &mut RenderState, wanted: Vec<(usize, String)>) {
    for (i, k) in wanted {
        let size = rs.scene.lighting.reflection_probes[i].face_size();
        let map = {
            let assets = eng.assets.borrow();
            assets
                .blob(&k)
                .ok()
                .and_then(|(bytes, bundle)| bundle.environment(&k, bytes.bytes()).ok())
        };
        let map = map.or_else(|| {
            if !rs.probe_bakes.pending {
                return None;
            }
            let dir = rs.probe_bakes.directory.as_ref()?;
            let renderer = rs.backend.as_ref()?.room_renderer()?;
            let (old, map) = read_map(&dir.join(&k), size, renderer.traces_field(&rs.scene))?;
            if rs.scene.lighting.reflection_probes[i]
                .stale(old, ReflectionProbe::sky_light(&rs.scene))
            {
                return None;
            }
            rs.probe_bakes.incident.insert(k.clone(), old);
            Some(map)
        });
        let handle = map
            .filter(|m| m.size == size)
            .map(|m| rs.scene.add_environment_map(m));
        rs.probe_bakes.tried.insert(k, handle);
        rs.scene.lighting.reflection_probes[i].baked = handle;
    }
}

impl ProbeBakes {
    fn loading_rooms(
        &mut self,
        scene: &og_render::RenderScene,
        layers: usize,
        ready: impl Fn(&ReflectionProbe) -> bool,
    ) -> Vec<u64> {
        let probes = &scene.lighting.reflection_probes;
        // Track every displayed view, even rooms beyond this frame's atlas budget.
        // A moving room can never reuse the last frame's capture. A new room
        // still owes its first capture until we actually observe movement.
        let previous = std::mem::take(&mut self.previous);
        let mut due = Vec::new();
        self.pending = false;
        for p in probes {
            if p.mode != ProbeMode::Baked || p.size.min_element() <= 0.0 {
                continue;
            }
            let view = p.capture_view(scene);
            self.previous.insert(p.id, view);
            if previous.get(&p.id).is_some_and(|old| *old != view) || p.baked.is_some() {
                continue;
            }
            if p.defer_capture {
                self.pending = true;
            } else if due.len() < layers && !ready(p) {
                due.push(p.id);
                self.pending = true;
            }
        }
        due
    }

    pub(crate) fn begin(&mut self, directory: Option<PathBuf>) {
        // The authoring command needs the live slots and room hashes at its chosen tick.
        if std::env::var_os("OG_BAKE_PROBES").is_some() {
            return;
        }
        if let Some(dir) = &directory {
            trim_cache(dir);
        }
        self.pending = true;
        self.directory = directory;
    }

    /// After a frame: the owed rooms whose capture is now one to keep go to
    /// the disk cache, without the frame waiting for the GPU or the disk.
    pub(crate) fn captured(
        &mut self,
        backend: &dyn crate::RenderBackend,
        scene: &og_render::RenderScene,
        notes: &mut Vec<String>,
    ) {
        for done in self.writing.extract_if(.., |w| w.is_finished()) {
            if let Ok(Err(e)) = done.join() {
                notes.push(format!("reflection probe cache: {e}"));
            }
        }
        if self.owed.is_empty() && self.reading.is_empty() {
            return;
        }
        let (Some(dir), Some(renderer)) = (&self.directory, backend.room_renderer()) else {
            return;
        };
        let writing = &mut self.writing;
        self.reading.retain(|r| {
            let levels = match r.read.finish() {
                None => return true,
                Some(Ok((_, levels))) => levels,
                Some(Err(e)) => {
                    notes.push(e);
                    return false;
                }
            };
            let (dir, path, sky, field) = (dir.clone(), dir.join(&r.key), r.sky, r.field);
            writing.push(std::thread::spawn(move || {
                let texels: Vec<u32> = (levels.iter())
                    .flat_map(|level| level.as_chunks::<3>().0)
                    .map(|&p| og_render::rgb9e5(p))
                    .collect();
                write_map(&path, sky, field, &texels)?;
                trim_cache(&dir);
                Ok(())
            }));
            false
        });
        let (content, reading) = (&mut self.content, &mut self.reading);
        self.owed.retain(|&id, k| {
            let probes = &scene.lighting.reflection_probes;
            let Some(p) = probes.iter().find(|p| p.id == id) else {
                return true;
            };
            if p.baked.is_some() {
                return false;
            }
            if !renderer.room_keeps(p, scene) {
                return true;
            }
            // Played in since it was keyed, the room may hold what the next
            // start's does not: its image is of this run alone.
            if key(scene, p, content.room(scene, p).hash) == *k
                && let Some(read) = renderer.start_probe_read(id)
            {
                reading.push(Reading {
                    key: k.clone(),
                    sky: ReflectionProbe::sky_light(scene),
                    field: renderer.traces_field(scene),
                    read,
                });
            }
            false
        });
    }
}

const CACHE_BYTES: u64 = 256 * 1024 * 1024;

fn trim_cache(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir.join("probes")) else {
        return;
    };
    let mut files = Vec::new();
    let mut bytes = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.len() != 16 || !name.as_encoded_bytes().iter().all(u8::is_ascii_hexdigit) {
            continue;
        }
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
            && let Ok(time) = meta.modified()
        {
            bytes += meta.len();
            files.push((time, entry.path(), meta.len()));
        }
    }
    if bytes <= CACHE_BYTES {
        return;
    }
    files.sort_unstable();
    for (_, path, len) in files {
        if std::fs::remove_file(path).is_ok() {
            bytes -= len;
            if bytes <= CACHE_BYTES {
                break;
            }
        }
    }
}

// A reflection layer samples the filtered RGB9E5 cube only, never its SH
// or a background. These maps are private to the reflection atlas.
fn reflection_map(size: u32, texels: Vec<u32>) -> og_render::EnvironmentMapData {
    og_render::EnvironmentMapData {
        size,
        texels,
        irradiance: Default::default(),
        sun: Default::default(),
        background_size: 0,
        background: Vec::new(),
    }
}

/// The checksum of a cached capture: of one drawn in its room's own light, by
/// the irradiance `field` or on a renderer without. Under the other a file
/// fails it and its room is drawn again, as one from before captures waited
/// for that light does.
fn check(data: &[u8], field: bool) -> u64 {
    og_core::hash::hash_bytes(data) ^ if field { 1 } else { 2 }
}

fn write_map(path: &Path, light: Option<f32>, field: bool, texels: &[u32]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().expect("probe directory"))?;
    let mut bytes = Vec::with_capacity(12 + 4 * texels.len());
    bytes.extend(light.unwrap_or_default().to_le_bytes());
    for texel in texels {
        bytes.extend(texel.to_le_bytes());
    }
    bytes.extend(check(&bytes, field).to_le_bytes());
    let temp = path.with_extension(std::process::id().to_string());
    std::fs::write(&temp, bytes)?;
    std::fs::rename(temp, path)
}

fn read_map(
    path: &Path,
    size: u32,
    field: bool,
) -> Option<(Option<f32>, og_render::EnvironmentMapData)> {
    let bytes = std::fs::read(path).ok()?;
    let n = og_render::EnvironmentMapData::texel_count(size);
    if bytes.len() != 12 + n * 4 {
        return None;
    }
    let (data, sum) = bytes.split_at(4 + n * 4);
    if check(data, field).to_le_bytes() != sum {
        return None;
    }
    let light = f32::from_le_bytes(data[..4].try_into().ok()?);
    let texels = data[4..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&b| u32::from_le_bytes(b))
        .collect();
    Some(((light > 0.0).then_some(light), reflection_map(size, texels)))
}

#[test]
fn moving_rooms_do_not_hold_the_loading_screen() {
    use glam::Vec3;
    let mut scene = og_render::RenderScene::new();
    let mut state = ProbeBakes::default();
    let room = |id| ReflectionProbe::new(id, Vec3::ZERO, Vec3::ONE);
    scene.lighting.reflection_probes = vec![room(1), room(2)];
    assert_eq!(state.loading_rooms(&scene, 1, |_| false), [1]);
    assert!(state.pending);
    scene.lighting.reflection_probes[0].position.x += 1.0;
    assert_eq!(state.loading_rooms(&scene, 1, |_| false), [2]);
    scene.frame.camera.far += 1.0;
    assert!(state.loading_rooms(&scene, 1, |_| false).is_empty());
    assert!(!state.pending);
}

#[test]
fn room_cache_evicts_oldest_only_over_budget() {
    use std::fs::File;
    use std::time::SystemTime;
    let dir = std::env::temp_dir().join(format!("og-rooms-{}", std::process::id()));
    let probes = dir.join("probes");
    std::fs::create_dir_all(&probes).unwrap();
    let old = probes.join("ffffffffffffffff");
    let new = probes.join("0000000000000000");
    let other = probes.join("keep");
    File::create(&other).unwrap().set_len(1).unwrap();
    let file = File::create(&old).unwrap();
    file.set_len(1).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    let latest = File::create(&new).unwrap();
    latest.set_len(CACHE_BYTES - 1).unwrap();
    trim_cache(&dir);
    assert!(old.exists());
    latest.set_len(CACHE_BYTES).unwrap();
    trim_cache(&dir);
    assert!(!old.exists() && new.exists() && other.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cached_room_preserves_light_and_rejects_bad_faces() {
    let path = std::env::temp_dir().join(format!("og-room-{}", std::process::id()));
    let pixels: Vec<_> = (0..og_render::EnvironmentMapData::texel_count(4) as u32).collect();
    write_map(&path, Some(0.125), true, &pixels).unwrap();
    let (light, map) = read_map(&path, 4, true).unwrap();
    assert_eq!(light, Some(0.125));
    assert_eq!(map.texels, pixels);
    assert!(read_map(&path, 8, true).is_none());
    // Drawn in the field's light: not what a renderer without it shows.
    assert!(read_map(&path, 4, false).is_none());
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[12] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    assert!(read_map(&path, 4, true).is_none());
    std::fs::remove_file(path).unwrap();
}

/// The model assets whose meshes or materials a room draws (sorted), and
/// whether some of its meshes are not a model's (built by the game's code).
fn room_assets(
    rs: &RenderState,
    assets: &crate::world::assets::Assets,
    room: &og_render::ProbeRoom,
) -> (Vec<String>, bool) {
    let mut found = std::collections::BTreeSet::new();
    let mut covered = std::collections::BTreeSet::new();
    for (&model, parts) in &rs.models {
        let lods = rs.model_lods.get(&model);
        let meshes = parts.iter().map(|p| p.0).chain(
            lods.into_iter()
                .flat_map(|l| l.parts.iter().flatten().map(|x| x.0)),
        );
        let mut drawn = false;
        for m in meshes {
            if room.meshes.contains(&m) {
                covered.insert(m.index());
                drawn = true;
            }
        }
        drawn |= parts.iter().any(|p| room.materials.contains(&p.1));
        if drawn && let Some(e) = assets.entries.get((model & 0xffff_ffff) as usize) {
            found.insert(e.path.clone());
        }
    }
    let built = room.meshes.iter().any(|m| !covered.contains(&m.index()));
    (found.into_iter().collect(), built)
}

/// The `bake_probes` dump: every probe of the last frame whose capture the
/// renderer drew, read back (native hosts), with its key and face size —
/// what `og bake probes` writes into the cook cache.
pub(crate) fn register_bake_dump(probe: &mut og_probe::Probe, engine: u32) {
    let _ = probe.register_dump(
        "bake_probes",
        og_probe::CommandDesc {
            usage: "bake_probes[:path]".into(),
            doc: "the captures of the frame's og.ReflectionProbe components read back (native hosts): per probe its bake key, face size and prefiltered levels, for `og bake probes`".into(),
        },
        0,
        move |_world, _args| {
            let eng = crate::engine::engine(engine)?;
            let rs = eng.render.borrow();
            let backend = rs
                .backend
                .as_ref()
                .ok_or("no renderer: bake_probes reads the probes' captures back")?;
            let mut out = Vec::new();
            let assets = eng.assets.borrow();
            for p in &rs.scene.lighting.reflection_probes {
                let Some((k, room)) = rs.probe_bakes.rooms.get(&p.id) else {
                    continue;
                };
                let Some(read) = backend.read_reflection_probe(p.id) else {
                    continue;
                };
                let (size, levels) = read?;
                let (models, built) = room_assets(&rs, &assets, room);
                out.push(json!({
                    "key": k,
                    "entity": p.id,
                    "size": size,
                    "position": p.position.to_array(),
                    "box": p.size.to_array(),
                    "room": format!("{:016x}", room.hash),
                    // The model assets drawn in the room, and whether the
                    // game's code built some of it (og doctor's staleness).
                    "assets": models,
                    "built": built,
                    "levels": levels,
                }));
            }
            Ok(json!({ "kind": "probes", "probes": out }))
        },
    );
}
