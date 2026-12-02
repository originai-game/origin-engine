//! An authored skeleton's checks: a trunk path, or a complete parent-first
//! set of branches, inside the optional bounds.

use super::desc::{MAX_BRANCHES, Plant};

use glam::DVec3;

/// An authored skeleton's topology: each branch's depth (the trunk 0) and
/// the branches that leave it, in order.
pub(super) struct Topology {
    pub depths: Vec<usize>,
    pub children: Vec<Vec<usize>>,
}

/// Whether `v` lies inside the plant's bounds (anywhere without them).
pub(super) fn inside(p: &Plant, v: DVec3) -> bool {
    p.bounds
        .is_none_or(|[lo, hi]| v.cmpge(lo).all() && v.cmple(hi).all())
}

fn distinct(path: &[DVec3]) -> bool {
    path.windows(2).all(|p| p[0].distance_squared(p[1]) > 1e-16)
}

/// Checks `p`'s trunk path, bounds and branches; answers the branches'
/// topology.
pub(super) fn check(p: &Plant) -> Result<Topology, String> {
    if !p.path.is_empty()
        && (p.path.len() < 2
            || p.path.len() > 1025
            || p.path.iter().any(|p| !p.is_finite())
            || !distinct(&p.path))
    {
        return Err("plant path needs 2..1025 finite, distinct consecutive ring centres".into());
    }
    if let Some([min, max]) = p.bounds
        && (!min.is_finite() || !max.is_finite() || min.cmpge(max).any())
    {
        return Err("plant bounds need finite min < max on every axis".into());
    }
    if !p.branches.is_empty() && !p.path.is_empty() {
        return Err("plant branches and trunk path are exclusive".into());
    }
    if p.branches.len() > MAX_BRANCHES as usize {
        return Err(format!(
            "plant accepts at most {MAX_BRANCHES} authored branches"
        ));
    }
    let mut depths = Vec::new();
    let mut children = vec![Vec::new(); p.branches.len()];
    for (i, b) in p.branches.iter().enumerate() {
        if b.path.len() < 2
            || b.path.len() > 1025
            || b.path.len() != b.radii.len()
            || b.path.iter().any(|v| !v.is_finite() || !inside(p, *v))
            || !distinct(&b.path)
            || b.radii.iter().any(|r| !r.is_finite() || *r < 1e-4)
            || !(3..=32).contains(&b.segments)
        {
            return Err(format!(
                "plant branch {i}: needs 2..1025 finite distinct centres inside bounds, a radius >= 0.0001 m per ring, and 3..32 sides"
            ));
        }
        if i == 0 {
            if b.parent != -1 {
                return Err("plant first branch is its sole root (parent -1)".into());
            }
            depths.push(0usize);
            continue;
        }
        let parent = usize::try_from(b.parent)
            .ok()
            .filter(|n| *n < i)
            .ok_or_else(|| format!("plant branch {i}: parent must precede child"))?;
        let attached = p.branches[parent].path.windows(2).any(|s| {
            let d = s[1] - s[0];
            let t = ((b.path[0] - s[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            b.path[0].distance_squared(s[0] + d * t) <= 1e-12
        });
        if !attached {
            return Err(format!(
                "plant branch {i}: first centre must lie on its parent centreline"
            ));
        }
        children[parent].push(i);
        depths.push(depths[parent] + 1);
    }
    Ok(Topology { depths, children })
}
