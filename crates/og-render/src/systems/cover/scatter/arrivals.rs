//! Cover coming into reach, spread over frames ([`Arrivals`]).

use super::tiles::{Field, TILE, TILES, ground, missing, placed, scene};
use super::*;
use crate::{RenderScene, RenderTarget, Renderer};

/// How far apart the scene's two grounds stand (m), past the covers' reach.
const APART: f32 = 3000.0;

/// Two grounds, the camera over the first.
fn two() -> RenderScene {
    let field = Field {
        start: [0, 0],
        cell: 1.0,
    };
    let whole = || ground(0, 0, TILE * TILES, 0, field);
    let mut s = scene(
        vec![(whole(), Vec2::ZERO), (whole(), Vec2::new(APART, 0.0))],
        1.0,
    );
    for t in &mut s.world.terrains {
        t.fade_in = true;
    }
    s
}

/// The camera cut over the second ground, near one corner.
fn cut(s: &mut RenderScene) {
    let by = Vec3::new(APART - 40.0, -40.0, -40.0);
    s.frame.camera.position += by;
    s.frame.camera.target += by;
}

fn frame(renderer: &mut Renderer, s: &RenderScene) {
    renderer.render(s, &RenderTarget::Offscreen).unwrap();
    renderer.wait_idle().unwrap();
}

/// The second ground's chunks held: each cover's, and how far it is.
fn held(renderer: &Renderer, s: &RenderScene) -> HashMap<(u64, (u32, u32)), f32> {
    let r = renderer.world.scatter.get().unwrap();
    let eye = s.frame.camera.position - Vec3::new(APART, 0.0, 0.0);
    r.chunks
        .iter()
        .filter_map(|(k, c)| {
            let i = r
                .shared
                .iter()
                .position(|v| v.as_ref() == Some(&k.scatter))?;
            let d = &s.world.scatters[i];
            let far = Vec2::new(c.center.x - eye.x, c.center.z - eye.z).length();
            (d.terrain == 1).then_some(((d.id, k.chunk), far))
        })
        .collect()
}

fn pending(renderer: &Renderer) -> bool {
    renderer.world.scatter.get().unwrap().placement_pending
}

fn renderer() -> Renderer {
    Renderer::new_blocking(&crate::RenderDesc {
        width: 64,
        height: 64,
        ..Default::default()
    })
    .unwrap()
}

#[test]
#[ignore = "requires GPU; skipped under OG_RENDERER=none"]
fn cover_a_cut_reaches_comes_nearest_first_and_ends_whole() {
    // Loading: every chunk in the frame of the cut.
    let mut loading = two();
    let mut a = renderer();
    placed(&mut a, &loading);
    loading.frame.loading = true;
    cut(&mut loading);
    frame(&mut a, &loading);
    let all = held(&a, &loading);
    assert!(!pending(&a));

    // Playing: over several, also once the chunks of the first ground are
    // gone, which is what a long look away leaves.
    let mut playing = two();
    let mut b = renderer();
    placed(&mut b, &playing);
    b.world
        .scatter
        .get_mut()
        .unwrap()
        .retain_chunks(|_, _| false);
    cut(&mut playing);
    let mut before = HashMap::new();
    let mut frames = Vec::new();
    while before.len() < all.len() {
        frame(&mut b, &playing);
        let now = held(&b, &playing);
        assert!(now.len() > before.len(), "stalled at {}", now.len());
        assert_eq!(now.len() < all.len(), pending(&b));
        let new: Vec<_> = now
            .iter()
            .filter(|(k, _)| !before.contains_key(*k))
            .map(|(k, d)| (k.0, *d))
            .collect();
        frames.push(new);
        before = now;
    }
    assert!(frames.len() > 2, "{} chunks in {}", all.len(), frames.len());
    assert!(before.keys().all(|k| all.contains_key(k)));
    for cover in 0..3 {
        let of = |f: &[(u64, f32)]| -> Vec<f32> {
            f.iter().filter(|v| v.0 == cover).map(|v| v.1).collect()
        };
        let mut reached = 0.0f32;
        for new in &frames {
            let new = of(new);
            let nearest = new.iter().copied().fold(f32::INFINITY, f32::min);
            assert!(
                nearest >= reached,
                "cover {cover}: {nearest} after {reached}"
            );
            reached = new.iter().copied().fold(reached, f32::max);
        }
    }
    let (x, y) = (placed(&mut a, &loading), placed(&mut b, &playing));
    let in_second = |v: Vec<(u64, Vec3)>| -> Vec<(u64, Vec3)> {
        v.into_iter().filter(|c| c.1.x > APART * 0.5).collect()
    };
    let (x, y) = (in_second(x), in_second(y));
    assert!(x.len() > 1000 && x.len() == y.len());
    assert!(missing(&x, &y).is_empty() && missing(&y, &x).is_empty());
}
