use super::*;

fn project_fit(eng: &Engine) -> og_render::PlateFit {
    let fit = eng
        .state
        .borrow()
        .project
        .as_ref()
        .and_then(|p| p.flow.as_ref())
        .and_then(|f| f.fit);
    if fit == Some(crate::host::wire::BackgroundFit::Contain) {
        og_render::PlateFit::Contain
    } else {
        og_render::PlateFit::Cover
    }
}

pub(super) fn flow_fit(eng: &Engine, st: &ModuleState, key: u64) -> og_render::PlateFit {
    lock(st)
        .fits
        .get(&key)
        .copied()
        .unwrap_or_else(|| project_fit(eng))
}

/// Rebuilds `Rt::views` from live ECS entities immediately after a world
/// restore or rollback rewind so `og.flow.view` and `og.flow.current` are
/// immediately up to date before the next tick runs.
// A guarded entry into the engine's `story` module (wasm-modules.json).
#[inline(never)]
pub(crate) fn after_restore(eng: &Engine, world: &World) {
    let layout = |name: &str| -> Option<(SchemaId, Layout)> {
        let id = world.id_by_name(name).ok()?;
        let l = eng.state.borrow().layouts.get(name).cloned()?;
        Some((id, l))
    };
    let (Some(fr), Some(dr), Some(tr), Some(pr)) =
        (layout(FLOW), layout(DECK), layout(TIMELINE), layout(PLAYER))
    else {
        lock(&eng.modules.flow).views.clear();
        return;
    };
    let dt = world.time().dt();
    let mut flows = Vec::new();
    for e in world.entities() {
        if let Ok(b) = world.get_bytes(e, fr.0)
            && let Ok(f) = fr.1.read::<record::Flow>(&b)
        {
            flows.push((e, f));
        }
    }
    let st = eng.modules.flow.clone();
    let mut views = BTreeMap::new();
    for (f, flow) in flows {
        let key = f.to_bits();
        let dialogue = crate::bind::story::dialogue_of(eng.id, flow.conversation);
        let prep = dialogue
            .as_ref()
            .and_then(|d| lock(&st).flows.get(d).cloned());
        let node = prep.as_ref().and_then(|p| p.nodes.get(&flow.node));
        let cur_deck = Entity::from_bits(flow.current);
        let time = world
            .get_bytes(cur_deck, tr.0)
            .ok()
            .and_then(|b| tr.1.read::<record::Timeline>(&b).ok())
            .map_or(0.0, |t| t.time);
        // (over_tex, has_over, under_tex, under, alpha)
        let deck_pic = |deck: Entity| -> (u64, bool, u64, bool, bool) {
            let held = world
                .get_bytes(deck, dr.0)
                .ok()
                .and_then(|b| dr.1.read::<record::FlowDeck>(&b).ok());
            let Some(n) = held.and_then(|d| prep.as_ref()?.nodes.get(&d.node)) else {
                return (0, false, 0, false, false);
            };
            if n.first.is_none() {
                return (0, false, 0, n.under, false);
            }
            let tex = world
                .get_bytes(deck, pr.0)
                .ok()
                .and_then(|b| pr.1.read::<record::VideoPlayer>(&b).ok())
                .map_or(0, |p| p.texture);
            if n.under {
                (0, false, tex, true, n.video_alpha)
            } else {
                (tex, true, 0, false, n.video_alpha)
            }
        };
        let (texture, has_picture, under_texture, under, alpha) = deck_pic(cur_deck);
        let (previous_texture, prev_has_picture, prev_under_texture, prev_under, prev_alpha) =
            match previous(&flow) {
                Some(p) => deck_pic(p),
                None => (0, false, 0, false, false),
            };
        let mix = if flow.dissolve_left > 0 && flow.dissolve > 0 {
            1.0 - flow.dissolve_left as f32 / flow.dissolve as f32
        } else {
            1.0
        };
        let inspected_set = lock(&st).saved.inspected.get(&key).cloned();
        let (hotspots, qtes) = match node {
            Some(n) if !flow.ended => {
                let choices = og_story_view(eng.id, flow.conversation)
                    .map(|v| seen(v.choices))
                    .unwrap_or_default();
                offers(n, &flow, &choices, inspected_set.as_ref(), time, dt)
            }
            _ => (Vec::new(), Vec::new()),
        };
        let speed = if flow.speed > 0.0 { flow.speed } else { 1.0 };
        views.insert(
            key,
            Shown {
                conversation: flow.conversation,
                dialogue: dialogue.unwrap_or_default(),
                deck: flow.current,
                previous_deck: flow.previous,
                has_picture,
                prev_has_picture,
                under,
                prev_under,
                under_texture,
                prev_under_texture,
                alpha,
                prev_alpha,
                live_handoff: false,
                node: node.map(|n| n.title.clone()).unwrap_or_default(),
                segment: node.map(|n| n.segment.clone()).unwrap_or_default(),
                texture,
                time,
                open: node.map_or(0.0, |n| n.open),
                lock: node.map_or(0.0, |n| n.lock),
                cut: node.map_or(0.0, |n| n.cut),
                speed,
                video_width: node.map_or(0, |n| n.video_width),
                video_height: node.map_or(0, |n| n.video_height),
                dt,
                window: flow.window,
                pending: flow.pending,
                paused: flow.paused,
                looping: flow.looping,
                chapter: prep
                    .as_ref()
                    .and_then(|p| p.nodes.get(&flow.chapter))
                    .map(|n| n.chapter.clone())
                    .unwrap_or_default(),
                ending: if flow.ended {
                    node.map(|n| n.ending.clone()).unwrap_or_default()
                } else {
                    String::new()
                },
                ended: flow.ended,
                held: flow.held,
                outcomes: node
                    .map(|n| n.outcomes.iter().map(|(_, o)| o.clone()).collect())
                    .unwrap_or_default(),
                hotspots,
                qtes,
                previous: previous_texture,
                mix,
                ahead: match (prep.as_ref(), node) {
                    (Some(p), Some(n)) if !flow.ended => ahead(p, n, time),
                    _ => Vec::new(),
                },
            },
        );
    }
    lock(&st).views = views;
}

/// Populates `rs.scene.frame.plate` (`layer under`) and `rs.scene.frame.plate_over`
/// (`layer over`) from the active `og.Flow` so video footage and dissolves pass
/// through the main render pipeline's Tonemap, PostEffects and Stylise.
// A guarded entry into the engine's `story` module (wasm-modules.json).
#[inline(never)]
pub(crate) fn extract_plates(
    eng: &Engine,
    world: &World,
    rs: &mut crate::present::extract::RenderState,
) {
    let st = eng.modules.flow.clone();
    let (s, fit_override) = {
        let rt = lock(&st);
        if rt.views.is_empty() {
            return;
        }
        let chosen = rt
            .saved
            .declared
            .filter(|k| rt.views.contains_key(k))
            .or_else(|| rt.views.keys().next().copied());
        let Some(k) = chosen else { return };
        let Some(s) = rt.views.get(&k).cloned() else {
            return;
        };
        (s, rt.fits.get(&k).copied())
    };
    let fit = fit_override.unwrap_or_else(|| project_fit(eng));
    let live_tex = |deck_bits: u64| -> u64 {
        if deck_bits == 0 {
            return 0;
        }
        let Ok(id) = world.id_by_name(PLAYER) else {
            return 0;
        };
        let Some(l) = eng.state.borrow().layouts.get(PLAYER).cloned() else {
            return 0;
        };
        world
            .get_bytes(Entity::from_bits(deck_bits), id)
            .ok()
            .and_then(|b| l.read::<record::VideoPlayer>(&b).ok())
            .map_or(0, |p| p.texture)
    };
    let resolve = |h: u64| -> Option<og_render::TextureHandle> {
        if h == 0 {
            return None;
        }
        let idx = crate::world::assets::index_of(h as f64)?;
        rs.textures.get(idx).copied()
    };

    // Over-scene plate (pure interactive film, keyed foreground video, or video <-> live dissolve).
    let mut cur_over = s.texture;
    if cur_over == 0 && s.has_picture {
        cur_over = live_tex(s.deck);
    }
    let mut prev_over = s.previous;
    if prev_over == 0 && s.prev_has_picture && s.previous_deck != 0 {
        prev_over = live_tex(s.previous_deck);
    }
    let mut mix = s.mix;
    let mut over_alpha = (cur_over != 0 && s.alpha) || (prev_over != 0 && s.prev_alpha);
    if s.live_handoff
        && cur_over == 0
        && prev_over != 0
        && crate::bind::timeline::scene_pending(eng.id, s.deck)
    {
        cur_over = prev_over;
        prev_over = 0;
        mix = 1.0;
        over_alpha = s.prev_alpha;
    }
    let over_cur = resolve(cur_over);
    let over_prev = resolve(prev_over);

    // Under-scene plate (supports dual-slot dissolve between `layer under` segments).
    let mut cur_under = s.under_texture;
    if cur_under == 0 && s.under {
        cur_under = live_tex(s.deck);
    }
    let mut prev_under = s.prev_under_texture;
    if prev_under == 0 && s.prev_under && s.previous_deck != 0 {
        prev_under = live_tex(s.previous_deck);
    }
    let under_cur = resolve(cur_under);
    let under_prev = resolve(prev_under);
    if under_cur.is_some() || (under_prev.is_some() && s.mix < 1.0) {
        // When dissolving across layers (`layer over` <-> `layer under`), the over-scene
        // plate already fades with `mix`, so keep the under-scene plate at full strength
        // instead of double-fading it against the background clear colour.
        let under_mix = match (under_cur.is_some(), under_prev.is_some()) {
            (true, false) if over_prev.is_some() => 1.0,
            (false, true) if over_cur.is_some() => 0.0,
            _ => s.mix,
        };
        rs.scene.frame.plate = Some(og_render::FramePlate {
            texture: under_cur,
            previous: under_prev,
            mix: under_mix,
            fit,
            alpha: (under_cur.is_some() && s.alpha) || (under_prev.is_some() && s.prev_alpha),
        });
    }

    if over_cur.is_some() || (over_prev.is_some() && mix < 1.0) {
        rs.scene.frame.plate_over = Some(og_render::FramePlate {
            texture: over_cur,
            previous: over_prev,
            mix,
            fit,
            alpha: over_alpha,
        });
    }

    // Cooked 2D sprites are pre-painted at cook time (`texel_paint`), but flow
    // video footage is uncooked, so restore the look's paint pass whenever a
    // flow plate is on screen.
    if rs.scene.look.stylise.paint.is_none()
        && (rs.scene.frame.plate.is_some_and(|p| p.active())
            || rs.scene.frame.plate_over.is_some_and(|p| p.active()))
    {
        rs.scene.look.stylise.paint = rs.art.saved_paint;
    }
}
