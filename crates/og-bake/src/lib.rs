//! Origin Engine light baking (docs/design.md §2.6, `og bake lightmaps`).
//!
//! Pure CPU and native: lightmap UVs from xatlas ([`atlas`]), a BVH
//! ([`bvh`]), a progressive diffuse path tracer ([`trace`]) that fills
//! lightmap pages ([`lightmap`]) and spherical-harmonic probe grids
//! (an irradiance region's, [`volume`]), and the transfer of a detailed surface's look into a
//! simpler mesh's pages ([`transfer`], og-cook's HLOD proxies). The crate knows nothing about cooked files or the ECS:
//! og-cli's `bake_lightmaps.rs` builds a [`scene::Scene`] from a cooked
//! scene and writes what comes back.
//!
//! What is baked is the light that arrives from the scene: light bounced
//! off its surfaces, the sky, emissive surfaces, and the direct light of
//! its static lights (`og_render_data::light::LightMobility`). A stationary
//! light's direct term stays the renderer's, drawn every frame with its
//! shadows and specular highlights, so a baked scene keeps its moving
//! shadows and such a light can still be dimmed or switched off (its
//! bounce stays until the next bake); a movable light is not baked at all.

pub mod atlas;
pub mod bvh;
pub mod lightmap;
pub mod projection;
pub mod scene;
pub mod trace;
pub mod transfer;
pub mod volume;

pub use atlas::{Atlas, AtlasMesh, AtlasVertex, PackSettings, UnwrapMesh, unwrap};
pub use lightmap::{Lightmap, LightmapPage, TraceSettings};
pub use scene::{Image, Material, Mesh, Scene};
pub use volume::{Volume, VolumeDesc};

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn bvh_closest_hit_respects_distance_winding_and_empty_tree() {
        let empty = bvh::Bvh::new(Vec::new());
        assert!(empty.is_empty());
        assert!(empty.closest(Vec3::ZERO, Vec3::NEG_Z, 100.0).is_none());

        let tris = vec![
            // Far quad triangle at z = -5
            [
                Vec3::new(-2.0, -2.0, -5.0),
                Vec3::new(2.0, -2.0, -5.0),
                Vec3::new(0.0, 2.0, -5.0),
            ],
            // Near triangle at z = -2 (CCW facing +Z)
            [
                Vec3::new(-1.0, -1.0, -2.0),
                Vec3::new(1.0, -1.0, -2.0),
                Vec3::new(0.0, 1.0, -2.0),
            ],
        ];
        let tree = bvh::Bvh::new(tris);
        assert_eq!(tree.len(), 2);
        let hit = tree
            .closest(Vec3::ZERO, Vec3::NEG_Z, 10.0)
            .expect("should hit near triangle");
        assert_eq!(hit.triangle, 1);
        assert!((hit.t - 2.0).abs() < 1e-4);
        assert!(!hit.back);
        // Short t_max misses both triangles.
        assert!(tree.closest(Vec3::ZERO, Vec3::NEG_Z, 1.5).is_none());
        // Ray from behind hits back face.
        let back = tree
            .closest(Vec3::new(0.0, 0.0, -3.0), Vec3::Z, 10.0)
            .expect("hits back");
        assert_eq!(back.triangle, 1);
        assert!(back.back);
    }
}
