//! The two feet of an idle gait share one turn. Never start the second
//! step until the first is landing, even on a fast reversal.

use super::*;
use og_core::math::{atan2, wrap_angle};

#[derive(Clone, Copy)]
pub(super) enum Turn {
    Watch(f32),
    Hold(f32),
    Step(f32),
    Land(f32),
}

fn standing(w: &Work, sh: &Shared) -> bool {
    let Some(g) = w.graph.filter(|g| g.weight > 0.) else {
        return false;
    };
    let Some(asset) = sh.graphs.get(&g.asset) else {
        return false;
    };
    let Some(base) = w.state.graph.layers.first() else {
        return false;
    };
    let states = &asset.layers[0].states;
    let current = states[base.state as usize].motion;
    states.iter().filter(|s| s.gait).any(|s| {
        let Motion::Blend1D { param, children } = &asset.nodes[s.motion].motion else { return false };
        matches!(children.first(), Some((0., idle)) if current == *idle || (current == s.motion && g.param(*param) == 0.))
    })
}

pub(super) fn plan(
    w: &Work,
    sh: &Shared,
    feet: &[(Entity, FootLock, LockState)],
) -> [Option<Turn>; 2] {
    let [a, b] = feet else { return [None; 2] };
    if !standing(w, sh)
        || feet
            .iter()
            .any(|(_, f, _)| f.always_ground || f.weight <= 0.)
    {
        return [None; 2];
    }
    let forward = w.world_matrix().z_axis;
    let yaw = atan2(forward.x, forward.z);
    let prev = [a.2, b.2];
    let lag = prev.map(|p| p.facing.map_or(0., |h| wrap_angle(yaw - h).abs()));
    let mut out = prev.map(|p| Some(Turn::Watch(p.facing.unwrap_or(yaw))));
    if lag.iter().all(|&a| a < 1e-5) && !prev.iter().any(|p| matches!(p.lock, Lock::Turning(..))) {
        return out;
    }
    for i in 0..2 {
        if let Some(h) = prev[i].facing {
            out[i] = Some(Turn::Hold(h));
        }
    }
    // Shorten the swing as the planted leg approaches its angular limit.
    // The takeoff and landing points still come from the actual shoes.
    let advance = |phase: f32, support: usize| {
        (phase + w.step / 0.14).max(lag[support] / 30_f32.to_radians())
    };
    for i in 0..2 {
        if let Lock::Turning(_, _, phase, _) = prev[i].lock {
            let next = advance(phase, 1 - i);
            if next < 1. {
                out[i] = Some(Turn::Step(next));
                return out;
            }
            out[i] = Some(Turn::Land(yaw));
        }
    }
    let i = usize::from(lag[1] > lag[0]);
    if lag[i] >= 20_f32.to_radians() && matches!(out[1 - i], Some(Turn::Hold(_) | Turn::Land(_))) {
        out[i] = Some(Turn::Step(advance(0., 1 - i).min(0.5)));
    }
    out
}
