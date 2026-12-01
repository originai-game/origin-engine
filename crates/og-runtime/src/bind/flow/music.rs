use super::*;

/// Starts, crossfades, or stops a flow's persistent cross-segment BGM.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_music_cmd(
    ctx: &mut SystemContext<'_>,
    eng: &Engine,
    st: &ModuleState,
    r: &Recs,
    flow_key: u64,
    desc: &FlowMusicDesc,
    paused: bool,
    dt: f32,
) -> og_core::Result<()> {
    let mut m = lock(st)
        .saved
        .music
        .get(&flow_key)
        .cloned()
        .unwrap_or_default();
    let fade_ticks = if desc.fade > 0.0 && dt > 0.0 {
        (desc.fade / dt).ceil() as u32
    } else {
        0
    };
    let target_vol = desc.volume.clamp(0.0, 2.0);
    let target_duck = desc.duck.clamp(0.0, 1.0);
    // Same track already playing: just update volume/duck targets.
    if !desc.sound.is_empty() && desc.sound == m.sound && m.entity != 0 {
        let e = Entity::from_bits(m.entity);
        if ctx.is_alive(e) {
            m.volume = target_vol;
            m.duck = target_duck;
            lock(st).saved.music.insert(flow_key, m);
            return Ok(());
        }
    }
    // Retire any previous fading-out entity.
    if m.prev_entity != 0 {
        let pe = Entity::from_bits(m.prev_entity);
        if ctx.is_alive(pe) {
            ctx.despawn(pe)?;
        }
        m.prev_entity = 0;
    }
    if desc.sound.is_empty() {
        // Stop BGM (with optional fade-out).
        if m.entity != 0 {
            if fade_ticks == 0 {
                let e = Entity::from_bits(m.entity);
                if ctx.is_alive(e) {
                    ctx.despawn(e)?;
                }
                m.entity = 0;
            } else {
                m.prev_entity = m.entity;
                m.entity = 0;
            }
        }
        m.sound.clear();
        m.fade_ticks = fade_ticks;
        m.fade_left = fade_ticks;
        lock(st).saved.music.insert(flow_key, m);
        return Ok(());
    }
    // Load new BGM sound handle.
    let sound_handle = match crate::world::assets::load_sound(eng, &desc.sound) {
        Ok(i) => eng.assets.borrow().sound_handles[i],
        Err(e) => {
            warn(
                eng,
                st,
                format!("flow {flow_key}: music '{}' did not load: {e}", desc.sound),
            );
            return Ok(());
        }
    };
    if m.entity != 0 {
        if fade_ticks == 0 {
            let e = Entity::from_bits(m.entity);
            if ctx.is_alive(e) {
                ctx.despawn(e)?;
            }
        } else {
            m.prev_entity = m.entity;
        }
    }
    let init_vol = if fade_ticks > 0 {
        0.0
    } else {
        target_vol * m.current_duck
    };
    let v = json!({
        "sound": sound_handle as f64,
        "bus": "music",
        "volume": init_vol,
        "loop": true,
        "playing": !paused,
    });
    let bytes = r.audio.1.encode(None, Some(&v)).map_err(bad)?;
    let e = ctx.spawn_bytes(vec![(r.audio.0, bytes)])?;
    m.sound = desc.sound.clone();
    m.entity = e.to_bits();
    m.volume = target_vol;
    m.duck = target_duck;
    m.fade_ticks = fade_ticks;
    m.fade_left = fade_ticks;
    lock(st).saved.music.insert(flow_key, m);
    Ok(())
}

/// Steps persistent cross-segment BGM crossfade and automatic voice ducking.
pub(super) fn step_music(
    ctx: &mut SystemContext<'_>,
    st: &ModuleState,
    r: &Recs,
    flow_key: u64,
    speaking: bool,
    paused: bool,
    dt: f32,
) -> og_core::Result<()> {
    let Some(mut m) = lock(st).saved.music.get(&flow_key).cloned() else {
        return Ok(());
    };
    if m.entity == 0 && m.prev_entity == 0 {
        return Ok(());
    }
    if !paused {
        if m.fade_left > 0 {
            m.fade_left -= 1;
        }
        let target_duck = if speaking { m.duck } else { 1.0 };
        let rate = if speaking { 4.0 } else { 2.0 };
        let step = (rate * dt).min(1.0);
        if m.current_duck < target_duck {
            m.current_duck = (m.current_duck + step).min(target_duck);
        } else {
            m.current_duck = (m.current_duck - step).max(target_duck);
        }
    }
    let fade_mix = if m.fade_ticks > 0 && m.fade_left > 0 {
        1.0 - m.fade_left as f32 / m.fade_ticks as f32
    } else {
        1.0
    };
    if m.entity != 0 {
        let e = Entity::from_bits(m.entity);
        if !ctx.is_alive(e) {
            m.entity = 0;
        } else if ctx.get_bytes(e, r.audio.0).is_ok() {
            // Entities spawned via `ctx.spawn_bytes` on this tick flush after
            // the system returns (their initial volume/playing are already set).
            let vol = m.volume * fade_mix * m.current_duck;
            patch(
                ctx,
                &r.audio,
                e,
                json!({ "volume": vol, "playing": !paused }),
            )?;
        }
    }
    if m.prev_entity != 0 {
        let pe = Entity::from_bits(m.prev_entity);
        if m.fade_left == 0 || !ctx.is_alive(pe) {
            if ctx.is_alive(pe) {
                ctx.despawn(pe)?;
            }
            m.prev_entity = 0;
        } else if ctx.get_bytes(pe, r.audio.0).is_ok() {
            let prev_vol = m.volume * (1.0 - fade_mix) * m.current_duck;
            patch(
                ctx,
                &r.audio,
                pe,
                json!({ "volume": prev_vol, "playing": !paused }),
            )?;
        }
    }
    lock(st).saved.music.insert(flow_key, m);
    Ok(())
}

pub(super) fn despawn_music(
    ctx: &mut SystemContext<'_>,
    st: &ModuleState,
    flow_key: u64,
) -> og_core::Result<()> {
    if let Some(m) = lock(st).saved.music.remove(&flow_key) {
        for bits in [m.entity, m.prev_entity] {
            if bits != 0 {
                let e = Entity::from_bits(bits);
                if ctx.is_alive(e) {
                    ctx.despawn(e)?;
                }
            }
        }
    }
    Ok(())
}
